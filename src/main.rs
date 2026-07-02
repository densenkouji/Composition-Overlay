#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod app_state;
mod color_tools;
mod custom_templates;
mod overlay;
mod platform;
mod presets;
mod storage;
mod templates;
mod views;

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

use axum::{Router, routing::get};
use serde::Serialize;
use tauri::{
    Emitter, Manager, Monitor, PhysicalPosition, PhysicalSize,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use app_state::SharedState;

/// 優先ループバックポート。IANA User-Ports (1024-49151) から選択し、
/// OS 予約の Dynamic/Private 域 (49152-65535) を避ける。
/// 起動時に使用中なら OS 割当の一時ポートにフォールバックする。
const PREFERRED_PORT: u16 = 38713;
const LOOPBACK_IP: &str = "127.0.0.1";

struct ShutdownState {
    shutdown_tx: Arc<Mutex<Option<tokio::sync::oneshot::Sender<()>>>>,
}

#[derive(Default)]
struct OverlayWindowRuntimeState {
    suppress_bounds_sync: AtomicBool,
    eyedropper_capture_active: AtomicBool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct MonitorInfo {
    id: String,
    name: String,
    is_primary: bool,
    scale_factor: f64,
    bounds: app_state::Bounds,
    work_area: app_state::Bounds,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RegisteredHotkey {
    action: String,
    label: String,
    shortcut: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HotkeyRegistrationWarning {
    kind: String,
    action: Option<String>,
    label: Option<String>,
    shortcut: String,
    message: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct HotkeyRegistrationReport {
    registered: Vec<RegisteredHotkey>,
    warnings: Vec<HotkeyRegistrationWarning>,
}

struct HotkeyRuntimeState {
    registered: Mutex<Vec<String>>,
    temporary_previous_visible: Mutex<Option<bool>>,
    tray_available: AtomicBool,
    is_exiting: AtomicBool,
}

impl Default for HotkeyRuntimeState {
    fn default() -> Self {
        Self {
            registered: Mutex::new(Vec::new()),
            temporary_previous_visible: Mutex::new(None),
            tray_available: AtomicBool::new(false),
            is_exiting: AtomicBool::new(false),
        }
    }
}

#[derive(Clone, Copy)]
enum HotkeyAction {
    ToggleOverlay,
    ToggleClickThrough,
    TemporaryOverlay,
    ShowControlPanel,
}

impl HotkeyAction {
    fn key(self) -> &'static str {
        match self {
            HotkeyAction::ToggleOverlay => "toggleOverlay",
            HotkeyAction::ToggleClickThrough => "toggleClickThrough",
            HotkeyAction::TemporaryOverlay => "temporaryOverlay",
            HotkeyAction::ShowControlPanel => "showControlPanel",
        }
    }

    fn label(self) -> &'static str {
        match self {
            HotkeyAction::ToggleOverlay => "表示切替",
            HotkeyAction::ToggleClickThrough => "クリック透過切替",
            HotkeyAction::TemporaryOverlay => "一時表示",
            HotkeyAction::ShowControlPanel => "パネル表示",
        }
    }
}

/// axum ルーター (API + HTML 配信) を組み立てる。
fn build_router(state: SharedState) -> Router {
    api::router(state)
        .route("/", get(views::root_handler))
        .route("/overlay", get(views::overlay_handler))
        .route("/control", get(views::control_handler))
}

fn load_initial_state() -> SharedState {
    let mut state = match storage::load_app_state() {
        Ok(Some(state)) => state,
        Ok(None) => app_state::AppState::default(),
        Err(error) => {
            eprintln!("failed to load settings; using defaults: {error}");
            let _ = storage::append_log(format!("failed to load settings: {error}"));
            app_state::AppState::default()
        }
    };

    state.version = env!("CARGO_PKG_VERSION").to_string();
    state.normalize_for_runtime();
    state.presets = match presets::list() {
        Ok(presets) => presets,
        Err(error) => {
            eprintln!("failed to load presets; continuing with empty list: {error}");
            let _ = storage::append_log(format!("failed to load presets: {error}"));
            Vec::new()
        }
    };
    state.custom_templates = match custom_templates::list() {
        Ok(templates) => templates,
        Err(error) => {
            eprintln!("failed to load custom templates; continuing with empty list: {error}");
            let _ = storage::append_log(format!("failed to load custom templates: {error}"));
            Vec::new()
        }
    };

    Arc::new(std::sync::RwLock::new(state))
}

// ---- Tauri commands (OS/ウィンドウ操作は invoke が担う、ADR-0001) ----

/// Overlay のクリック透過を切り替える。
#[tauri::command]
fn set_overlay_click_through(app: tauri::AppHandle, enabled: bool) -> Result<(), String> {
    {
        let shared = app.state::<SharedState>();
        let mut guard = shared.write().expect("state lock poisoned");
        if let Some(overlay) = active_overlay_mut(&mut guard) {
            overlay.set_click_through_mode(enabled);
        }
        storage::save_app_state(&guard).map_err(|e| e.to_string())?;
    }
    if let Some(window) = app.get_webview_window("overlay") {
        platform::set_click_through(&window, enabled).map_err(|e| e.to_string())?;
    }
    notify_control_refresh(&app);
    notify_overlay_refresh_handle(&app);
    Ok(())
}

/// Overlay の操作モードを切り替える。
#[tauri::command]
fn set_overlay_mode(app: tauri::AppHandle, mode: String) -> Result<app_state::AppState, String> {
    let (state, click_through, expand_for_eyedropper, restore_after_eyedropper) = {
        let shared = app.state::<SharedState>();
        let mut guard = shared.write().expect("state lock poisoned");
        let Some(overlay) = active_overlay_mut(&mut guard) else {
            return Ok(guard.clone());
        };
        let expand_for_eyedropper = mode == "tool"
            && overlay
                .tool_state
                .active_tool
                .as_deref()
                .is_some_and(|tool| tool == "eyedropper");
        let restore_after_eyedropper = mode != "tool"
            && app
                .state::<OverlayWindowRuntimeState>()
                .eyedropper_capture_active
                .load(Ordering::SeqCst);
        overlay.set_interaction_mode(&mode)?;
        let click_through = overlay.click_through;
        storage::save_app_state(&guard).map_err(|e| e.to_string())?;
        (
            guard.clone(),
            click_through,
            expand_for_eyedropper,
            restore_after_eyedropper,
        )
    };

    if let Some(window) = app.get_webview_window("overlay") {
        platform::set_click_through(&window, click_through).map_err(|e| e.to_string())?;
    }
    if expand_for_eyedropper {
        expand_overlay_window_for_eyedropper(&app)?;
    } else if restore_after_eyedropper {
        restore_overlay_window_after_eyedropper(&app, &state)?;
    }
    notify_control_refresh(&app);
    notify_overlay_refresh_handle(&app);
    Ok(state)
}

/// Overlay の表示/非表示を切り替える。
#[tauri::command]
fn set_overlay_visible(app: tauri::AppHandle, visible: bool) -> Result<(), String> {
    apply_overlay_window_visibility(&app, visible)
}

/// 画面上のピクセル色を取得する。
#[tauri::command]
fn sample_screen_color(x: f64, y: f64) -> Result<app_state::PickedColor, String> {
    let position = app_state::Point { x, y };
    let rgb = platform::screen_pixel_color(x.round() as i32, y.round() as i32)?;
    Ok(color_tools::picked_color_at(position, rgb))
}

/// 画面上の周辺ピクセルを取得する。
#[tauri::command]
fn sample_screen_region(
    x: f64,
    y: f64,
    size: usize,
) -> Result<color_tools::ScreenSampleRegion, String> {
    let size = match size {
        0..=5 => 5,
        6..=7 => 7,
        8..=11 => 11,
        _ => 15,
    };
    let pixels = platform::screen_pixel_region(x.round() as i32, y.round() as i32, size)?;
    let center_index = (size * size) / 2;
    let center_rgb = pixels
        .get(center_index)
        .cloned()
        .ok_or_else(|| "screen pixel region did not include center pixel".to_string())?;
    Ok(color_tools::ScreenSampleRegion {
        x: x.round() as i32,
        y: y.round() as i32,
        size,
        center_color: color_tools::picked_color_at(app_state::Point { x, y }, center_rgb),
        pixels,
    })
}

/// Control Panel を表示してフォーカスする。
#[tauri::command]
fn show_control_panel(app: tauri::AppHandle) -> Result<(), String> {
    show_control_panel_window(&app)
}

/// 現在の設定に基づいてグローバルホットキーを再登録する。
#[tauri::command]
fn register_hotkeys(app: tauri::AppHandle) -> Result<HotkeyRegistrationReport, String> {
    register_configured_hotkeys(&app)
}

/// 利用可能なモニター一覧を返す。
#[tauri::command]
fn list_monitors(app: tauri::AppHandle) -> Result<Vec<MonitorInfo>, String> {
    available_monitor_infos(&app)
}

/// Overlay を指定モニター全体へフィットする。
#[tauri::command(rename_all = "camelCase")]
fn fit_overlay_to_monitor(
    app: tauri::AppHandle,
    monitor_id: Option<String>,
) -> Result<app_state::AppState, String> {
    fit_active_overlay_to_monitor(&app, monitor_id)
}

/// Overlay の位置・サイズを数値指定で適用する。
#[tauri::command(rename_all = "camelCase")]
fn apply_overlay_bounds(
    app: tauri::AppHandle,
    monitor_id: Option<String>,
    bounds: app_state::Bounds,
    sizing: app_state::OverlaySizing,
    bounds_frame_visible: Option<bool>,
) -> Result<app_state::AppState, String> {
    apply_active_overlay_bounds(&app, monitor_id, bounds, sizing, bounds_frame_visible)
}

/// Overlay をマウスドラッグで移動する。
#[tauri::command(rename_all = "camelCase")]
fn move_overlay_window(app: tauri::AppHandle, x: f64, y: f64) -> Result<app_state::Bounds, String> {
    let Some(window) = app.get_webview_window("overlay") else {
        return Err("overlay window not found".to_string());
    };
    let size = window.inner_size().map_err(|e| e.to_string())?;
    let bounds = app_state::Bounds {
        x,
        y,
        width: size.width as f64,
        height: size.height as f64,
    };
    window
        .set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32))
        .map_err(|e| e.to_string())?;
    sync_active_overlay_window_bounds(&app, bounds.clone())?;
    Ok(bounds)
}

/// Overlay へ再描画を促すイベントを送る。Control Panel が状態更新 (PATCH /state)
/// に成功した直後に呼び、ポーリング待ちを介さず即時反映する (NFR-PF-03)。
#[tauri::command]
fn notify_overlay_refresh(app: tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("overlay") {
        let _ = window.emit("overlay:refresh", ());
    }
}

fn notify_control_refresh(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("control") {
        let _ = window.emit("control:refresh", ());
    }
}

fn notify_overlay_refresh_handle(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("overlay") {
        let _ = window.emit("overlay:refresh", ());
    }
}

fn notify_overlay_window_bounds(app: &tauri::AppHandle, bounds: &app_state::Bounds) {
    if let Some(window) = app.get_webview_window("overlay") {
        let _ = window.emit("overlay:window-bounds", bounds);
    }
}

fn apply_overlay_window_visibility(app: &tauri::AppHandle, visible: bool) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("overlay") {
        if visible {
            window.show().map_err(|e| e.to_string())?;
        } else {
            window.hide().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn show_control_panel_window(app: &tauri::AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("control") {
        window.show().map_err(|e| e.to_string())?;
        window.unminimize().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn active_overlay_mut(state: &mut app_state::AppState) -> Option<&mut app_state::OverlayState> {
    let active_id = state.active_overlay_id.clone();
    if let Some(index) = state
        .overlays
        .iter()
        .position(|overlay| overlay.id == active_id)
    {
        state.overlays.get_mut(index)
    } else {
        state.overlays.first_mut()
    }
}

fn active_overlay(state: &app_state::AppState) -> Option<&app_state::OverlayState> {
    state
        .overlays
        .iter()
        .find(|overlay| overlay.id == state.active_overlay_id)
        .or_else(|| state.overlays.first())
}

fn monitor_id(monitor: &Monitor, index: usize) -> String {
    let name = monitor.name().map(String::as_str).unwrap_or("display");
    let position = monitor.position();
    let size = monitor.size();
    format!(
        "{}:{}:{}:{}:{}:{}",
        index, name, position.x, position.y, size.width, size.height
    )
}

fn monitor_bounds(monitor: &Monitor) -> app_state::Bounds {
    let position = monitor.position();
    let size = monitor.size();
    app_state::Bounds {
        x: position.x as f64,
        y: position.y as f64,
        width: size.width as f64,
        height: size.height as f64,
    }
}

fn virtual_desktop_bounds(app: &tauri::AppHandle) -> Result<Option<app_state::Bounds>, String> {
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    if monitors.is_empty() {
        return Ok(None);
    }

    let mut left = f64::INFINITY;
    let mut top = f64::INFINITY;
    let mut right = f64::NEG_INFINITY;
    let mut bottom = f64::NEG_INFINITY;
    for monitor in monitors {
        let bounds = monitor_bounds(&monitor);
        left = left.min(bounds.x);
        top = top.min(bounds.y);
        right = right.max(bounds.x + bounds.width);
        bottom = bottom.max(bounds.y + bounds.height);
    }

    Ok(Some(app_state::Bounds {
        x: left,
        y: top,
        width: (right - left).max(1.0),
        height: (bottom - top).max(1.0),
    }))
}

fn work_area_bounds(monitor: &Monitor) -> app_state::Bounds {
    let work_area = monitor.work_area();
    app_state::Bounds {
        x: work_area.position.x as f64,
        y: work_area.position.y as f64,
        width: work_area.size.width as f64,
        height: work_area.size.height as f64,
    }
}

fn same_monitor(a: &Monitor, b: &Monitor) -> bool {
    a.name() == b.name() && a.position() == b.position() && a.size() == b.size()
}

fn available_monitor_infos(app: &tauri::AppHandle) -> Result<Vec<MonitorInfo>, String> {
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    let primary = app.primary_monitor().map_err(|e| e.to_string())?;
    Ok(monitors
        .iter()
        .enumerate()
        .map(|(index, monitor)| MonitorInfo {
            id: monitor_id(monitor, index),
            name: monitor
                .name()
                .cloned()
                .unwrap_or_else(|| format!("Display {}", index + 1)),
            is_primary: primary
                .as_ref()
                .map(|primary| same_monitor(primary, monitor))
                .unwrap_or(index == 0),
            scale_factor: monitor.scale_factor(),
            bounds: monitor_bounds(monitor),
            work_area: work_area_bounds(monitor),
        })
        .collect())
}

fn resolve_monitor(
    app: &tauri::AppHandle,
    monitor_id_value: Option<&str>,
) -> Result<Option<(String, Monitor)>, String> {
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    if monitors.is_empty() {
        return Ok(None);
    }

    if let Some(target_id) = monitor_id_value {
        if let Some((index, monitor)) = monitors
            .iter()
            .enumerate()
            .find(|(index, monitor)| monitor_id(monitor, *index) == target_id)
        {
            return Ok(Some((monitor_id(monitor, index), monitor.clone())));
        }
    }

    let primary = app.primary_monitor().map_err(|e| e.to_string())?;
    if let Some(primary) = primary {
        if let Some((index, monitor)) = monitors
            .iter()
            .enumerate()
            .find(|(_, monitor)| same_monitor(&primary, monitor))
        {
            return Ok(Some((monitor_id(monitor, index), monitor.clone())));
        }
    }

    Ok(monitors
        .first()
        .map(|monitor| (monitor_id(monitor, 0), monitor.clone())))
}

fn sanitize_bounds(bounds: app_state::Bounds) -> app_state::Bounds {
    app_state::Bounds {
        x: bounds.x,
        y: bounds.y,
        width: bounds.width.clamp(64.0, 65535.0),
        height: bounds.height.clamp(64.0, 65535.0),
    }
}

fn apply_overlay_window_bounds(
    app: &tauri::AppHandle,
    bounds: &app_state::Bounds,
) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("overlay") {
        window
            .set_position(PhysicalPosition::new(
                bounds.x.round() as i32,
                bounds.y.round() as i32,
            ))
            .map_err(|e| e.to_string())?;
        window
            .set_size(PhysicalSize::new(
                bounds.width.round().max(1.0) as u32,
                bounds.height.round().max(1.0) as u32,
            ))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn resume_overlay_bounds_sync_after_restore(app: &tauri::AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        app.state::<OverlayWindowRuntimeState>()
            .suppress_bounds_sync
            .store(false, Ordering::SeqCst);
    });
}

fn expand_overlay_window_for_eyedropper(app: &tauri::AppHandle) -> Result<(), String> {
    let Some(bounds) = virtual_desktop_bounds(app)? else {
        return Ok(());
    };
    let runtime = app.state::<OverlayWindowRuntimeState>();
    runtime
        .eyedropper_capture_active
        .store(true, Ordering::SeqCst);
    runtime.suppress_bounds_sync.store(true, Ordering::SeqCst);
    if let Err(error) = apply_overlay_window_bounds(app, &bounds) {
        runtime
            .eyedropper_capture_active
            .store(false, Ordering::SeqCst);
        runtime.suppress_bounds_sync.store(false, Ordering::SeqCst);
        return Err(error);
    }
    Ok(())
}

fn restore_overlay_window_after_eyedropper(
    app: &tauri::AppHandle,
    state: &app_state::AppState,
) -> Result<(), String> {
    let runtime = app.state::<OverlayWindowRuntimeState>();
    runtime
        .eyedropper_capture_active
        .store(false, Ordering::SeqCst);
    runtime.suppress_bounds_sync.store(true, Ordering::SeqCst);
    let result = active_overlay(state)
        .map(|overlay| apply_overlay_window_bounds(app, &sanitize_bounds(overlay.bounds.clone())))
        .unwrap_or(Ok(()));
    resume_overlay_bounds_sync_after_restore(app);
    result
}

fn bounds_from_position_size(
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
) -> app_state::Bounds {
    app_state::Bounds {
        x: position.x as f64,
        y: position.y as f64,
        width: size.width as f64,
        height: size.height as f64,
    }
}

fn overlay_window_bounds(window: &tauri::Window) -> Result<app_state::Bounds, String> {
    let position = window.outer_position().map_err(|e| e.to_string())?;
    let size = window.inner_size().map_err(|e| e.to_string())?;
    Ok(bounds_from_position_size(position, size))
}

fn sync_active_overlay_window_bounds(
    app: &tauri::AppHandle,
    bounds: app_state::Bounds,
) -> Result<(), String> {
    {
        let shared = app.state::<SharedState>();
        let mut guard = shared.write().expect("state lock poisoned");
        if let Some(overlay) = active_overlay_mut(&mut guard) {
            overlay.bounds = sanitize_bounds(bounds.clone());
            overlay.sizing.mode = "custom".to_string();
        }
        storage::save_app_state(&guard).map_err(|e| e.to_string())?;
    }
    notify_overlay_window_bounds(app, &bounds);
    notify_control_refresh(app);
    Ok(())
}

fn fit_active_overlay_to_monitor(
    app: &tauri::AppHandle,
    monitor_id_value: Option<String>,
) -> Result<app_state::AppState, String> {
    let Some((resolved_id, monitor)) = resolve_monitor(app, monitor_id_value.as_deref())? else {
        let shared = app.state::<SharedState>();
        return Ok(shared.read().expect("state lock poisoned").clone());
    };
    let bounds = monitor_bounds(&monitor);
    let state = {
        let shared = app.state::<SharedState>();
        let mut guard = shared.write().expect("state lock poisoned");
        if let Some(overlay) = active_overlay_mut(&mut guard) {
            overlay.monitor_id = Some(resolved_id);
            overlay.bounds = bounds.clone();
            overlay.sizing.mode = "monitor".to_string();
        }
        storage::save_app_state(&guard).map_err(|e| e.to_string())?;
        guard.clone()
    };

    let active_bounds = active_overlay(&state)
        .map(|overlay| overlay.bounds.clone())
        .unwrap_or(bounds);
    apply_overlay_window_bounds(app, &active_bounds)?;
    notify_overlay_refresh_handle(app);
    notify_control_refresh(app);
    Ok(state)
}

fn apply_active_overlay_bounds(
    app: &tauri::AppHandle,
    monitor_id_value: Option<String>,
    bounds: app_state::Bounds,
    mut sizing: app_state::OverlaySizing,
    bounds_frame_visible: Option<bool>,
) -> Result<app_state::AppState, String> {
    let bounds = sanitize_bounds(bounds);
    sizing.mode = "custom".to_string();
    let state = {
        let shared = app.state::<SharedState>();
        let mut guard = shared.write().expect("state lock poisoned");
        if let Some(overlay) = active_overlay_mut(&mut guard) {
            overlay.monitor_id = monitor_id_value;
            overlay.bounds = bounds.clone();
            overlay.sizing = sizing;
            if let Some(visible) = bounds_frame_visible {
                overlay.bounds_frame_visible = visible;
            }
        }
        storage::save_app_state(&guard).map_err(|e| e.to_string())?;
        guard.clone()
    };

    apply_overlay_window_bounds(app, &bounds)?;
    notify_overlay_refresh_handle(app);
    notify_control_refresh(app);
    Ok(state)
}

fn set_overlay_visible_in_state(
    app: &tauri::AppHandle,
    visible: bool,
    persist: bool,
) -> Result<(), String> {
    {
        let shared = app.state::<SharedState>();
        let mut guard = shared.write().expect("state lock poisoned");
        if let Some(overlay) = active_overlay_mut(&mut guard) {
            overlay.visible = visible;
        }
        if persist {
            storage::save_app_state(&guard).map_err(|e| e.to_string())?;
        }
    }
    apply_overlay_window_visibility(app, visible)?;
    notify_overlay_refresh_handle(app);
    notify_control_refresh(app);
    Ok(())
}

fn toggle_overlay_visible(app: &tauri::AppHandle) -> Result<(), String> {
    let visible = {
        let shared = app.state::<SharedState>();
        let guard = shared.read().expect("state lock poisoned");
        !active_overlay(&guard)
            .map(|overlay| overlay.visible)
            .unwrap_or(true)
    };
    set_overlay_visible_in_state(app, visible, true)
}

fn toggle_overlay_click_through(app: &tauri::AppHandle) -> Result<(), String> {
    let enabled = {
        let shared = app.state::<SharedState>();
        let mut guard = shared.write().expect("state lock poisoned");
        let Some(overlay) = active_overlay_mut(&mut guard) else {
            return Ok(());
        };
        let next_click_through = !overlay.click_through;
        overlay.set_click_through_mode(next_click_through);
        let enabled = overlay.click_through;
        storage::save_app_state(&guard).map_err(|e| e.to_string())?;
        enabled
    };

    if let Some(window) = app.get_webview_window("overlay") {
        platform::set_click_through(&window, enabled).map_err(|e| e.to_string())?;
    }
    notify_control_refresh(app);
    Ok(())
}

fn begin_temporary_overlay(app: &tauri::AppHandle) -> Result<(), String> {
    let runtime = app.state::<HotkeyRuntimeState>();
    let mut previous = runtime
        .temporary_previous_visible
        .lock()
        .expect("hotkey runtime lock poisoned");
    if previous.is_some() {
        return Ok(());
    }

    let current_visible = {
        let shared = app.state::<SharedState>();
        let guard = shared.read().expect("state lock poisoned");
        active_overlay(&guard)
            .map(|overlay| overlay.visible)
            .unwrap_or(true)
    };
    *previous = Some(current_visible);
    drop(previous);

    set_overlay_visible_in_state(app, true, false)
}

fn end_temporary_overlay(app: &tauri::AppHandle) -> Result<(), String> {
    let runtime = app.state::<HotkeyRuntimeState>();
    let restore = runtime
        .temporary_previous_visible
        .lock()
        .expect("hotkey runtime lock poisoned")
        .take();
    if let Some(visible) = restore {
        set_overlay_visible_in_state(app, visible, false)?;
    }
    Ok(())
}

fn handle_hotkey_event(
    app: &tauri::AppHandle,
    action: HotkeyAction,
    state: ShortcutState,
) -> Result<(), String> {
    match action {
        HotkeyAction::ToggleOverlay if state == ShortcutState::Released => {
            toggle_overlay_visible(app)
        }
        HotkeyAction::ToggleClickThrough if state == ShortcutState::Released => {
            toggle_overlay_click_through(app)
        }
        HotkeyAction::ShowControlPanel if state == ShortcutState::Released => {
            show_control_panel_window(app)
        }
        HotkeyAction::TemporaryOverlay if state == ShortcutState::Pressed => {
            begin_temporary_overlay(app)
        }
        HotkeyAction::TemporaryOverlay if state == ShortcutState::Released => {
            end_temporary_overlay(app)
        }
        _ => Ok(()),
    }
}

fn configured_hotkeys(settings: &app_state::HotkeySettings) -> Vec<(HotkeyAction, String)> {
    if !settings.enabled {
        return Vec::new();
    }

    [
        (HotkeyAction::ToggleOverlay, &settings.toggle_overlay),
        (
            HotkeyAction::ToggleClickThrough,
            &settings.toggle_click_through,
        ),
        (HotkeyAction::TemporaryOverlay, &settings.temporary_overlay),
        (HotkeyAction::ShowControlPanel, &settings.show_control_panel),
    ]
    .into_iter()
    .filter_map(|(action, shortcut)| {
        let shortcut = shortcut.trim();
        (!shortcut.is_empty()).then(|| (action, shortcut.to_string()))
    })
    .collect()
}

fn shortcut_conflict_key(shortcut: &str) -> String {
    let mut parts = shortcut
        .split('+')
        .map(|part| part.trim().to_ascii_lowercase())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    parts.sort();
    parts.join("+")
}

fn duplicate_hotkey_warning(
    action: HotkeyAction,
    shortcut: &str,
    first_action: HotkeyAction,
    first_shortcut: &str,
) -> HotkeyRegistrationWarning {
    HotkeyRegistrationWarning {
        kind: "duplicate".to_string(),
        action: Some(action.key().to_string()),
        label: Some(action.label().to_string()),
        shortcut: shortcut.to_string(),
        message: format!(
            "{} は {} ({}) と同じショートカットです。先に設定された {} を登録します。",
            action.label(),
            first_action.label(),
            first_shortcut,
            first_action.label()
        ),
    }
}

fn invalid_hotkey_warning(
    action: HotkeyAction,
    shortcut: &str,
    error: impl std::fmt::Display,
) -> HotkeyRegistrationWarning {
    HotkeyRegistrationWarning {
        kind: "invalid".to_string(),
        action: Some(action.key().to_string()),
        label: Some(action.label().to_string()),
        shortcut: shortcut.to_string(),
        message: format!(
            "{} ({}) はショートカットとして解釈できません: {}",
            action.label(),
            shortcut,
            error
        ),
    }
}

fn registration_hotkey_warning(
    action: HotkeyAction,
    shortcut: &str,
    error: impl std::fmt::Display,
) -> HotkeyRegistrationWarning {
    HotkeyRegistrationWarning {
        kind: "registration".to_string(),
        action: Some(action.key().to_string()),
        label: Some(action.label().to_string()),
        shortcut: shortcut.to_string(),
        message: format!(
            "{} ({}) は登録できませんでした。OS または他のアプリと競合している可能性があります: {}",
            action.label(),
            shortcut,
            error
        ),
    }
}

fn prepare_hotkey_registrations(
    shortcuts: Vec<(HotkeyAction, String)>,
) -> (
    Vec<(HotkeyAction, String, Shortcut)>,
    Vec<HotkeyRegistrationWarning>,
) {
    let mut seen = HashMap::<String, (HotkeyAction, String)>::new();
    let mut parsed_shortcuts = Vec::new();
    let mut warnings = Vec::new();

    for (action, shortcut) in shortcuts {
        let conflict_key = shortcut_conflict_key(&shortcut);
        if let Some((first_action, first_shortcut)) = seen.get(&conflict_key) {
            warnings.push(duplicate_hotkey_warning(
                action,
                &shortcut,
                *first_action,
                first_shortcut,
            ));
            continue;
        }

        match shortcut.parse::<Shortcut>() {
            Ok(parsed) => {
                seen.insert(conflict_key, (action, shortcut.clone()));
                parsed_shortcuts.push((action, shortcut, parsed));
            }
            Err(error) => warnings.push(invalid_hotkey_warning(action, &shortcut, error)),
        }
    }

    (parsed_shortcuts, warnings)
}

fn register_configured_hotkeys(app: &tauri::AppHandle) -> Result<HotkeyRegistrationReport, String> {
    let shortcuts = {
        let shared = app.state::<SharedState>();
        let guard = shared.read().expect("state lock poisoned");
        configured_hotkeys(&guard.settings.hotkeys)
    };

    let (parsed_shortcuts, warnings) = prepare_hotkey_registrations(shortcuts);
    let mut report = HotkeyRegistrationReport {
        warnings,
        ..HotkeyRegistrationReport::default()
    };

    {
        let runtime = app.state::<HotkeyRuntimeState>();
        let mut registered = runtime
            .registered
            .lock()
            .expect("hotkey runtime lock poisoned");
        if !registered.is_empty() {
            let registered_shortcuts = registered.clone();
            app.global_shortcut()
                .unregister_multiple(registered_shortcuts.iter().map(String::as_str))
                .map_err(|e| e.to_string())?;
            registered.clear();
        }
    }

    let mut active = Vec::new();
    for (action, shortcut, parsed) in parsed_shortcuts {
        match app
            .global_shortcut()
            .on_shortcut(parsed, move |app, _shortcut, event| {
                if let Err(error) = handle_hotkey_event(app, action, event.state) {
                    eprintln!("hotkey action failed: {error}");
                }
            }) {
            Ok(()) => {
                report.registered.push(RegisteredHotkey {
                    action: action.key().to_string(),
                    label: action.label().to_string(),
                    shortcut: shortcut.clone(),
                });
                active.push(shortcut);
            }
            Err(error) => report
                .warnings
                .push(registration_hotkey_warning(action, &shortcut, error)),
        }
    }

    let runtime = app.state::<HotkeyRuntimeState>();
    *runtime
        .registered
        .lock()
        .expect("hotkey runtime lock poisoned") = active;
    Ok(report)
}

#[cfg(test)]
mod hotkey_tests {
    use super::*;

    #[test]
    fn shortcut_conflict_key_ignores_case_spacing_and_order() {
        assert_eq!(
            shortcut_conflict_key("CommandOrControl + Shift + G"),
            shortcut_conflict_key("shift+commandorcontrol+g")
        );
    }

    #[test]
    fn prepare_hotkey_registrations_warns_for_duplicates() {
        let (_parsed, warnings) = prepare_hotkey_registrations(vec![
            (
                HotkeyAction::ToggleOverlay,
                "CommandOrControl+Shift+G".to_string(),
            ),
            (
                HotkeyAction::ShowControlPanel,
                "CommandOrControl+Shift+G".to_string(),
            ),
        ]);

        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].kind, "duplicate");
        assert_eq!(warnings[0].action.as_deref(), Some("showControlPanel"));
    }
}

fn create_tray(app: &tauri::App) -> tauri::Result<()> {
    let show_control = MenuItem::with_id(
        app,
        "show-control",
        "Show Control Panel",
        true,
        None::<&str>,
    )?;
    let toggle_overlay =
        MenuItem::with_id(app, "toggle-overlay", "Toggle Overlay", true, None::<&str>)?;
    let toggle_click = MenuItem::with_id(
        app,
        "toggle-click-through",
        "Toggle Click Through",
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &show_control,
            &toggle_overlay,
            &toggle_click,
            &separator,
            &quit,
        ],
    )?;

    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("Composition Overlay")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show-control" => {
                let _ = show_control_panel_window(app);
            }
            "toggle-overlay" => {
                let _ = toggle_overlay_visible(app);
            }
            "toggle-click-through" => {
                let _ = toggle_overlay_click_through(app);
            }
            "quit" => {
                begin_app_exit(app);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click {
                button,
                button_state,
                ..
            } if button == MouseButton::Left && button_state == MouseButtonState::Up => {
                let _ = show_control_panel_window(tray.app_handle());
            }
            TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => {
                let _ = show_control_panel_window(tray.app_handle());
            }
            _ => {}
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        tray = tray.icon(icon);
    }
    tray.build(app)?;
    Ok(())
}

