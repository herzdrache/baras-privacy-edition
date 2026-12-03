//! Commands for the generic localhost web overlay.

use tauri::State;

use crate::overlay::{OverlayCommand, SharedOverlayState};
use crate::service::ServiceHandle;
use crate::stream_overlay::WebOverlayServer;

/// Enable or disable the loopback web overlay and persist the setting.
#[tauri::command]
pub async fn set_web_overlay_enabled(
    enabled: bool,
    server: State<'_, WebOverlayServer>,
    overlay_state: State<'_, SharedOverlayState>,
    service: State<'_, ServiceHandle>,
) -> Result<String, String> {
    if enabled {
        server.start().await?;

        // Existing overlays may not render again until their data changes, so
        // publish their current buffers immediately when the server is enabled.
        refresh_frames(&overlay_state).await?;
    } else {
        server.stop().await;
    }

    let mut config = service.config().await;
    config.web_overlay_enabled = enabled;
    service.update_config(config).await?;

    if enabled {
        server.access_url()
    } else {
        Ok(String::new())
    }
}

/// Return the authenticated URL to the local Settings view.
#[tauri::command]
pub fn get_web_overlay_url(server: State<'_, WebOverlayServer>) -> Result<String, String> {
    server.access_url()
}

/// Open the active Privacy profile without accepting a path from the WebView.
#[tauri::command]
pub async fn open_privacy_profile_folder() -> Result<(), String> {
    let directory = baras_core::paths::config_dir().ok_or("Privacy profile directory unavailable")?;
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::create_dir_all(&directory)
            .map_err(|error| format!("Could not create Privacy profile folder: {error}"))?;
        tauri_plugin_opener::open_path(&directory, None::<&str>)
            .map_err(|error| format!("Could not open Privacy profile folder: {error}"))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn rotate_web_overlay_token(server: State<'_, WebOverlayServer>) -> Result<String, String> {
    server.rotate_access_url().await
}

#[tauri::command]
pub async fn save_stream_aliases(
    mut aliases: baras_types::StreamAliases,
    overlay_state: State<'_, SharedOverlayState>,
    service: State<'_, ServiceHandle>,
) -> Result<(), String> {
    for template in [&mut aliases.damage, &mut aliases.tank, &mut aliases.healer] {
        *template = template.trim().into();
        if template.is_empty() || template.chars().count() > 40 || template.chars().any(char::is_control) {
            return Err("Enter 1 to 40 characters for each alias.".into());
        }
    }
    service.save_stream_aliases(aliases.clone()).await?;
    baras_overlay::stream_privacy::set_templates(aliases);
    refresh_frames(&overlay_state).await
}

async fn refresh_frames(overlay_state: &SharedOverlayState) -> Result<(), String> {
    let senders = {
        let state = overlay_state.lock().map_err(|error| error.to_string())?;
        state
            .all_overlays()
            .into_iter()
            .map(|(_, sender)| sender.clone())
            .collect::<Vec<_>>()
    };
    for sender in senders {
        let _ = sender.send(OverlayCommand::CaptureFrame).await;
    }
    Ok(())
}
