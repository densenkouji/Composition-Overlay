//! `/templates`, `/templates/{id}` ルート。
//!
//! `/templates/{id}` はクエリ文字列をテンプレートパラメータとして受け取る
//! (例: `?direction=top-left`, `?divisions=12`, `?vw=1920&vh=1080`)。

use std::collections::HashMap;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::get,
};
use serde::Serialize;
use serde_json::Value;

use crate::app_state::SharedState;
use crate::templates::{self, TemplateInfo, TemplateParams, primitives::Primitive};

pub fn routes() -> Router<SharedState> {
    Router::new()
        .route("/templates", get(list))
        .route("/templates/{id}", get(get_one))
}

/// テンプレート一覧 (概要)。
async fn list(State(state): State<SharedState>) -> Json<Vec<TemplateInfo>> {
    let guard = state.read().expect("state lock poisoned");
    Json(templates::list_with_custom(&guard.custom_templates))
}

#[derive(Serialize)]
struct TemplateRender {
    id: String,
    primitives: Vec<Primitive>,
}

/// 指定 id のテンプレートをクエリパラメータ付きで描画して返す。
async fn get_one(
    State(state): State<SharedState>,
    Path(id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<TemplateRender>, StatusCode> {
    let params = to_params(query);
    let custom_templates = {
        let guard = state.read().expect("state lock poisoned");
        guard.custom_templates.clone()
    };
    match templates::render_with_custom(&id, &params, &custom_templates) {
        Some(primitives) => Ok(Json(TemplateRender { id, primitives })),
        None => Err(StatusCode::NOT_FOUND),
    }
}

/// クエリ文字列 (すべて文字列値) を型付き JSON の TemplateParams に変換する。
/// 数値・真偽値として解釈できるものは変換し、それ以外は文字列のまま保持する。
fn to_params(query: HashMap<String, String>) -> TemplateParams {
    let mut params = TemplateParams::new();
    for (key, value) in query {
        let parsed = if let Ok(i) = value.parse::<i64>() {
            Value::from(i)
        } else if let Ok(f) = value.parse::<f64>() {
            Value::from(f)
        } else if value == "true" {
            Value::Bool(true)
        } else if value == "false" {
            Value::Bool(false)
        } else {
            Value::String(value)
        };
        params.insert(key, parsed);
    }
    params
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_query_value_types() {
        let mut q = HashMap::new();
        q.insert("divisions".to_string(), "12".to_string());
        q.insert("vw".to_string(), "1920.5".to_string());
        q.insert("direction".to_string(), "top-left".to_string());
        let p = to_params(q);
        assert_eq!(p.get("divisions").and_then(|v| v.as_i64()), Some(12));
        assert_eq!(p.get("vw").and_then(|v| v.as_f64()), Some(1920.5));
        assert_eq!(
            p.get("direction").and_then(|v| v.as_str()),
            Some("top-left")
        );
    }
}
