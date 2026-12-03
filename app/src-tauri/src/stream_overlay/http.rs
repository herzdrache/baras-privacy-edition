//! Authenticated, read-only HTTP transport for the OBS browser source.

use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use subtle::ConstantTimeEq;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{oneshot, watch};
use tokio::task::JoinSet;

const PAGE: &str = include_str!("page.html");
const SCRIPT: &str = include_str!("overlay.js");
const MAX_HEADER_BYTES: usize = 8192;
const MAX_CONNECTIONS: usize = 64;
const CONNECTIONS_PER_SECOND: usize = 600;
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(3);
const TOKEN_BYTES: usize = 32;

const TOKEN_FILE: &str = "obs-access-token";

fn read_token(path: &Path) -> io::Result<Arc<str>> {
    let file = std::fs::File::open(path)?;
    let mut value = String::new();
    file.take((TOKEN_BYTES * 2 + 1) as u64).read_to_string(&mut value)?;
    if value.len() != TOKEN_BYTES * 2 || !value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Invalid OBS token file"));
    }
    Ok(value.into())
}

pub(super) fn load_token(directory: &Path) -> io::Result<Arc<str>> {
    let path = directory.join(TOKEN_FILE);
    match read_token(&path) {
        Ok(token) => Ok(token),
        Err(error) if error.kind() == io::ErrorKind::NotFound => store_new_token(directory, false),
        Err(error) => Err(error),
    }
}

pub(super) fn store_new_token(directory: &Path, replace: bool) -> io::Result<Arc<str>> {
    let mut bytes = [0_u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes).map_err(|_| io::Error::other("Operating system randomness unavailable"))?;
    let mut token = String::with_capacity(TOKEN_BYTES * 2);
    for byte in bytes {
        write!(&mut token, "{byte:02x}").unwrap();
    }

    std::fs::create_dir_all(directory)?;
    let path = directory.join(TOKEN_FILE);
    let mut file = tempfile::Builder::new()
        .prefix(".obs-access-token.")
        .suffix(".tmp")
        .tempfile_in(directory)?;
    file.write_all(token.as_bytes())?;
    file.as_file().sync_all()?;
    if replace {
        file.persist(path).map_err(|error| error.error)?;
    } else if let Err(error) = file.persist_noclobber(&path) {
        return if error.error.kind() == io::ErrorKind::AlreadyExists {
            read_token(&path)
        } else {
            Err(error.error)
        };
    }
    Ok(token.into())
}

