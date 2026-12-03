//! Parsely.io upload commands

use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::GzEncoder;
use reqwest::multipart::{Form, Part};
use tauri::State;

use crate::service::ServiceHandle;

const PARSELY_URL: &str = "https://parsely.io/api/upload2";
pub(crate) const USER_AGENT: &str = "BARAS v0.1.0";
const REFERER: &str = "baras-app";
const MAX_LOG_BYTES: u64 = 128 * 1024 * 1024;
const MAX_RESPONSE_BYTES: usize = 256 * 1024;

fn validate_upload_fields(visibility: u8, notes: Option<&str>, guild: Option<&str>) -> Result<(), String> {
    if visibility > 2
        || notes.is_some_and(|text| text.len() > 4096)
        || guild.is_some_and(|name| name.len() > 256 || name.chars().any(char::is_control))
    {
        return Err("Invalid Parsely upload options".into());
    }
    Ok(())
}

fn open_upload_file(path: &Path, log_directory: &str) -> Result<(PathBuf, std::fs::File), String> {
    if log_directory.is_empty() {
        return Err("Configure a combat log directory first".into());
    }
    let root = std::fs::canonicalize(log_directory).map_err(|_| "Combat log directory unavailable")?;
    let path = std::fs::canonicalize(path).map_err(|_| "Combat log file unavailable")?;
    if !path.starts_with(&root) || !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("txt")) {
        return Err("Choose a .txt combat log from the configured log directory".into());
    }
    let file = std::fs::File::open(&path).map_err(|_| "Could not open combat log")?;
    let meta = file.metadata().map_err(|_| "Could not read combat log metadata")?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_LOG_BYTES {
        return Err("Combat logs must be regular files between 1 byte and 128 MiB".into());
    }
    let mut head = [0_u8; 17];
    let mut probe = BufReader::new(&file);
    probe.read_exact(&mut head).map_err(|_| "Invalid combat log")?;
    drop(probe);
    let timestamp = head.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&head);
    if extract_timestamp_secs(timestamp).is_none() || timestamp.get(13) != Some(&b']') {
        return Err("The file does not begin with a SWTOR combat-log timestamp".into());
    }
    use std::io::Seek;
    (&file).rewind().map_err(|_| "Cannot rewind combat log")?;
    Ok((path, file))
}

async fn send_upload(form: Form) -> Result<ParselyUploadResponse, String> {
    let client = reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Could not initialize secure upload")?;
    let mut response = client
        .post(PARSELY_URL)
        .header("User-Agent", USER_AGENT)
        .header("Referer", REFERER)
        .multipart(form)
        .timeout(std::time::Duration::from_secs(300))
        .send()
        .await
        .map_err(|_| "Could not send the upload to Parsely")?;
    if !response.status().is_success() {
        return Err(format!("Parsely returned HTTP {}", response.status().as_u16()));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "Could not read Parsely response")? {
        if body.len() + chunk.len() > MAX_RESPONSE_BYTES {
            return Err("Parsely response was too large".into());
        }
        body.extend_from_slice(&chunk);
    }
    parse_parsely_response(std::str::from_utf8(&body).map_err(|_| "Invalid Parsely response")?)
}

/// Extra seconds of trailing log lines to include beyond the encounter's end_line
/// when uploading to Parsely. Ensures late-arriving damage/death events from SWTOR's
/// log buffering are captured for accurate classification.
const PARSELY_TRAILING_SECS: u32 = 5;

/// Response from Parsely upload
#[derive(Debug, serde::Serialize)]
pub struct ParselyUploadResponse {
    pub success: bool,
    pub link: Option<String>,
    pub error: Option<String>,
}

/// Set the third-party password for the running process only.
#[tauri::command]
pub async fn set_parsely_password(password: String, handle: State<'_, ServiceHandle>) -> Result<(), String> {
    if password.len() > 1024 || password.chars().any(char::is_control) {
        return Err("Invalid Parsely password".into());
    }
    handle.shared.config.write().await.parsely.password = password;
    Ok(())
}

