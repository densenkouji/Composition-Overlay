//! Overlay ウィンドウの生成。
//!
//! 透明・最前面・装飾なし・タスクバー非表示で生成する (§13)。
//! クリック透過の初期状態は呼び出し側で `platform::set_click_through` を用いて適用する。

use tauri::{AppHandle, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Overlay ウィンドウを生成する。
pub fn create_overlay(app: &AppHandle, url: &str) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(
        app,
        "overlay",
        WebviewUrl::External(url.parse().expect("invalid overlay url")),
    )
    .title("Composition Overlay")
    .transparent(true)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .shadow(false)
    .resizable(true)
    .inner_size(1280.0, 720.0)
    .build()
}

/// Control Panel ウィンドウを生成する。
pub fn create_control_panel(app: &AppHandle, url: &str) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(
        app,
        "control",
        WebviewUrl::External(url.parse().expect("invalid control url")),
    )
    .title("Composition Overlay — Control")
    .decorations(true)
    .always_on_top(true)
    .resizable(true)
    .inner_size(430.0, 680.0)
    .min_inner_size(320.0, 480.0)
    .build()
}
