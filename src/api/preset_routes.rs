//! `/presets` ルート。

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    app_state::{AppState, OverlayState, Preset, PresetSummary, SharedState},
    presets, storage,
};

pub fn routes() -> Router<SharedState> {
    Router::new()
        .route("/presets", get(list).post(create))
        .route("/presets/import", post(import_preset))
        .route("/presets/{id}", get(get_one).patch(rename).delete(delete))
        .route("/presets/{id}/apply", post(apply))
        .route("/presets/{id}/export", get(export))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreatePresetRequest {
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RenamePresetRequest {
    name: String,
}

async fn list() -> Result<Json<Vec<PresetSummary>>, (StatusCode, String)> {
    presets::list().map(Json).map_err(internal_error)
}

async fn create(
    State(state): State<SharedState>,
    Json(request): Json<CreatePresetRequest>,
) -> Result<Json<Preset>, (StatusCode, String)> {
    let overlay = {
        let guard = state.read().expect("state lock poisoned");
        active_overlay(&guard).cloned().ok_or_else(|| {
            (
                StatusCode::BAD_REQUEST,
                "active overlay is missing".to_string(),
            )
        })?
    };

    let preset = presets::create(request.name, overlay).map_err(internal_error)?;
    refresh_preset_summaries(&state)?;
    Ok(Json(preset))
}

async fn get_one(Path(id): Path<String>) -> Result<Json<Preset>, (StatusCode, String)> {
    presets::read(&id)
        .map_err(route_error)?
        .map(Json)
        .ok_or_else(not_found)
}

async fn export(Path(id): Path<String>) -> Result<Json<Preset>, (StatusCode, String)> {
    get_one(Path(id)).await
}

async fn rename(
    Path(id): Path<String>,
    State(state): State<SharedState>,
    Json(request): Json<RenamePresetRequest>,
) -> Result<Json<Preset>, (StatusCode, String)> {
    let preset = presets::rename(&id, request.name)
        .map_err(route_error)?
        .ok_or_else(not_found)?;
    refresh_preset_summaries(&state)?;
    Ok(Json(preset))
}

async fn delete(
    Path(id): Path<String>,
    State(state): State<SharedState>,
) -> Result<StatusCode, (StatusCode, String)> {
    if !presets::delete(&id).map_err(route_error)? {
        return Err(not_found());
    }
    refresh_preset_summaries(&state)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn apply(
    Path(id): Path<String>,
    State(state): State<SharedState>,
) -> Result<Json<AppState>, (StatusCode, String)> {
    let preset = presets::read(&id)
        .map_err(route_error)?
        .ok_or_else(not_found)?;
    let mut guard = state.write().expect("state lock poisoned");

    let active_id = guard.active_overlay_id.clone();
    let mut next_overlay = preset.overlay;
    if let Some(slot) = guard
        .overlays
        .iter_mut()
        .find(|overlay| overlay.id == active_id)
    {
        next_overlay.id = slot.id.clone();
        *slot = next_overlay;
    } else {
        guard.active_overlay_id = next_overlay.id.clone();
        guard.overlays.push(next_overlay);
    }
    guard.normalize_for_runtime();
    guard.presets = presets::list().map_err(internal_error)?;
    storage::save_app_state(&guard).map_err(internal_error)?;

    Ok(Json(guard.clone()))
}

async fn import_preset(
    State(state): State<SharedState>,
    Json(value): Json<Value>,
) -> Result<Json<Preset>, (StatusCode, String)> {
    let (preset, name_override) = parse_import(value)?;
    let imported = presets::import(preset, name_override).map_err(internal_error)?;
    refresh_preset_summaries(&state)?;
    Ok(Json(imported))
}

fn active_overlay(state: &AppState) -> Option<&OverlayState> {
    state
        .overlays
        .iter()
        .find(|overlay| overlay.id == state.active_overlay_id)
        .or_else(|| state.overlays.first())
}

fn refresh_preset_summaries(state: &SharedState) -> Result<(), (StatusCode, String)> {
    let mut guard = state.write().expect("state lock poisoned");
    guard.presets = presets::list().map_err(internal_error)?;
    storage::save_app_state(&guard).map_err(internal_error)
}

fn parse_import(value: Value) -> Result<(Preset, Option<String>), (StatusCode, String)> {
    let (source, name_override) = if let Some(preset) = value.get("preset") {
        (
            preset.clone(),
            value
                .get("name")
                .and_then(|name| name.as_str())
                .map(ToOwned::to_owned),
        )
    } else {
        (value, None)
    };
    serde_json::from_value(source)
        .map(|preset| (preset, name_override))
        .map_err(|error| {
            (
                StatusCode::BAD_REQUEST,
                format!("invalid preset JSON: {error}"),
            )
        })
}

fn route_error(error: impl std::fmt::Display) -> (StatusCode, String) {
    let message = error.to_string();
    if message.contains("invalid preset id") {
        (StatusCode::BAD_REQUEST, message)
    } else {
        internal_error(message)
    }
}

fn internal_error(error: impl std::fmt::Display) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}

fn not_found() -> (StatusCode, String) {
    (StatusCode::NOT_FOUND, "preset not found".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::OverlayState;

    #[test]
    fn parses_direct_preset_import() {
        let preset = Preset {
            id: uuid::Uuid::new_v4().to_string(),
            name: "Direct".to_string(),
            created_at: 1,
            updated_at: 1,
            overlay: OverlayState::default(),
        };
        let value = serde_json::to_value(&preset).unwrap();
        let (parsed, name) = parse_import(value).unwrap();

        assert_eq!(parsed.name, "Direct");
        assert!(name.is_none());
    }

    #[test]
    fn parses_wrapped_preset_import_with_name_override() {
        let preset = Preset {
            id: uuid::Uuid::new_v4().to_string(),
            name: "Exported".to_string(),
            created_at: 1,
            updated_at: 1,
            overlay: OverlayState::default(),
        };
        let value = serde_json::json!({ "name": "Imported", "preset": preset });
        let (parsed, name) = parse_import(value).unwrap();

        assert_eq!(parsed.name, "Exported");
        assert_eq!(name.as_deref(), Some("Imported"));
    }
}
