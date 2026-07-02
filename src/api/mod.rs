//! axum ルーター組み立て。
//!
//! データ/状態の取得・更新は axum HTTP が正面を担う (ADR-0001)。
//! bind 先は `127.0.0.1` のみ (NFR-SE-01、bind は main.rs 側で実施)。

mod color_tool_routes;
mod custom_template_routes;
mod image_layer_routes;
mod preset_routes;
mod state_routes;
mod template_routes;

use axum::Router;

use crate::app_state::SharedState;

/// API 用のルーターを組み立てる。`with_state` 適用後の `Router<()>` を返す。
pub fn router(state: SharedState) -> Router {
    Router::new()
        .merge(state_routes::routes())
        .merge(preset_routes::routes())
        .merge(image_layer_routes::routes())
        .merge(color_tool_routes::routes())
        .merge(custom_template_routes::routes())
        .merge(template_routes::routes())
        .with_state(state)
}
