//! Loopback-only web mirror for the native overlay windows.
//!
//! Native overlays already render their final pixels.  This module caches those
//! small transparent frames and serves a tiny page that positions them at the
//! same monitor-relative coordinates.  No combat or overlay UI logic is
//! duplicated in the browser.

use std::collections::HashMap;
use std::io::Cursor;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use baras_overlay::Overlay;
use baras_types::{WEB_OVERLAY_PORT, WEB_OVERLAY_URL};
use serde::Serialize;
use tokio::net::TcpListener;
use tokio::sync::{Mutex as AsyncMutex, oneshot, watch};

use crate::overlay::{MetricType, OverlayType};
use crate::state::MutexExt;

mod http;

static CAPTURE_ENABLED: AtomicBool = AtomicBool::new(false);
static FRAME_SEQUENCE: AtomicU64 = AtomicU64::new(1);
static FRAME_CACHE: OnceLock<Mutex<HashMap<String, CachedFrame>>> = OnceLock::new();

fn frame_cache() -> &'static Mutex<HashMap<String, CachedFrame>> {
    FRAME_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn lock_frames() -> std::sync::MutexGuard<'static, HashMap<String, CachedFrame>> {
    frame_cache().locked()
}

struct CachedFrame {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    revision: u64,
    privacy_revision: u64,
    rgba: Vec<u8>,
    png: Option<Vec<u8>>,
}

#[derive(Serialize)]
struct SceneFrame {
    id: String,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    revision: u64,
}

fn streams_to_obs(kind: OverlayType) -> bool {
    use OverlayType::*;
    match kind {
        Metric(metric) => match metric {
            MetricType::Dps
            | MetricType::EDps
            | MetricType::BossDps
            | MetricType::Hps
            | MetricType::EHps
            | MetricType::Htps
            | MetricType::Dtps
            | MetricType::Tps
            | MetricType::Apm
            | MetricType::Interrupts
            | MetricType::IncomingDamage => true,
        },
        Personal | Raid | BossHealth | Challenges | EffectsA | EffectsB | EffectsC | Cooldowns | CooldownsB
        | DotTracker | CombatTime | OperationTimer | AbilityQueue | EnemyFrames | AbilityCast => true,
        Notes | Alerts | TimersA | TimersB | PvpScorecard => false,
    }
}

/// Cache a separate OBS render for a reviewed overlay type.
pub fn capture_overlay<O: Overlay>(kind: OverlayType, overlay: &mut O) {
    if !CAPTURE_ENABLED.load(Ordering::Relaxed) {
        return;
    }

    let position = overlay.position();
    let (monitor_x, monitor_y) = overlay
        .frame()
        .window()
        .current_monitor()
        .map(|monitor| (monitor.x, monitor.y))
        .unwrap_or((0, 0));

    // Free-form encounter text can contain real names.
    if !streams_to_obs(kind) {
        remove_frame(kind);
        return;
    }

    let Some(native) = overlay.frame_mut().window_mut().snapshot_rgba() else {
        remove_frame(kind);
        return;
    };
    let privacy_revision = baras_overlay::stream_privacy::revision();
    let rgba = baras_overlay::stream_privacy::render_private(|| {
        overlay
            .frame_mut()
            .window_mut()
            .clear(baras_overlay::Color::from_rgba8(0, 0, 0, 0));
        overlay.render();
        overlay.frame_mut().window_mut().snapshot_rgba()
    });
    overlay.frame_mut().window_mut().restore_rgba(&native);
    let Some(rgba) = rgba else {
        remove_frame(kind);
        return;
    };
    if rgba.len() != (position.width * position.height * 4) as usize {
        return;
    }

    let frame = CachedFrame {
        x: position.x - monitor_x,
        y: position.y - monitor_y,
        width: position.width,
        height: position.height,
        revision: FRAME_SEQUENCE.fetch_add(1, Ordering::Relaxed),
        privacy_revision,
        rgba,
        png: None,
    };
    lock_frames().insert(kind.config_key().to_string(), frame);
}

/// Remove an overlay as soon as its native window closes.
pub fn remove_frame(kind: OverlayType) {
    lock_frames().remove(kind.config_key());
}

fn clear_frames() {
    lock_frames().clear();
}

fn scene_json(privacy_revision: u64) -> Vec<u8> {
    let frames = lock_frames();
    let mut scene: Vec<_> = frames
        .iter()
        .filter(|(_, frame)| frame.privacy_revision == privacy_revision)
        .map(|(id, frame)| SceneFrame {
            id: id.clone(),
            x: frame.x,
            y: frame.y,
            width: frame.width,
            height: frame.height,
            revision: frame.revision,
        })
        .collect();
    scene.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    serde_json::to_vec(&serde_json::json!({ "privacy_revision": privacy_revision, "frames": scene }))
        .unwrap_or_default()
}

fn frame_png(id: &str) -> Option<Vec<u8>> {
    let (revision, width, height, rgba) = {
        let frames = lock_frames();
        let frame = frames.get(id)?;
        if frame.privacy_revision != baras_overlay::stream_privacy::revision() {
            return None;
        }
        if let Some(png) = &frame.png {
            return Some(png.clone());
        }
        (frame.revision, frame.width, frame.height, frame.rgba.clone())
    };

    let png = encode_png(width, height, rgba).ok()?;
    let mut frames = lock_frames();
    let frame = frames.get_mut(id)?;
    if frame.revision != revision || frame.privacy_revision != baras_overlay::stream_privacy::revision() {
        return None;
    }
    frame.png = Some(png.clone());
    Some(png)
}