/// Upload a log file to Parsely.io
#[tauri::command]
pub async fn upload_to_parsely(
    path: PathBuf,
    visibility: u8,
    notes: Option<String>,
    guild_log: bool,
    guild: Option<String>,
    no_guild: bool,
    handle: State<'_, ServiceHandle>,
) -> Result<ParselyUploadResponse, String> {
    validate_upload_fields(visibility, notes.as_deref(), guild.as_deref())?;
    let mut config = handle.config().await;
    let (path, file) = open_upload_file(&path, &config.log_directory)?;
    let compressed = gzip_compress_file(file).map_err(|error| format!("Could not compress the combat log: {error}"))?;

    // Build Handle
    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("combat.txt")
        .to_string();

    let file_part = Part::bytes(compressed)
        .file_name(filename)
        .mime_str("text/html")
        .map_err(|e| format!("Failed to create file part: {}", e))?;

    let mut form = Form::new()
        .part("file", file_part)
        .text("public", visibility.to_string());

    // Add notes if provided
    if let Some(ref note) = notes
        && !note.is_empty()
    {
        form = form.text("notes", note.clone());
    }

    if !config.parsely.username.is_empty() && !config.parsely.password.is_empty() {
        form = form.text("username", config.parsely.username.clone());
        form = form.text("password", config.parsely.password.clone());
        let resolved_guild = resolve_upload_guild(&config.parsely, guild.as_deref(), no_guild);
        if let Some(g) = resolved_guild.as_deref() {
            form = form.text("guild", g.to_string());
        }

        // Persist last-selected guild if user picked one explicitly.
        if let Some(picked) = guild.as_deref()
            && !picked.is_empty()
            && config.parsely.guilds.iter().any(|g| g == picked)
            && config.parsely.selected_guild.as_deref() != Some(picked)
        {
            config.parsely.selected_guild = Some(picked.to_string());
            handle.update_config(config).await.ok();
        }
    }

    if guild_log && !no_guild {
        form = form.text("guild-log", "1");
    }

    send_upload(form).await
}

/// Pick the guild to send to Parsely:
/// 1. If `no_guild` is set, return None unconditionally — the user explicitly
///    opted out of guild attribution for this upload.
/// 2. Explicit choice from the upload modal (if non-empty and configured).
/// 3. The user's `selected_guild` (last picked).
/// 4. None.
fn resolve_upload_guild(
    parsely: &baras_types::ParselySettings,
    picked: Option<&str>,
    no_guild: bool,
) -> Option<String> {
    if no_guild {
        return None;
    }
    if let Some(p) = picked
        && !p.is_empty()
        && parsely.guilds.iter().any(|g| g == p)
    {
        return Some(p.to_string());
    }
    parsely.active_guild().map(str::to_string)
}

fn gzip_compress_file(file: std::fs::File) -> std::io::Result<Vec<u8>> {
    let mut reader = BufReader::new(file).take(MAX_LOG_BYTES + 1);
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    if std::io::copy(&mut reader, &mut encoder)? > MAX_LOG_BYTES {
        return Err(std::io::Error::other("Combat log exceeded the size limit"));
    }
    encoder.finish()
}

/// Upload a specific encounter (line range) to Parsely.io
#[tauri::command]
pub async fn upload_encounter_to_parsely(
    path: PathBuf,
    start_line: u64,
    end_line: u64,
    area_entered_line: Option<u64>,
    visibility: u8,
    notes: Option<String>,
    guild_log: bool,
    guild: Option<String>,
    no_guild: bool,
    handle: State<'_, ServiceHandle>,
) -> Result<ParselyUploadResponse, String> {
    validate_upload_fields(visibility, notes.as_deref(), guild.as_deref())?;
    if start_line == 0 || end_line < start_line || area_entered_line == Some(0) {
        return Err("Invalid encounter line range".into());
    }
    let mut config = handle.config().await;
    let (path, file) = open_upload_file(&path, &config.log_directory)?;
    let compressed = extract_and_compress_lines(file, start_line, end_line, area_entered_line)
        .map_err(|e| format!("Failed to extract lines: {e}"))?;

    if compressed.is_empty() {
        return Ok(ParselyUploadResponse {
            success: false,
            link: None,
            error: Some("No lines extracted".to_string()),
        });
    }

    // Build filename with encounter info
    let base_filename = path.file_name().and_then(|n| n.to_str()).unwrap_or("combat.txt");
    let filename = format!("{}_lines_{}-{}.txt", base_filename, start_line, end_line);

    let file_part = Part::bytes(compressed)
        .file_name(filename)
        .mime_str("text/html")
        .map_err(|e| format!("Failed to create file part: {}", e))?;

    let mut form = Form::new()
        .part("file", file_part)
        .text("public", visibility.to_string());

    // Add notes if provided
    if let Some(ref note) = notes
        && !note.is_empty()
    {
        form = form.text("notes", note.clone());
    }

    if !config.parsely.username.is_empty() && !config.parsely.password.is_empty() {
        form = form.text("username", config.parsely.username.clone());
        form = form.text("password", config.parsely.password.clone());
        let resolved_guild = resolve_upload_guild(&config.parsely, guild.as_deref(), no_guild);
        if let Some(g) = resolved_guild.as_deref() {
            form = form.text("guild", g.to_string());
        }

        if let Some(picked) = guild.as_deref()
            && !picked.is_empty()
            && config.parsely.guilds.iter().any(|g| g == picked)
            && config.parsely.selected_guild.as_deref() != Some(picked)
        {
            config.parsely.selected_guild = Some(picked.to_string());
            handle.update_config(config).await.ok();
        }
    }

    if guild_log && !no_guild {
        form = form.text("guild-log", "1");
    }

    send_upload(form).await
}

