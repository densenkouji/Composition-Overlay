//! Windows 固有のクリック透過。
//!
//! ウィンドウの拡張スタイル (`GWL_EXSTYLE`) に `WS_EX_LAYERED | WS_EX_TRANSPARENT`
//! を付与/除去する。`WS_EX_TRANSPARENT` が付いたウィンドウはマウスイベントを
//! 下のウィンドウへ透過させる。`WS_EX_LAYERED` は透明描画に必要なため、
//! 無効化時も残す。

use tauri::WebviewWindow;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{CLR_INVALID, GetDC, GetPixel, ReleaseDC};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_LAYERED, WS_EX_TRANSPARENT,
};

use crate::app_state::RgbaColor;

pub fn set_click_through(window: &WebviewWindow, enabled: bool) {
    let hwnd = match window.hwnd() {
        Ok(handle) => handle.0 as isize as HWND,
        Err(_) => return,
    };

    // SAFETY: 有効な HWND に対する標準的なウィンドウスタイルの読み書き。
    unsafe {
        let current = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let layered = WS_EX_LAYERED as isize;
        let transparent = WS_EX_TRANSPARENT as isize;

        let next = if enabled {
            current | layered | transparent
        } else {
            // 透過のみ解除し、透明描画用の LAYERED は維持する。
            current & !transparent
        };

        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
    }
}

pub fn screen_pixel_color(x: i32, y: i32) -> Result<RgbaColor, String> {
    // SAFETY: デスクトップ DC を取得し、同じ関数内で必ず ReleaseDC する。
    unsafe {
        let hdc = GetDC(std::ptr::null_mut());
        if hdc.is_null() {
            return Err("failed to get desktop device context".to_string());
        }
        let color = GetPixel(hdc, x, y);
        ReleaseDC(std::ptr::null_mut(), hdc);
        if color == CLR_INVALID {
            return Err("failed to sample screen pixel".to_string());
        }
        Ok(RgbaColor {
            r: (color & 0x0000_00FF) as u8,
            g: ((color & 0x0000_FF00) >> 8) as u8,
            b: ((color & 0x00FF_0000) >> 16) as u8,
            a: 255,
        })
    }
}

pub fn screen_pixel_region(x: i32, y: i32, size: usize) -> Result<Vec<RgbaColor>, String> {
    let size = size.clamp(1, 31);
    let half = (size / 2) as i32;
    // SAFETY: デスクトップ DC を取得し、同じ関数内で必ず ReleaseDC する。
    unsafe {
        let hdc = GetDC(std::ptr::null_mut());
        if hdc.is_null() {
            return Err("failed to get desktop device context".to_string());
        }

        let mut pixels = Vec::with_capacity(size * size);
        for row in 0..size {
            for col in 0..size {
                let color = GetPixel(hdc, x + col as i32 - half, y + row as i32 - half);
                if color == CLR_INVALID {
                    ReleaseDC(std::ptr::null_mut(), hdc);
                    return Err("failed to sample screen pixel region".to_string());
                }
                pixels.push(RgbaColor {
                    r: (color & 0x0000_00FF) as u8,
                    g: ((color & 0x0000_FF00) >> 8) as u8,
                    b: ((color & 0x00FF_0000) >> 16) as u8,
                    a: 255,
                });
            }
        }
        ReleaseDC(std::ptr::null_mut(), hdc);
        Ok(pixels)
    }
}
