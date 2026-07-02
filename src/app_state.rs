//! アプリ全体の状態 (AppState) と関連型。
//!
//! 状態の単一の真実 (source of truth) は Rust 側の `AppState` であり、
//! axum API と Tauri command の双方が同一インスタンスを共有する (ADR-0001)。

use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};

use crate::templates::primitives::Primitive;

/// axum / Tauri 双方で共有するスレッドセーフな状態ハンドル。
pub type SharedState = Arc<RwLock<AppState>>;

pub const DEFAULT_TEMPLATE_ID: &str = "rule-of-thirds";
pub const DEFAULT_TEMPLATE_OPACITY: f64 = 0.3;
pub const DEFAULT_LINE_COLOR: &str = "#3BA7FF";

/// アプリ全体の状態。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub version: String,
    pub active_overlay_id: String,
    pub overlays: Vec<OverlayState>,
    #[serde(default)]
    pub presets: Vec<PresetSummary>,
    #[serde(default)]
    pub custom_templates: Vec<CustomTemplate>,
    #[serde(default)]
    pub settings: Settings,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_string(),
            active_overlay_id: "overlay-main".to_string(),
            overlays: vec![OverlayState::default()],
            presets: Vec::new(),
            custom_templates: Vec::new(),
            settings: Settings::default(),
        }
    }
}

impl AppState {
    pub fn normalize_for_runtime(&mut self) {
        if self.overlays.is_empty() {
            self.overlays.push(OverlayState::default());
        }
        if !self
            .overlays
            .iter()
            .any(|overlay| overlay.id == self.active_overlay_id)
        {
            self.active_overlay_id = self.overlays[0].id.clone();
        }
        for overlay in &mut self.overlays {
            overlay.ensure_default_template_layer();
        }
    }
}

/// プリセット一覧表示用の軽量情報。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetSummary {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub template_count: usize,
}

/// JSON 入出力で扱うプリセット本体。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub overlay: OverlayState,
}

/// ユーザー定義テンプレート。Phase 7 では固定プリミティブ列として扱い、
/// パラメータ化や式評価は Phase 7 の範囲外とする。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTemplate {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub primitives: Vec<Primitive>,
}

impl Preset {
    pub fn summary(&self) -> PresetSummary {
        PresetSummary {
            id: self.id.clone(),
            name: self.name.clone(),
            created_at: self.created_at,
            updated_at: self.updated_at,
            template_count: self.overlay.template_layers.len(),
        }
    }
}

/// アプリ設定。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub theme: String,
    pub language: String,
    pub launch_at_startup: bool,
    #[serde(default = "default_control_panel_collapsed")]
    pub control_panel_collapsed: bool,
    #[serde(default)]
    pub hotkeys: HotkeySettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "system".to_string(),
            language: default_language(),
            launch_at_startup: false,
            control_panel_collapsed: default_control_panel_collapsed(),
            hotkeys: HotkeySettings::default(),
        }
    }
}

fn default_control_panel_collapsed() -> bool {
    true
}

fn default_language() -> String {
    language_from_locale(detect_os_locale().as_deref().unwrap_or("en")).to_string()
}

fn language_from_locale(locale: &str) -> &'static str {
    if locale.trim().to_ascii_lowercase().starts_with("ja") {
        "ja"
    } else {
        "en"
    }
}

#[cfg(target_os = "windows")]
fn detect_os_locale() -> Option<String> {
    use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;

    const LOCALE_NAME_MAX_LENGTH: usize = 85;
    let mut buffer = [0u16; LOCALE_NAME_MAX_LENGTH];
    let len =
        unsafe { GetUserDefaultLocaleName(buffer.as_mut_ptr(), LOCALE_NAME_MAX_LENGTH as i32) };
    if len <= 1 {
        return None;
    }
    Some(String::from_utf16_lossy(&buffer[..(len as usize - 1)]))
}

#[cfg(not(target_os = "windows"))]
fn detect_os_locale() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|key| {
            std::env::var(key)
                .ok()
                .filter(|value| !value.trim().is_empty())
        })
}