/// tiny-skia stores premultiplied RGBA; PNG/browser input expects straight RGBA.
fn encode_png(width: u32, height: u32, mut rgba: Vec<u8>) -> Result<Vec<u8>, String> {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = pixel[3] as u32;
        if alpha > 0 && alpha < 255 {
            for channel in &mut pixel[..3] {
                *channel = (((*channel as u32 * 255) + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }

    let mut output = Vec::new();
    {
        let mut encoder = png::Encoder::new(Cursor::new(&mut output), width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
        writer.write_image_data(&rgba).map_err(|error| error.to_string())?;
    }
    Ok(output)
}

struct RunningServer {
    shutdown: oneshot::Sender<()>,
    token: watch::Sender<Arc<str>>,
    task: tokio::task::JoinHandle<()>,
}

// The isolated debug build can be previewed alongside a running Privacy Edition.
fn local_port() -> u16 {
    if cfg!(debug_assertions) && baras_core::paths::is_overridden() {
        47685
    } else {
        WEB_OVERLAY_PORT
    }
}

fn local_url() -> String {
    let port = local_port();
    if port == WEB_OVERLAY_PORT {
        WEB_OVERLAY_URL.to_owned()
    } else {
        format!("http://127.0.0.1:{port}/overlay")
    }
}

#[derive(Clone, Default)]
pub struct WebOverlayServer {
    running: Arc<AsyncMutex<Option<RunningServer>>>,
    token: Arc<Mutex<Option<Arc<str>>>>,
}

impl WebOverlayServer {
    fn access_token(&self) -> Result<Arc<str>, String> {
        let mut token = self.token.locked();
        if let Some(existing) = token.as_ref() {
            return Ok(Arc::clone(existing));
        }
        let dir = baras_core::paths::config_dir().ok_or("Privacy profile directory unavailable")?;
        let access_token =
            http::load_token(&dir).map_err(|error| format!("Could not load OBS access token: {error}"))?;
        *token = Some(Arc::clone(&access_token));
        Ok(access_token)
    }

    pub fn access_url(&self) -> Result<String, String> {
        Ok(format!("{}#{}", local_url(), self.access_token()?))
    }

    pub async fn rotate_access_url(&self) -> Result<String, String> {
        let running = self.running.lock().await;
        let mut cached = self.token.locked();
        let directory = baras_core::paths::config_dir().ok_or("Privacy profile directory unavailable")?;
        let new_token = http::store_new_token(&directory, true)
            .map_err(|error| format!("Could not renew OBS access key: {error}"))?;
        if let Some(server) = running.as_ref() {
            server.token.send_replace(Arc::clone(&new_token));
        }
        let url = format!("{}#{}", local_url(), new_token);
        *cached = Some(new_token);
        Ok(url)
    }

    pub async fn start(&self) -> Result<(), String> {
        let mut running = self.running.lock().await;
        if running.is_some() {
            return Ok(());
        }

        let token = self.access_token()?;
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, local_port()));
        let url = local_url();
        let listener = TcpListener::bind(address)
            .await
            .map_err(|error| format!("Could not start web overlay on {url}: {error}"))?;
        let (shutdown_tx, shutdown_rx) = oneshot::channel();

        CAPTURE_ENABLED.store(true, Ordering::Relaxed);
        let (token, receiver) = watch::channel(token);
        let task = tokio::spawn(http::run_server(listener, shutdown_rx, receiver));
        *running = Some(RunningServer {
            shutdown: shutdown_tx,
            token,
            task,
        });
        tracing::info!(%url, "Web overlay server started");
        Ok(())
    }

    pub async fn stop(&self) {
        let mut running = self.running.lock().await;
        let server = running.take();
        CAPTURE_ENABLED.store(false, Ordering::Relaxed);
        clear_frames();

        if let Some(server) = server {
            let _ = server.shutdown.send(());
            let _ = server.task.await;
            tracing::info!("Web overlay server stopped");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obs_excludes_notes_alerts_countdown_timers_and_unreviewed_scorecard() {
        for kind in [
            OverlayType::Notes,
            OverlayType::Alerts,
            OverlayType::TimersA,
            OverlayType::TimersB,
            OverlayType::PvpScorecard,
        ] {
            assert!(!streams_to_obs(kind));
        }
        assert!(streams_to_obs(OverlayType::Raid));
        assert!(streams_to_obs(OverlayType::Metric(MetricType::Dps)));
    }

    #[test]
    fn stale_frames_are_excluded_from_the_scene_and_png_response() {
        let id = "stale-test-frame";
        lock_frames().insert(
            id.into(),
            CachedFrame {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
                revision: 1,
                privacy_revision: baras_overlay::stream_privacy::revision().wrapping_sub(1),
                rgba: vec![0; 4],
                png: Some(vec![1]),
            },
        );

        let scene = String::from_utf8(scene_json(baras_overlay::stream_privacy::revision())).unwrap();
        let png = frame_png(id);
        lock_frames().remove(id);
        assert!(!scene.contains(id));
        assert!(png.is_none());
    }

    #[test]
    fn png_encoder_preserves_transparency() {
        let png = encode_png(1, 1, vec![0, 0, 0, 0]).expect("PNG should encode");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
}