fn begin_app_exit(app: &tauri::AppHandle) {
    let runtime = app.state::<HotkeyRuntimeState>();
    if runtime.is_exiting.swap(true, Ordering::SeqCst) {
        return;
    }

    if let Some(window) = app.get_webview_window("overlay") {
        if let Err(error) = platform::set_click_through(&window, false) {
            eprintln!("failed to disable overlay click-through before exit: {error}");
        }
        if let Err(error) = window.destroy() {
            eprintln!("failed to destroy overlay window before exit: {error}");
        }
    }

    if let Some(window) = app.get_webview_window("control") {
        if let Err(error) = window.destroy() {
            eprintln!("failed to destroy control window before exit: {error}");
        }
    }
}

fn apply_initial_overlay_layout(app: &tauri::AppHandle) -> Result<(), String> {
    let initial = {
        let shared = app.state::<SharedState>();
        let guard = shared.read().expect("state lock poisoned");
        active_overlay(&guard).cloned().unwrap_or_default()
    };

    if initial.sizing.mode == "monitor" {
        fit_active_overlay_to_monitor(app, initial.monitor_id)?;
    } else {
        apply_overlay_window_bounds(app, &sanitize_bounds(initial.bounds))?;
    }
    Ok(())
}

async fn bind_preferred_port() -> std::io::Result<(tokio::net::TcpListener, u16)> {
    let preferred_addr = format!("{LOOPBACK_IP}:{PREFERRED_PORT}");
    match tokio::net::TcpListener::bind(&preferred_addr).await {
        Ok(listener) => Ok((listener, PREFERRED_PORT)),
        Err(preferred_err) => {
            eprintln!(
                "port {PREFERRED_PORT} is unavailable ({preferred_err}); falling back to an ephemeral port",
            );
            let listener = tokio::net::TcpListener::bind(format!("{LOOPBACK_IP}:0")).await?;
            let port = listener.local_addr()?.port();
            Ok((listener, port))
        }
    }
}