/// グローバルホットキー設定。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeySettings {
    pub enabled: bool,
    pub toggle_overlay: String,
    pub toggle_click_through: String,
    pub temporary_overlay: String,
    pub show_control_panel: String,
}

impl Default for HotkeySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            toggle_overlay: "CommandOrControl+Shift+G".to_string(),
            toggle_click_through: "CommandOrControl+Shift+C".to_string(),
            temporary_overlay: "CommandOrControl+Shift+Space".to_string(),
            show_control_panel: "CommandOrControl+Shift+O".to_string(),
        }
    }
}

/// 1 つの Overlay ウィンドウの状態。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayState {
    pub id: String,
    pub name: String,
    pub monitor_id: Option<String>,
    pub visible: bool,
    pub click_through: bool,
    #[serde(default = "default_overlay_mode")]
    pub mode: String,
    pub always_on_top: bool,
    pub bounds: Bounds,
    #[serde(default)]
    pub sizing: OverlaySizing,
    #[serde(default = "default_bounds_frame_visible")]
    pub bounds_frame_visible: bool,
    pub transform: Transform,
    pub template_layers: Vec<TemplateLayer>,
    #[serde(default)]
    pub image_layers: Vec<ImageLayer>,
    #[serde(default)]
    pub tool_state: ToolState,
}

impl Default for OverlayState {
    fn default() -> Self {
        Self {
            id: "overlay-main".to_string(),
            name: "Main Overlay".to_string(),
            monitor_id: None,
            visible: true,
            click_through: true,
            mode: default_overlay_mode(),
            always_on_top: true,
            bounds: Bounds {
                x: 0.0,
                y: 0.0,
                width: 1920.0,
                height: 1080.0,
            },
            sizing: OverlaySizing::default(),
            bounds_frame_visible: default_bounds_frame_visible(),
            transform: Transform::default(),
            template_layers: vec![TemplateLayer::default()],
            image_layers: Vec::new(),
            tool_state: ToolState::default(),
        }
    }
}

impl OverlayState {
    pub fn ensure_default_template_layer(&mut self) {
        if self.template_layers.is_empty() {
            self.template_layers.push(TemplateLayer::default());
        }
    }

    pub fn set_click_through_mode(&mut self, enabled: bool) {
        self.click_through = enabled;
        if self.mode != "tool" {
            self.mode = if enabled { "view" } else { "edit" }.to_string();
            self.tool_state.active_tool = None;
            self.tool_state.previous_click_through = None;
        }
    }

    pub fn set_interaction_mode(&mut self, mode: &str) -> Result<(), String> {
        match mode {
            "view" => {
                if self.mode == "tool" {
                    self.click_through = self
                        .tool_state
                        .previous_click_through
                        .take()
                        .unwrap_or(true);
                    self.mode = if self.click_through { "view" } else { "edit" }.to_string();
                } else {
                    self.click_through = true;
                    self.tool_state.previous_click_through = None;
                    self.mode = "view".to_string();
                }
                self.tool_state.active_tool = None;
            }
            "edit" => {
                self.click_through = false;
                self.mode = "edit".to_string();
                self.tool_state.active_tool = None;
                self.tool_state.previous_click_through = None;
            }
            "tool" => {
                if self.mode != "tool" {
                    self.tool_state.previous_click_through = Some(self.click_through);
                }
                self.click_through = false;
                self.mode = "tool".to_string();
            }
            _ => return Err(format!("unsupported overlay mode: {mode}")),
        }
        Ok(())
    }
}

fn default_overlay_mode() -> String {
    "view".to_string()
}

fn default_bounds_frame_visible() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Overlay ウィンドウのサイズ・フィット設定。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlaySizing {
    /// "monitor" | "custom"
    pub mode: String,
    pub lock_aspect_ratio: bool,
    pub aspect_width: f64,
    pub aspect_height: f64,
}

