//! Platform Layer。OS 依存処理をここに隔離する (NFR-XP-02)。
//!
//! クリック透過は Tauri 標準 API を優先し、不足分を OS 固有実装で補う (ADR-0004)。

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

use tauri::WebviewWindow;

use crate::app_state::RgbaColor;

/// クリック透過 (マウスイベント無視) の ON/OFF を切り替える。
///
/// まず Tauri 標準の `set_ignore_cursor_events` を適用し、OS 固有の追加処理が
/// あれば併用する。
pub fn set_click_through(window: &WebviewWindow, enabled: bool) -> tauri::Result<()> {
    window.set_ignore_cursor_events(enabled)?;

    #[cfg(target_os = "windows")]
    windows::set_click_through(window, enabled);
    #[cfg(target_os = "macos")]
    macos::set_click_through(window, enabled);

    Ok(())
}

/// 画面座標上のピクセル色を取得する。
pub fn screen_pixel_color(x: i32, y: i32) -> Result<RgbaColor, String> {
    #[cfg(target_os = "windows")]
    {
        return windows::screen_pixel_color(x, y);
    }
    #[cfg(target_os = "macos")]
    {
        return macos::screen_pixel_color(x, y);
    }
    #[allow(unreachable_code)]
    Err("screen pixel sampling is not supported on this OS".to_string())
}

/// 中心座標の周辺ピクセルを左上から行優先で取得する。
pub fn screen_pixel_region(x: i32, y: i32, size: usize) -> Result<Vec<RgbaColor>, String> {
    let size = size.clamp(1, 31);
    #[cfg(target_os = "windows")]
    {
        return windows::screen_pixel_region(x, y, size);
    }
    #[cfg(target_os = "macos")]
    {
        return macos::screen_pixel_region(x, y, size);
    }
    #[allow(unreachable_code)]
    {
        let half = (size / 2) as i32;
        let mut pixels = Vec::with_capacity(size * size);
        for row in 0..size {
            for col in 0..size {
                pixels.push(screen_pixel_color(
                    x + col as i32 - half,
                    y + row as i32 - half,
                )?);
            }
        }
        Ok(pixels)
    }
}
