//! Color Tools API。

use axum::{Json, Router, http::StatusCode, routing::post};

use crate::{
    app_state::SharedState,
    color_tools::{ContrastReport, ContrastRequest, check_contrast},
};

pub fn routes() -> Router<SharedState> {
    Router::new().route("/tools/contrast/check", post(check_contrast_route))
}

async fn check_contrast_route(
    Json(request): Json<ContrastRequest>,
) -> Result<Json<ContrastReport>, (StatusCode, String)> {
    check_contrast(&request.foreground, &request.background)
        .map(Json)
        .map_err(|e| (StatusCode::BAD_REQUEST, e))
}
