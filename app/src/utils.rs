//! Utility functions
//!
//! Helper functions used across the frontend.

use crate::types::Color;
use wasm_bindgen::JsValue;

/// Set a property on a JS object. Silently ignores failures.
/// Use this instead of js_sys::Reflect::set().unwrap() to prevent panics.
pub fn js_set(obj: &JsValue, key: &str, value: &JsValue) {
    let _ = js_sys::Reflect::set(obj, &JsValue::from_str(key), value);
}

/// Resolve a CSS custom property (e.g. `--text-muted`) on the root element.
/// ECharts can't read CSS variables, so chart options resolve theme colors through this.
pub fn css_var(name: &str) -> String {
    web_sys::window()
        .and_then(|w| {
            let root = w.document()?.document_element()?;
            w.get_computed_style(&root).ok().flatten()
        })
        .and_then(|style| style.get_property_value(name).ok())
        .map(|v| v.trim().to_string())
        .unwrap_or_default()
}

/// Root font size in px (16 unless desktop text scaling or a user stylesheet
/// changes it), for px sizes set from Rust that should grow with the text
pub fn rem_px() -> f64 {
    web_sys::window()
        .and_then(|w| {
            let root = w.document()?.document_element()?;
            w.get_computed_style(&root).ok().flatten()
        })
        .and_then(|style| style.get_property_value("font-size").ok())
        .and_then(|v| v.trim().trim_end_matches("px").parse().ok())
        .unwrap_or(16.0)
}

/// Copy text through the browser clipboard API.
pub fn copy_to_clipboard(text: &str) {
    let _ = write_clipboard(text);
}

/// Copy and report whether the OS clipboard accepted the write.
pub async fn copy_to_clipboard_checked(text: &str) -> bool {
    match write_clipboard(text) {
        Some(promise) => wasm_bindgen_futures::JsFuture::from(promise).await.is_ok(),
        None => false,
    }
}

fn write_clipboard(text: &str) -> Option<js_sys::Promise> {
    let clipboard = web_sys::window()?.navigator().clipboard();
    if clipboard.is_undefined() || clipboard.is_null() {
        return None;
    }
    Some(clipboard.write_text(text))
}

/// Parse a hex color string (e.g., "#ff0000") to RGBA bytes
pub fn parse_hex_color(hex: &str) -> Option<Color> {
    let hex = hex.trim_start_matches('#');
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b, 255])
}

/// Format a Color as a hex string for HTML color inputs
pub fn color_to_hex(color: &Color) -> String {
    format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2])
}

/// Default function for serde that returns true
pub fn default_true() -> bool {
    true
}