pub(super) async fn run_server(
    listener: TcpListener,
    mut shutdown: oneshot::Receiver<()>,
    token: watch::Receiver<Arc<str>>,
) {
    let Ok(address) = listener.local_addr() else {
        return;
    };
    let host: Arc<str> = address.to_string().into();
    let mut tasks = JoinSet::new();
    let mut budget = CONNECTIONS_PER_SECOND;
    let mut interval = tokio::time::interval(Duration::from_secs(1));
    let mut log_interval = tokio::time::interval(Duration::from_secs(60));
    let rejected = Arc::new(AtomicUsize::new(0));

    loop {
        tokio::select! {
            _ = &mut shutdown => break,
            _ = interval.tick() => budget = CONNECTIONS_PER_SECOND,
            _ = log_interval.tick() => {
                let count = rejected.swap(0, Ordering::Relaxed);
                if count > 0 {
                    tracing::warn!(count, "Rejected invalid, unauthorized, timed-out or excessive OBS requests");
                }
            }
            Some(_) = tasks.join_next(), if !tasks.is_empty() => {}
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else { break };
                if budget == 0 || tasks.len() >= MAX_CONNECTIONS {
                    rejected.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                budget -= 1;
                let host = Arc::clone(&host);
                let mut token = token.clone();
                let rejected = Arc::clone(&rejected);
                tasks.spawn(async move {
                    let current = Arc::clone(&token.borrow_and_update());
                    let result = tokio::select! {
                        biased;
                        _ = token.changed() => return,
                        result = tokio::time::timeout(CONNECTION_TIMEOUT, handle_connection(stream, &host, &current)) => result,
                    };
                    if matches!(result, Ok(Ok(false)) | Err(_)) {
                        rejected.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        }
    }
    tasks.shutdown().await;
}

struct Reply {
    status: &'static str,
    media_type: &'static str,
    body: Vec<u8>,
    privacy_revision: Option<u64>,
}

impl Reply {
    fn text(status: &'static str, message: &'static str) -> Self {
        Self::new(status, "text/plain; charset=utf-8", message.as_bytes().to_vec())
    }

    fn new(status: &'static str, media_type: &'static str, body: Vec<u8>) -> Self {
        Self {
            status,
            media_type,
            body,
            privacy_revision: None,
        }
    }
}

fn route(raw: &[u8], host: &str, token: &str) -> Reply {
    let invalid = || Reply::text("400 Bad Request", "Invalid request");
    let forbidden = || Reply::text("403 Forbidden", "Access denied");
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut request = httparse::Request::new(&mut headers);
    let Ok(httparse::Status::Complete(_)) = request.parse(raw) else {
        return invalid();
    };
    let header = |name: &str| {
        let mut values = request
            .headers
            .iter()
            .filter(|header| header.name.eq_ignore_ascii_case(name));
        let first = values.next().map(|value| value.value);
        (values.next().is_none()).then_some(first).ok_or(())
    };
    if header("host") != Ok(Some(host.as_bytes())) {
        return forbidden();
    }
    let origin = format!("http://{host}");
    if !matches!(header("origin"), Ok(None)) && header("origin") != Ok(Some(origin.as_bytes())) {
        return forbidden();
    }
    if !matches!(header("sec-fetch-site"), Ok(None | Some(b"same-origin" | b"none"))) {
        return forbidden();
    }
    if !matches!(header("content-length"), Ok(None | Some(b"0"))) || header("transfer-encoding") != Ok(None) {
        return invalid();
    }
    if request.method != Some("GET") {
        return Reply::text("405 Method Not Allowed", "GET required");
    }
    match request.path {
        Some("/" | "/overlay" | "/overlay/") => {
            return Reply::new("200 OK", "text/html; charset=utf-8", PAGE.as_bytes().to_vec());
        }
        Some("/overlay.js") => {
            return Reply::new("200 OK", "text/javascript; charset=utf-8", SCRIPT.as_bytes().to_vec());
        }
        _ => {}
    }
    let access = header("authorization")
        .ok()
        .flatten()
        .and_then(|value| value.strip_prefix(b"Bearer "));
    if !access.is_some_and(|value| bool::from(value.ct_eq(token.as_bytes()))) {
        return forbidden();
    }
    let revision = baras_overlay::stream_privacy::revision();
    if request.path == Some("/scene") {
        let mut reply = Reply::new("200 OK", "application/json", super::scene_json(revision));
        reply.privacy_revision = Some(revision);
        return reply;
    }
    if let Some((id, expected)) = request
        .path
        .and_then(|path| path.strip_prefix("/frame/"))
        .and_then(|path| path.split_once(".png?p="))
        && expected.parse::<u64>() == Ok(revision)
        && let Some(png) = super::frame_png(id)
    {
        let mut reply = Reply::new("200 OK", "image/png", png);
        reply.privacy_revision = Some(revision);
        return reply;
    }
    Reply::text("404 Not Found", "Overlay resource not found")
}

async fn handle_connection(mut stream: TcpStream, host: &str, token: &str) -> io::Result<bool> {
    let mut request = [0_u8; MAX_HEADER_BYTES];
    let mut used = 0;
    let mut reply = loop {
        if used == request.len() {
            break Reply::text("431 Request Header Fields Too Large", "Request too large");
        }
        let read = stream.read(&mut request[used..]).await?;
        if read == 0 {
            return Ok(false);
        }
        used += read;
        if let Some(end) = request[..used].windows(4).position(|bytes| bytes == b"\r\n\r\n") {
            break route(&request[..end + 4], host, token);
        }
    };
    if reply
        .privacy_revision
        .is_some_and(|revision| revision != baras_overlay::stream_privacy::revision())
    {
        reply = Reply::text("404 Not Found", "Overlay resource not found");
    }
    let headers = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\n\
         Referrer-Policy: no-referrer\r\nCross-Origin-Resource-Policy: same-origin\r\n\
         Content-Security-Policy: default-src 'none'; script-src 'self'; connect-src 'self'; \
         img-src blob:; style-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'\r\n\
         Connection: close\r\n\r\n",
        reply.status,
        reply.media_type,
        reply.body.len()
    );
    stream.write_all(headers.as_bytes()).await?;
    stream.write_all(&reply.body).await?;
    stream.shutdown().await?;
    Ok(!matches!(
        reply.status,
        "400 Bad Request" | "403 Forbidden" | "405 Method Not Allowed" | "431 Request Header Fields Too Large"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: &str = "127.0.0.1:47684";
    const TOKEN: &str = "synthetic-token";

    fn reply(path: &str, host: &str, headers: &str) -> Reply {
        route(
            format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n{headers}\r\n").as_bytes(),
            HOST,
            TOKEN,
        )
    }

    #[test]
    fn token_is_random_shaped_and_persists_across_loads() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("baras-obs-security-{}-{unique}", std::process::id()));
        let token = load_token(&root).unwrap();
        assert_eq!(token.len(), TOKEN_BYTES * 2);
        assert_eq!(load_token(&root).unwrap(), token);
        std::fs::remove_file(root.join("obs-access-token")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn private_resources_require_a_token_and_local_origin() {
        assert_eq!(reply("/overlay", HOST, "").status, "200 OK");
        assert_eq!(reply("/scene", HOST, "").status, "403 Forbidden");
        assert_eq!(reply("/frame/raid.png?p=0", HOST, "").status, "403 Forbidden");
        assert_eq!(
            reply("/scene", "example.test", "Authorization: Bearer synthetic-token\r\n").status,
            "403 Forbidden"
        );
        assert_eq!(
            reply(
                "/scene",
                HOST,
                "Authorization: Bearer synthetic-token\r\nOrigin: https://example.test\r\n"
            )
            .status,
            "403 Forbidden"
        );
        assert_eq!(
            reply(
                "/scene",
                HOST,
                "Authorization: Bearer synthetic-token\r\nSec-Fetch-Site: cross-site\r\n"
            )
            .status,
            "403 Forbidden"
        );
        assert_eq!(
            reply(
                "/scene",
                HOST,
                "Authorization: Bearer synthetic-token\r\nHost: example.test\r\n"
            )
            .status,
            "403 Forbidden"
        );
        assert_eq!(
            reply("/scene", HOST, "Authorization: Bearer synthetic-token\r\n").status,
            "200 OK"
        );
    }

    #[tokio::test]
    async fn socket_enforces_headers_and_request_size() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (shutdown, stop) = oneshot::channel();
        let (_token, receiver) = watch::channel(TOKEN.into());
        let server = tokio::spawn(run_server(listener, stop, receiver));
        let mut connection = TcpStream::connect(address).await.unwrap();
        connection
            .write_all(format!("GET /scene HTTP/1.1\r\nHost: {address}\r\n").as_bytes())
            .await
            .unwrap();
        connection
            .write_all(b"Authorization: Bearer synthetic-token\r\n\r\n")
            .await
            .unwrap();
        let mut response = String::new();
        connection.read_to_string(&mut response).await.unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("Cross-Origin-Resource-Policy: same-origin"));
        assert!(response.contains("Content-Security-Policy:"));
        assert!(!response.contains("Access-Control-Allow-Origin"));
        assert!(!response.contains(TOKEN));

        let mut connection = TcpStream::connect(address).await.unwrap();
        connection.write_all(&vec![b'x'; MAX_HEADER_BYTES]).await.unwrap();
        let mut response = String::new();
        connection.read_to_string(&mut response).await.unwrap();
        assert!(response.starts_with("HTTP/1.1 431"));
        let _ = shutdown.send(());
        server.await.unwrap();
    }

    #[tokio::test]
    async fn rotation_persists_the_new_key_and_revokes_the_previous_key_on_the_running_socket() {
        let directory = tempfile::tempdir().unwrap();
        let old_key = load_token(directory.path()).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (shutdown, stop) = oneshot::channel();
        let (token, receiver) = watch::channel(Arc::clone(&old_key));
        let server = tokio::spawn(run_server(listener, stop, receiver));

        async fn scene(address: std::net::SocketAddr, key: &str) -> String {
            let mut socket = TcpStream::connect(address).await.unwrap();
            socket
                .write_all(
                    format!("GET /scene HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {key}\r\n\r\n").as_bytes(),
                )
                .await
                .unwrap();
            let mut reply = String::new();
            socket.read_to_string(&mut reply).await.unwrap();
            reply
        }

        assert!(scene(address, &old_key).await.starts_with("HTTP/1.1 200 OK"));
        let new_key = store_new_token(directory.path(), true).unwrap();
        assert_ne!(old_key, new_key);
        token.send_replace(Arc::clone(&new_key));
        assert!(scene(address, &old_key).await.starts_with("HTTP/1.1 403 Forbidden"));
        assert!(scene(address, &new_key).await.starts_with("HTTP/1.1 200 OK"));
        assert_eq!(load_token(directory.path()).unwrap(), new_key);

        let _ = shutdown.send(());
        server.await.unwrap();
    }

    #[test]
    fn bootstrap_is_transparent_and_does_not_send_the_key_in_urls() {
        assert!(PAGE.contains("background: transparent"));
        assert!(SCRIPT.contains("location.hash"));
        assert!(SCRIPT.contains("Authorization: 'Bearer ' + token"));
    }
}