/// Extract specific lines from a file, optionally prepending the area entered line,
/// and gzip compress the result.
///
/// Includes a trailing window of [`PARSELY_TRAILING_SECS`] seconds beyond `end_line`
/// so that late-arriving damage/death events are captured for Parsely classification.
///
/// Note: Log files are Windows-1252 encoded, so we read raw bytes and split by newlines
/// without attempting UTF-8 conversion.
fn extract_and_compress_lines(
    file: std::fs::File,
    start_line: u64,
    end_line: u64,
    area_entered_line: Option<u64>,
) -> std::io::Result<Vec<u8>> {
    let mut contents = Vec::new();
    file.take(MAX_LOG_BYTES + 1).read_to_end(&mut contents)?;
    if contents.len() as u64 > MAX_LOG_BYTES {
        return Err(std::io::Error::other("Combat log exceeded the size limit"));
    }
    // Strip a possible UTF-8 BOM while preserving the combat log's raw text bytes.
    let contents = contents.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&contents);

    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    let mut area_line_content: Option<&[u8]> = None;

    // If area_entered_line is before start_line, we need to capture it separately
    let capture_area_line = area_entered_line.map(|l| l < start_line).unwrap_or(false);

    // Split by newlines, keeping track of line numbers (1-indexed)
    let mut line_num: u64 = 0;
    let mut start = 0;
    let mut end_line_secs: Option<u32> = None;

    for (i, &byte) in contents.iter().enumerate() {
        if byte == b'\n' {
            line_num += 1;
            let line_end = if i > 0 && contents[i - 1] == b'\r' {
                i - 1 // Strip \r from \r\n
            } else {
                i
            };
            let line = &contents[start..line_end];

            // Capture area entered line if it's before our range
            if capture_area_line && Some(line_num) == area_entered_line {
                area_line_content = Some(line);
            }

            if line_num >= start_line && line_num <= end_line {
                // If we have a captured area line, write it first (once)
                if let Some(area_line) = area_line_content.take() {
                    encoder.write_all(area_line)?;
                    encoder.write_all(b"\n")?;
                }
                encoder.write_all(line)?;
                encoder.write_all(b"\n")?;

                // Capture the timestamp of end_line for the trailing window
                if line_num == end_line {
                    end_line_secs = extract_timestamp_secs(line);
                }
            } else if line_num > end_line {
                // Trailing window: include lines within PARSELY_TRAILING_SECS of end_line
                if let Some(end_secs) = end_line_secs {
                    if let Some(line_secs) = extract_timestamp_secs(line) {
                        // Handle midnight wraparound (line timestamp < end timestamp)
                        let elapsed = if line_secs >= end_secs {
                            line_secs - end_secs
                        } else {
                            break; // Timestamp went backwards, stop
                        };
                        if elapsed <= PARSELY_TRAILING_SECS {
                            encoder.write_all(line)?;
                            encoder.write_all(b"\n")?;
                        } else {
                            break;
                        }
                    } else {
                        break; // Unparseable line, stop
                    }
                } else {
                    break; // No reference timestamp, stop
                }
            }

            start = i + 1;
        }
    }

    // Handle last line if file doesn't end with newline
    if start < contents.len() {
        line_num += 1;
        let line = &contents[start..];

        if capture_area_line && Some(line_num) == area_entered_line {
            area_line_content = Some(line);
        }

        if line_num >= start_line && line_num <= end_line {
            if let Some(area_line) = area_line_content.take() {
                encoder.write_all(area_line)?;
                encoder.write_all(b"\n")?;
            }
            encoder.write_all(line)?;
            encoder.write_all(b"\n")?;
        }
    }

    encoder.finish()
}

/// Extract total seconds from a SWTOR log line timestamp.
/// Format: `[HH:MM:SS.mmm] ...` — returns HH*3600 + MM*60 + SS.
fn extract_timestamp_secs(line: &[u8]) -> Option<u32> {
    // Minimum: [HH:MM:SS.mmm] = 14 bytes, first byte must be '['
    if line.len() < 14 || line[0] != b'[' {
        return None;
    }
    let h = digit2(line[1], line[2])?;
    let m = digit2(line[4], line[5])?;
    let s = digit2(line[7], line[8])?;
    Some(h * 3600 + m * 60 + s)
}

