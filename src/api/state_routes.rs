//! `/health`, `/state` ルート。

use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use serde::Serialize;
use serde_json::Value;

use crate::{
    app_state::{AppState, SharedState},
    presets, storage, templates,
};

pub fn routes() -> Router<SharedState> {
    Router::new()
        .route("/health", get(health))
        .route("/diagnostics", get(diagnostics))
        .route("/state", get(get_state).patch(patch_state))
}

/// ヘルスチェック。
async fn health() -> &'static str {
    "ok"
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Diagnostics {
    status: &'static str,
    version: &'static str,
    target_os: &'static str,
    target_arch: &'static str,
    data_dir: String,
    log_file: String,
    overlay_count: usize,
    template_count: usize,
    custom_template_count: usize,
    preset_count: usize,
}

/// 配布前・E2E 用の自己診断情報。
async fn diagnostics(State(state): State<SharedState>) -> Json<Diagnostics> {
    let guard = state.read().expect("state lock poisoned");
    Json(Diagnostics {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        target_os: std::env::consts::OS,
        target_arch: std::env::consts::ARCH,
        data_dir: storage::app_data_dir().display().to_string(),
        log_file: storage::app_log_path().display().to_string(),
        overlay_count: guard.overlays.len(),
        template_count: templates::list_with_custom(&guard.custom_templates).len(),
        custom_template_count: guard.custom_templates.len(),
        preset_count: guard.presets.len(),
    })
}

/// 現在の AppState を返す。
async fn get_state(State(state): State<SharedState>) -> Json<AppState> {
    let guard = state.read().expect("state lock poisoned");
    Json(guard.clone())
}

/// AppState を部分更新する (JSON マージ)。更新後の状態を返す。
async fn patch_state(
    State(state): State<SharedState>,
    Json(patch): Json<Value>,
) -> Result<Json<AppState>, (StatusCode, String)> {
    let mut guard = state.write().expect("state lock poisoned");

    let mut current = serde_json::to_value(&*guard)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    merge(&mut current, &patch);

    let mut next: AppState =
        serde_json::from_value(current).map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    next.normalize_for_runtime();
    *guard = next;
    guard.presets = presets::list().map_err(internal_error)?;
    storage::save_app_state(&guard).map_err(internal_error)?;
    if let Err(error) = storage::append_log("state patched") {
        eprintln!("failed to append log: {error}");
    }
    Ok(Json(guard.clone()))
}

fn internal_error(error: impl std::fmt::Display) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}

/// JSON を再帰的にマージする。オブジェクト同士はキー単位で統合し、
/// 配列やスカラーは patch 側で置き換える。
fn merge(base: &mut Value, patch: &Value) {
    match (base, patch) {
        (Value::Object(base_map), Value::Object(patch_map)) => {
            for (key, value) in patch_map {
                merge(base_map.entry(key.clone()).or_insert(Value::Null), value);
            }
        }
        (base_slot, patch_value) => {
            *base_slot = patch_value.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_replaces_scalars_and_arrays_but_unions_objects() {
        let mut base = serde_json::json!({
            "settings": { "theme": "system", "language": "ja" },
            "overlays": [1, 2, 3]
        });
        let patch = serde_json::json!({
            "settings": { "theme": "dark" },
            "overlays": [9]
        });
        merge(&mut base, &patch);
        assert_eq!(base["settings"]["theme"], "dark");
        assert_eq!(base["settings"]["language"], "ja"); // オブジェクトは統合
        assert_eq!(base["overlays"], serde_json::json!([9])); // 配列は置換
    }
}