/// サーバ単体モード (`-s [ip[:port]]`)。ブラウザで API/UI を確認できる。
fn run_server_mode(bind_addr: String) {
    println!("Server mode: binding to http://{bind_addr}");
    let _ = storage::append_log(format!("server mode binding {bind_addr}"));

    let runtime = tokio::runtime::Runtime::new().expect("failed to create tokio runtime");
    let state = load_initial_state();

    runtime.block_on(async move {
        let listener = match tokio::net::TcpListener::bind(&bind_addr).await {
            Ok(listener) => listener,
            Err(error) => {
                eprintln!("failed to bind {bind_addr}: {error}");
                eprintln!(
                    "tip: another process may already be using that port; try `-s {LOOPBACK_IP}:PORT`"
                );
                return;
            }
        };

        let actual = listener
            .local_addr()
            .map(|a| a.to_string())
            .unwrap_or_else(|_| bind_addr.clone());
        println!("Listening on http://{actual}");
        println!("Press Ctrl+C to stop the server.");
        let _ = storage::append_log(format!("server mode listening {actual}"));

        if let Err(error) = axum::serve(listener, build_router(state))
            .with_graceful_shutdown(async {
                tokio::signal::ctrl_c()
                    .await
                    .expect("failed to listen for Ctrl+C");
            })
            .await
        {
            eprintln!("axum server stopped unexpectedly: {error}");
        }
    });
}

