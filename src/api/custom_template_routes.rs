//! `/custom-templates` ルート。
//!
//! ユーザー定義テンプレートは JSON の固定プリミティブ列として保存し、`/templates`
//! の一覧・描画にも合流させる。

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde_json::Value;

use crate::{
    app_state::{CustomTemplate, SharedState},
    custom_templates::{self, ValidationReport},
};

pub fn routes() -> Router<SharedState> {
    Router::new()
        .route("/custom-templates", get(list).post(create))
        .route("/custom-templates/import", post(import_many))
        .route("/custom-templates/validate", post(validate))
        .route("/custom-templates/{id}/export", get(export_one))
        .route(
            "/custom-templates/{id}",
            get(get_one).delete(delete_template),
        )
}

async fn list(State(state): State<SharedState>) -> Json<Vec<CustomTemplate>> {
    let guard = state.read().expect("state lock poisoned");
    Json(guard.custom_templates.clone())
}

async fn create(
    State(state): State<SharedState>,
    Json(value): Json<Value>,
) -> Result<Json<CustomTemplate>, (StatusCode, String)> {
    let payload = custom_templates::parse_payload(value).map_err(bad_request)?;
    let input = match payload {
        custom_templates::ImportPayload::One(input) => input,
        custom_templates::ImportPayload::Many(_) => {
            return Err((
                StatusCode::BAD_REQUEST,
                "POST /custom-templates accepts exactly one template".to_string(),
            ));
        }
    };
    let template = custom_templates::save(input).map_err(internal_error)?;
    refresh_state(&state).map_err(internal_error)?;
    log_event(format!("custom template saved {}", template.id));
    Ok(Json(template))
}

async fn import_many(
    State(state): State<SharedState>,
    Json(value): Json<Value>,
) -> Result<Json<Vec<CustomTemplate>>, (StatusCode, String)> {
    let payload = custom_templates::parse_payload(value).map_err(bad_request)?;
    let templates = custom_templates::save_many(payload).map_err(internal_error)?;
    refresh_state(&state).map_err(internal_error)?;
    log_event(format!("custom template import count={}", templates.len()));
    Ok(Json(templates))
}

async fn validate(Json(value): Json<Value>) -> Json<ValidationReport> {
    Json(custom_templates::validate_payload(value))
}

async fn get_one(
    State(state): State<SharedState>,
    Path(id): Path<String>,
) -> Result<Json<CustomTemplate>, StatusCode> {
    let guard = state.read().expect("state lock poisoned");
    guard
        .custom_templates
        .iter()
        .find(|template| template.id == id)
        .cloned()
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn export_one(
    State(state): State<SharedState>,
    Path(id): Path<String>,
) -> Result<Json<CustomTemplate>, StatusCode> {
    get_one(State(state), Path(id)).await
}

async fn delete_template(
    State(state): State<SharedState>,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    if !custom_templates::delete(&id).map_err(internal_error)? {
        return Err((StatusCode::NOT_FOUND, "template not found".to_string()));
    }
    refresh_state(&state).map_err(internal_error)?;
    log_event(format!("custom template deleted {id}"));
    Ok(StatusCode::NO_CONTENT)
}

fn refresh_state(state: &SharedState) -> std::io::Result<()> {
    let templates = custom_templates::list()?;
    let mut guard = state.write().expect("state lock poisoned");
    guard.custom_templates = templates;
    Ok(())
}

fn bad_request(errors: Vec<String>) -> (StatusCode, String) {
    (StatusCode::BAD_REQUEST, errors.join("; "))
}

fn internal_error(error: std::io::Error) -> (StatusCode, String) {
    let status = if error.kind() == std::io::ErrorKind::InvalidInput {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::INTERNAL_SERVER_ERROR
    };
    (status, error.to_string())
}

fn log_event(event: impl AsRef<str>) {
    if let Err(error) = crate::storage::append_log(event) {
        eprintln!("failed to append log: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_bad_payload_without_panicking() {
        let report = custom_templates::validate_payload(serde_json::json!({
            "name": "Broken",
            "primitives": [{
                "type": "line",
                "from": [0.0, 0.0],
                "to": [2.0, 1.0],
                "style": "primary"
            }]
        }));
        assert!(!report.valid);
        assert!(report.errors.iter().any(|e| e.contains("outside")));
    }
}