impl Default for OverlaySizing {
    fn default() -> Self {
        Self {
            mode: "monitor".to_string(),
            lock_aspect_ratio: false,
            aspect_width: 16.0,
            aspect_height: 9.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transform {
    pub rotation: f64,
    pub flip_x: bool,
    pub flip_y: bool,
    pub scale: f64,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            rotation: 0.0,
            flip_x: false,
            flip_y: false,
            scale: 1.0,
        }
    }
}

/// Overlay 上に重ねるテンプレートレイヤー。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateLayer {
    pub template_id: String,
    pub visible: bool,
    pub opacity: f64,
    pub style: LayerStyle,
    #[serde(default)]
    pub params: serde_json::Map<String, serde_json::Value>,
}

/// Overlay 上に重ねる画像レイヤー。画像データ本体は AppState に埋め込まず、
/// ユーザーが選択したローカルファイルへの参照だけを保持する。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageLayer {
    pub id: String,
    pub name: String,
    pub source: ImageSource,
    pub visible: bool,
    pub locked: bool,
    pub opacity: f64,
    pub bounds: Bounds,
    pub transform: ImageTransform,
    pub blend_mode: String,
    #[serde(default)]
    pub natural_width: Option<f64>,
    #[serde(default)]
    pub natural_height: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageSource {
    #[serde(rename = "type")]
    pub source_type: String,
    pub path: Option<String>,
}