#[inline]
fn digit2(a: u8, b: u8) -> Option<u32> {
    if a.is_ascii_digit() && b.is_ascii_digit() {
        Some((a - b'0') as u32 * 10 + (b - b'0') as u32)
    } else {
        None
    }
}

/// Parse Parsely XML response
fn parse_parsely_response(xml: &str) -> Result<ParselyUploadResponse, String> {
    // Check for error status: <status>error</status>
    if xml.contains("<status>error</status>") {
        // Extract error message from <error>...</error>
        let error_msg = extract_xml_element(xml, "error").unwrap_or_else(|| "Unknown error".to_string());
        return Ok(ParselyUploadResponse {
            success: false,
            link: None,
            error: Some(error_msg),
        });
    }

    // Check for legacy error format
    if xml.contains("NOT OK") {
        return Ok(ParselyUploadResponse {
            success: false,
            link: None,
            error: Some("Upload rejected by server".to_string()),
        });
    }

    // Extract link from <file> element
    if let Some(link) = extract_xml_element(xml, "file") {
        let mut url = reqwest::Url::parse(&link).map_err(|_| "Invalid Parsely link")?;
        if !matches!(url.host_str(), Some("parsely.io" | "www.parsely.io"))
            || !url.username().is_empty()
            || url.password().is_some()
            || !matches!(url.scheme(), "http" | "https")
        {
            return Err("Invalid Parsely link".into());
        }
        url.set_scheme("https").map_err(|_| "Invalid Parsely link")?;
        return Ok(ParselyUploadResponse {
            success: true,
            link: Some(url.into()),
            error: None,
        });
    }

    Ok(ParselyUploadResponse {
        success: false,
        link: None,
        error: Some("Unexpected Parsely response".into()),
    })
}

/// Extract content from an XML element: <tag>content</tag>
fn extract_xml_element(xml: &str, tag: &str) -> Option<String> {
    let open_tag = format!("<{}>", tag);
    let close_tag = format!("</{}>", tag);

    if let Some(start) = xml.find(&open_tag)
        && let Some(end) = xml.find(&close_tag)
    {
        let content_start = start + open_tag.len();
        if content_start < end {
            return Some(xml[content_start..end].to_string());
        }
    }
    None
}

/// Kill time percentiles of the session's rated kills, by encounter id (as
/// pairs: integer map keys don't survive the trip to the frontend).
#[tauri::command]
pub async fn query_parsely_ttk_ratings(
    handle: State<'_, ServiceHandle>,
) -> Result<Vec<(u64, baras_types::TtkRating)>, String> {
    Ok(handle.parsely_ttk_ratings().await)
}

/// One player's training dummy parse: stats, GCD delays and percentiles.
#[tauri::command]
pub async fn query_dummy_parse(
    encounter_idx: u32,
    source_name: String,
    handle: State<'_, ServiceHandle>,
) -> Result<baras_types::DummyParse, String> {
    handle.dummy_parse(encounter_idx, source_name).await
}

/// Parsely percentiles for a finished kill; empty when the encounter isn't
/// rated. With `local_only`, None means the table has to be
/// downloaded first (ask again without it).
#[tauri::command]
pub async fn query_parsely_percentiles(
    encounter_idx: u32,
    local_only: bool,
    handle: State<'_, ServiceHandle>,
) -> Result<Option<baras_types::EncounterRatings>, String> {
    Ok(handle.parsely_percentiles(encounter_idx, local_only).await)
}

#[cfg(test)]
mod security_tests {
    use super::*;

    #[test]
    fn upload_fields_and_result_links_are_validated() {
        assert!(validate_upload_fields(0, None, None).is_ok());
        assert!(validate_upload_fields(3, None, None).is_err());
        assert!(validate_upload_fields(0, Some(&"a".repeat(4097)), None).is_err());
        assert!(validate_upload_fields(0, None, Some("invalid\nname")).is_err());
        assert!(parse_parsely_response("<file>https://example.test/log</file>").is_err());
        assert_eq!(
            parse_parsely_response("<file>http://parsely.io/log</file>")
                .unwrap()
                .link
                .as_deref(),
            Some("https://parsely.io/log")
        );
    }

    #[test]
    fn legacy_parsely_passwords_are_read_but_never_serialized() {
        let settings: baras_types::ParselySettings =
            serde_json::from_str(r#"{"password":"synthetic-fixture"}"#).unwrap();
        assert_eq!(settings.password, "synthetic-fixture");
        assert!(serde_json::to_value(&settings).unwrap().get("password").is_none());
        assert!(!format!("{settings:?}").contains("synthetic-fixture"));
    }
}