fn shutdown_server(
    shutdown_tx: &Arc<Mutex<Option<tokio::sync::oneshot::Sender<()>>>>,
    cleanup_done: &Arc<AtomicBool>,
) {
    if cleanup_done.swap(true, Ordering::SeqCst) {
        return;
    }
    if let Ok(mut guard) = shutdown_tx.lock() {
        if let Some(tx) = guard.take() {
            let _ = tx.send(());
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|arg| arg == "-s") {
        let ip_arg = args
            .get(pos + 1)
            .cloned()
            .unwrap_or_else(|| "127.0.0.1".to_string());
        let bind_addr = if ip_arg.contains(':') {
            ip_arg
        } else {
            format!("{ip_arg}:8000")
        };
        run_server_mode(bind_addr);
        return;
    }

    let shutdown_inner = Arc::new(Mutex::new(None::<tokio::sync::oneshot::Sender<()>>));
    let cleanup_done = Arc::new(AtomicBool::new(false));
    let shutdown_for_event = Arc::clone(&shutdown_inner);
    let cleanup_for_event = Arc::clone(&cleanup_done);
    let shutdown_for_run = Arc::clone(&shutdown_inner);
    let cleanup_for_run = Arc::clone(&cleanup_done);

    let app = tauri::Builder::default()
        .manage(ShutdownState {
            shutdown_tx: shutdown_inner,
        })
        .manage(HotkeyRuntimeState::default())
        .manage(OverlayWindowRuntimeState::default())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            set_overlay_click_through,
            set_overlay_mode,
            set_overlay_visible,
            show_control_panel,
            register_hotkeys,
            list_monitors,
            fit_overlay_to_monitor,
            apply_overlay_bounds,
            move_overlay_window,
            notify_overlay_refresh,
            sample_screen_color,
            sample_screen_region
        ])
        .setup(move |app| {
            // 共有状態を生成し、axum と Tauri command で共有する。
            let shared = load_initial_state();
            app.manage(shared.clone());

            // サーバはポート確定 (成功) かエラーを報告する。
            let (ready_tx, ready_rx) = mpsc::channel::<Result<u16, String>>();
            let (server_shutdown_tx, server_shutdown_rx) = tokio::sync::oneshot::channel::<()>();
            {
                let state = app.state::<ShutdownState>();
                *state.shutdown_tx.lock().unwrap() = Some(server_shutdown_tx);
            }

            let server_state = shared.clone();
            tauri::async_runtime::spawn(async move {
                let (listener, port) = match bind_preferred_port().await {
                    Ok(pair) => pair,
                    Err(error) => {
                        let _ = ready_tx.send(Err(format!("failed to bind loopback: {error}")));
                        return;
                    }
                };
                let _ = ready_tx.send(Ok(port));

                if let Err(error) = axum::serve(listener, build_router(server_state))
                    .with_graceful_shutdown(async move {
                        server_shutdown_rx.await.ok();
                    })
                    .await
                {
                    eprintln!("axum server stopped unexpectedly: {error}");
                }
            });

            let port = ready_rx
                .recv_timeout(Duration::from_secs(10))
                .map_err(|error| {
                    std::io::Error::other(format!("server startup timed out: {error}"))
                })?
                .map_err(std::io::Error::other)?;

            println!("Serving UI at http://{LOOPBACK_IP}:{port}/");
            let _ = storage::append_log(format!("tauri server listening {LOOPBACK_IP}:{port}"));

            // Overlay ウィンドウ (透明・最前面・クリック透過)。
            let overlay_url = format!("http://{LOOPBACK_IP}:{port}/overlay");
            let overlay_window = overlay::create_overlay(app.handle(), &overlay_url)?;
            if let Err(error) = apply_initial_overlay_layout(app.handle()) {
                eprintln!("failed to apply initial overlay layout: {error}");
            }

            let initial_overlay = {
                let guard = shared.read().expect("state lock poisoned");
                active_overlay(&guard).cloned().unwrap_or_default()
            };
            if !initial_overlay.visible {
                let _ = overlay_window.hide();
            }
            if let Err(error) =
                platform::set_click_through(&overlay_window, initial_overlay.click_through)
            {
                eprintln!("failed to apply initial click-through: {error}");
            }

            // Control Panel ウィンドウ。
            let control_url = format!("http://{LOOPBACK_IP}:{port}/control");
            overlay::create_control_panel(app.handle(), &control_url)?;

            match register_configured_hotkeys(app.handle()) {
                Ok(report) => {
                    for warning in report.warnings {
                        eprintln!("global hotkey warning: {}", warning.message);
                    }
                }
                Err(error) => {
                    eprintln!("failed to register global hotkeys: {error}");
                }
            }
            if let Err(error) = create_tray(app) {
                eprintln!("failed to create tray icon: {error}");
            } else {
                app.state::<HotkeyRuntimeState>()
                    .tray_available
                    .store(true, Ordering::SeqCst);
            }

            Ok(())
        })
        .on_window_event(move |window, event| {
            if window.label() == "overlay" {
                match event {
                    tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) => {
                        if window
                            .app_handle()
                            .state::<OverlayWindowRuntimeState>()
                            .suppress_bounds_sync
                            .load(Ordering::SeqCst)
                        {
                            return;
                        }
                        if let Ok(bounds) = overlay_window_bounds(window) {
                            let app_handle = window.app_handle();
                            if let Err(error) =
                                sync_active_overlay_window_bounds(app_handle, bounds)
                            {
                                eprintln!("failed to sync overlay window bounds: {error}");
                            }
                        }
                    }
                    _ => {}
                }
            } else if window.label() == "control" {
                match event {
                    tauri::WindowEvent::CloseRequested { api, .. } => {
                        let app_handle = window.app_handle();
                        let runtime = app_handle.state::<HotkeyRuntimeState>();
                        let tray_available = runtime.tray_available.load(Ordering::SeqCst);
                        let is_exiting = runtime.is_exiting.load(Ordering::SeqCst);
                        if tray_available && !is_exiting {
                            api.prevent_close();
                            let _ = window.hide();
                        }
                    }
                    tauri::WindowEvent::Destroyed => {
                        let app_handle = window.app_handle();
                        let is_exiting = app_handle
                            .state::<HotkeyRuntimeState>()
                            .is_exiting
                            .load(Ordering::SeqCst);
                        shutdown_server(&shutdown_for_event, &cleanup_for_event);
                        if !is_exiting {
                            begin_app_exit(app_handle);
                            app_handle.exit(0);
                        }
                    }
                    _ => {}
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(move |app, event| match event {
        tauri::RunEvent::ExitRequested { .. } => {
            begin_app_exit(app);
            shutdown_server(&shutdown_for_run, &cleanup_for_run);
        }
        tauri::RunEvent::Exit => {
            shutdown_server(&shutdown_for_run, &cleanup_for_run);
        }
        _ => {}
    });
}