impl Default for ImageSource {
    fn default() -> Self {
        Self {
            source_type: "local-file".to_string(),
            path: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageTransform {
    pub rotation: f64,
    pub flip_x: bool,
    pub flip_y: bool,
}

impl Default for ImageTransform {
    fn default() -> Self {
        Self {
            rotation: 0.0,
            flip_x: false,
            flip_y: false,
        }
    }
}

/// Interactive Tool 系の状態。Designer-0 では保存・復元と mode 復帰の土台だけを持つ。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolState {
    #[serde(default)]
    pub active_tool: Option<String>,
    #[serde(default)]
    pub previous_click_through: Option<bool>,
    #[serde(default)]
    pub measure: MeasureState,
    #[serde(default)]
    pub eyedropper: EyedropperState,
    #[serde(default)]
    pub contrast_checker: ContrastCheckerState,
}

impl Default for ToolState {
    fn default() -> Self {
        Self {
            active_tool: None,
            previous_click_through: None,
            measure: MeasureState::default(),
            eyedropper: EyedropperState::default(),
            contrast_checker: ContrastCheckerState::default(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasureState {
    pub mode: String,
    #[serde(default = "default_measure_keep_measurements")]
    pub keep_measurements: bool,
    #[serde(default = "default_measure_snap")]
    pub snap: bool,
    #[serde(default = "default_measure_show_angle")]
    pub show_angle: bool,
    #[serde(default = "default_measure_show_aspect_ratio")]
    pub show_aspect_ratio: bool,
    #[serde(default)]
    pub measurements: Vec<Measurement>,
}

impl Default for MeasureState {
    fn default() -> Self {
        Self {
            mode: "line".to_string(),
            keep_measurements: default_measure_keep_measurements(),
            snap: default_measure_snap(),
            show_angle: default_measure_show_angle(),
            show_aspect_ratio: default_measure_show_aspect_ratio(),
            measurements: Vec::new(),
        }
    }
}

fn default_measure_keep_measurements() -> bool {
    false
}

fn default_measure_snap() -> bool {
    true
}

fn default_measure_show_angle() -> bool {
    true
}

fn default_measure_show_aspect_ratio() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Measurement {
    pub id: String,
    #[serde(rename = "type")]
    pub measurement_type: String,
    pub start: Point,
    pub end: Point,
    pub delta: Point,
    pub distance: f64,
    pub angle: f64,
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
    #[serde(default)]
    pub aspect_ratio: Option<f64>,
    #[serde(default)]
    pub center: Option<Point>,
    pub pinned: bool,
    pub created_at: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EyedropperState {
    #[serde(default)]
    pub current_color: Option<PickedColor>,
    #[serde(default)]
    pub history: Vec<PickedColor>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default = "default_eyedropper_display_format")]
    pub display_format: String,
    #[serde(default)]
    pub auto_copy: bool,
    #[serde(default = "default_eyedropper_loupe_size")]
    pub loupe_size: usize,
    #[serde(default = "default_eyedropper_loupe_zoom")]
    pub loupe_zoom: usize,
}

impl Default for EyedropperState {
    fn default() -> Self {
        Self {
            current_color: None,
            history: Vec::new(),
            last_error: None,
            display_format: default_eyedropper_display_format(),
            auto_copy: false,
            loupe_size: default_eyedropper_loupe_size(),
            loupe_zoom: default_eyedropper_loupe_zoom(),
        }
    }
}

fn default_eyedropper_display_format() -> String {
    "hex".to_string()
}

fn default_eyedropper_loupe_size() -> usize {
    7
}

fn default_eyedropper_loupe_zoom() -> usize {
    8
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedColor {
    pub position: Point,
    pub hex: String,
    pub rgb: RgbaColor,
    pub hsl: HslColor,
    pub hsv: HsvColor,
    #[serde(default)]
    pub oklch: Option<OklchColor>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RgbaColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HslColor {
    pub h: f64,
    pub s: f64,
    pub l: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HsvColor {
    pub h: f64,
    pub s: f64,
    pub v: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OklchColor {
    pub l: f64,
    pub c: f64,
    pub h: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContrastCheckerState {
    pub foreground: String,
    pub background: String,
    pub contrast_ratio: f64,
}

impl Default for ContrastCheckerState {
    fn default() -> Self {
        Self {
            foreground: "#FFFFFF".to_string(),
            background: "#000000".to_string(),
            contrast_ratio: 21.0,
        }
    }
}

impl Default for TemplateLayer {
    fn default() -> Self {
        Self {
            template_id: DEFAULT_TEMPLATE_ID.to_string(),
            visible: true,
            opacity: DEFAULT_TEMPLATE_OPACITY,
            style: LayerStyle::default(),
            params: serde_json::Map::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerStyle {
    pub line_color: String,
    pub line_width: f64,
    /// "solid" | "dashed"
    pub line_style: String,
}

impl Default for LayerStyle {
    fn default() -> Self {
        Self {
            line_color: DEFAULT_LINE_COLOR.to_string(),
            line_width: 1.5,
            line_style: "solid".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_has_one_overlay_with_default_layer() {
        let state = AppState::default();
        assert_eq!(state.active_overlay_id, "overlay-main");
        assert_eq!(state.overlays.len(), 1);
        assert!(state.settings.control_panel_collapsed);
        let overlay = &state.overlays[0];
        assert!(overlay.click_through);
        assert_eq!(overlay.mode, "view");
        assert!(overlay.always_on_top);
        assert_eq!(overlay.template_layers.len(), 1);
        assert_eq!(overlay.template_layers[0].template_id, "rule-of-thirds");
        assert_eq!(overlay.template_layers[0].opacity, 0.3);
        assert_eq!(overlay.template_layers[0].style.line_color, "#3BA7FF");
        assert!(overlay.image_layers.is_empty());
        assert!(overlay.tool_state.active_tool.is_none());
        assert_eq!(overlay.tool_state.measure.mode, "line");
        assert!(!overlay.tool_state.measure.keep_measurements);
        assert!(overlay.tool_state.measure.snap);
        assert!(overlay.tool_state.measure.show_angle);
        assert!(overlay.tool_state.measure.show_aspect_ratio);
        assert_eq!(overlay.tool_state.contrast_checker.contrast_ratio, 21.0);
    }

    #[test]
    fn default_language_uses_japanese_only_for_ja_locales() {
        assert_eq!(language_from_locale("ja-JP"), "ja");
        assert_eq!(language_from_locale("ja"), "ja");
        assert_eq!(language_from_locale("en-US"), "en");
        assert_eq!(language_from_locale("fr-FR"), "en");
        assert_eq!(language_from_locale(""), "en");
    }

    #[test]
    fn serializes_to_camel_case() {
        let state = AppState::default();
        let value = serde_json::to_value(&state).unwrap();
        assert!(value.get("activeOverlayId").is_some());
        assert!(value.get("customTemplates").is_some());
        let overlay = &value["overlays"][0];
        assert!(overlay.get("clickThrough").is_some());
        assert!(overlay.get("mode").is_some());
        assert!(overlay.get("sizing").is_some());
        assert!(overlay.get("boundsFrameVisible").is_some());
        assert!(overlay.get("templateLayers").is_some());
        assert!(overlay.get("imageLayers").is_some());
        assert!(overlay.get("toolState").is_some());
    }

    #[test]
    fn deserializes_legacy_overlay_without_sizing() {
        let json = r##"
        {
          "version": "0.1.0",
          "activeOverlayId": "overlay-main",
          "settings": {
            "theme": "dark",
            "language": "ja-JP",
            "launchAtStartup": false,
            "hotkeys": {
              "enabled": true,
              "toggleOverlay": "",
              "toggleClickThrough": "",
              "showControlPanel": "",
              "temporaryOverlay": ""
            },
            "controlPanelCollapsed": false
          },
          "overlays": [
            {
              "id": "overlay-main",
              "name": "Main Overlay",
              "monitorId": null,
              "visible": true,
              "opacity": 0.75,
              "clickThrough": true,
              "alwaysOnTop": true,
              "bounds": { "x": 0, "y": 0, "width": 1920, "height": 1080 },
              "transform": { "scale": 1, "rotation": 0, "flipX": false, "flipY": false },
              "templateLayers": []
            }
          ]
        }
        "##;
        let state: AppState = serde_json::from_str(json).unwrap();
        let sizing = &state.overlays[0].sizing;
        assert_eq!(sizing.mode, "monitor");
        assert!(!sizing.lock_aspect_ratio);
        assert_eq!(sizing.aspect_width, 16.0);
        assert_eq!(sizing.aspect_height, 9.0);
        assert!(state.overlays[0].bounds_frame_visible);
        assert_eq!(state.overlays[0].mode, "view");
        assert!(state.overlays[0].image_layers.is_empty());
        assert!(state.overlays[0].tool_state.active_tool.is_none());
        assert!(!state.settings.control_panel_collapsed);
    }

    #[test]
    fn runtime_normalization_restores_missing_overlay_and_default_layer() {
        let mut state = AppState {
            overlays: Vec::new(),
            active_overlay_id: "missing".to_string(),
            ..AppState::default()
        };

        state.normalize_for_runtime();

        assert_eq!(state.overlays.len(), 1);
        assert_eq!(state.active_overlay_id, "overlay-main");
        assert_eq!(state.overlays[0].template_layers.len(), 1);
        assert_eq!(
            state.overlays[0].template_layers[0].template_id,
            "rule-of-thirds"
        );

        state.overlays[0].template_layers.clear();
        state.normalize_for_runtime();
        assert_eq!(state.overlays[0].template_layers.len(), 1);
        assert_eq!(state.overlays[0].template_layers[0].opacity, 0.3);
        assert_eq!(
            state.overlays[0].template_layers[0].style.line_color,
            "#3BA7FF"
        );
    }

    #[test]
    fn mode_transitions_control_click_through() {
        let mut overlay = OverlayState::default();
        overlay.set_interaction_mode("edit").unwrap();
        assert_eq!(overlay.mode, "edit");
        assert!(!overlay.click_through);

        overlay.set_interaction_mode("tool").unwrap();
        assert_eq!(overlay.mode, "tool");
        assert!(!overlay.click_through);
        assert_eq!(overlay.tool_state.previous_click_through, Some(false));

        overlay.set_interaction_mode("view").unwrap();
        assert_eq!(overlay.mode, "edit");
        assert!(!overlay.click_through);
        assert_eq!(overlay.tool_state.previous_click_through, None);
    }

    #[test]
    fn manual_click_through_updates_view_or_edit_mode() {
        let mut overlay = OverlayState::default();
        overlay.set_click_through_mode(false);
        assert_eq!(overlay.mode, "edit");
        assert!(!overlay.click_through);

        overlay.set_click_through_mode(true);
        assert_eq!(overlay.mode, "view");
        assert!(overlay.click_through);
    }
}
