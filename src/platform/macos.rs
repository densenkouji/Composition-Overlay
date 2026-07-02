//! macOS 固有のクリック透過。
//!
//! 現状は Tauri 標準の `set_ignore_cursor_events` (`platform::set_click_through`
//! 内で呼び出し済み) に委ねる。これは内部で `NSWindow setIgnoresMouseEvents:`
//! を設定する。
//!
//! 標準 API で不足が判明した場合 (例: 特定アプリ上での透過不全やウィンドウレベル
//! 調整) に限り、ここで objc 経由のネイティブ実装を追加する (ADR-0004、実機検証時)。

use tauri::WebviewWindow;

use crate::app_state::RgbaColor;

#[allow(unused_variables)]
pub fn set_click_through(window: &WebviewWindow, enabled: bool) {
    // no-op: 現状は Tauri 標準 API で対応する。
}

#[allow(unused_variables)]
pub fn screen_pixel_color(x: i32, y: i32) -> Result<RgbaColor, String> {
    Err(
        "macOS screen pixel sampling requires Screen Recording permission and is not available yet"
            .to_string(),
    )
}

#[allow(unused_variables)]
pub fn screen_pixel_region(x: i32, y: i32, size: usize) -> Result<Vec<RgbaColor>, String> {
    Err(
        "macOS screen pixel sampling requires Screen Recording permission and is not available yet"
            .to_string(),
    )
}
