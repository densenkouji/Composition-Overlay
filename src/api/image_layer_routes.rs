//! 画像オーバーレイ用の API。

use std::{fs, path::Path};

use axum::{
    Router,
    body::{Body, Bytes},
    extract::{Path as AxumPath, State},
    http::{HeaderMap, StatusCode, header},
    response::Response,
    routing::{get, post},
};
use uuid::Uuid;

use crate::{
    app_state::{AppState, Bounds, ImageLayer, ImageSource, ImageTransform, SharedState},
    storage,
};

const MAX_IMAGE_BYTES: usize = 100 * 1024 * 1024;

pub fn routes() -> Router<SharedState> {
    Router::new()
        .route(
            "/overlays/{overlay_id}/image-layers",
            get(list_image_layers),
        )
        .route(
            "/overlays/{overlay_id}/image-layers/upload",
            post(upload_image_layer),
        )
        .route(
            "/overlays/{overlay_id}/image-layers/{layer_id}/content",
            get(image_layer_content),
        )
}

async fn list_image_layers(
    State(state): State<SharedState>,
    AxumPath(overlay_id): AxumPath<String>,
) -> Result<axum::Json<Vec<ImageLayer>>, (StatusCode, String)> {
    let guard = state.read().expect("state lock poisoned");
    let overlay = guard
        .overlays
        .iter()
        .find(|overlay| overlay.id == overlay_id)
        .ok_or_else(|| (StatusCode::NOT_FOUND, "overlay not found".to_string()))?;
    Ok(axum::Json(overlay.image_layers.clone()))
}

async fn upload_image_layer(
    State(state): State<SharedState>,
    AxumPath(overlay_id): AxumPath<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<axum::Json<AppState>, (StatusCode, String)> {
    if body.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "empty image upload".to_string()));
    }
    if body.len() > MAX_IMAGE_BYTES {
        return Err((
            StatusCode::PAYLOAD_TOO_LARGE,
            "image upload is too large".to_string(),
        ));
    }

    let ext = image_extension(&headers, &body)?;
    let id = format!("image-layer-{}", Uuid::new_v4());
    let file_name = format!("{id}.{ext}");
    let path = storage::image_layers_dir().join(file_name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(internal_error)?;
    }
    fs::write(&path, &body).map_err(internal_error)?;

    let natural_width = header_f64(&headers, "x-image-width");
    let natural_height = header_f64(&headers, "x-image-height");
    let display_name = headers
        .get("x-file-name")
        .and_then(|value| value.to_str().ok())
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .unwrap_or("Image Overlay")
        .to_string();

    let mut guard = state.write().expect("state lock poisoned");
    let overlay = guard
        .overlays
        .iter_mut()
        .find(|overlay| overlay.id == overlay_id)
        .ok_or_else(|| (StatusCode::NOT_FOUND, "overlay not found".to_string()))?;
    let bounds = initial_image_bounds(&overlay.bounds, natural_width, natural_height);
    overlay.image_layers.push(ImageLayer {
        id,
        name: display_name,
        source: ImageSource {
            source_type: "managed-copy".to_string(),
            path: Some(path.display().to_string()),
        },
        visible: true,
        locked: false,
        opacity: 0.5,
        bounds,
        transform: ImageTransform::default(),
        blend_mode: "normal".to_string(),
        natural_width,
        natural_height,
    });
    storage::save_app_state(&guard).map_err(internal_error)?;
    Ok(axum::Json(guard.clone()))
}

async fn image_layer_content(
    State(state): State<SharedState>,
    AxumPath((overlay_id, layer_id)): AxumPath<(String, String)>,
) -> Result<Response<Body>, (StatusCode, String)> {
    let path = {
        let guard = state.read().expect("state lock poisoned");
        let overlay = guard
            .overlays
            .iter()
            .find(|overlay| overlay.id == overlay_id)
            .ok_or_else(|| (StatusCode::NOT_FOUND, "overlay not found".to_string()))?;
        let layer = overlay
            .image_layers
            .iter()
            .find(|layer| layer.id == layer_id)
            .ok_or_else(|| (StatusCode::NOT_FOUND, "image layer not found".to_string()))?;
        layer
            .source
            .path
            .clone()
            .ok_or_else(|| (StatusCode::NOT_FOUND, "image path missing".to_string()))?
    };
    let path = std::path::PathBuf::from(path);
    if !path.exists() {
        return Err((StatusCode::NOT_FOUND, "image file not found".to_string()));
    }
    let content_type = content_type_for_path(&path).ok_or_else(|| {
        (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported image type".to_string(),
        )
    })?;
    let bytes = fs::read(path).map_err(internal_error)?;
    Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(bytes))
        .map_err(internal_error)
}

fn image_extension(headers: &HeaderMap, bytes: &[u8]) -> Result<String, (StatusCode, String)> {
    if let Some(ext) = headers
        .get("x-file-extension")
        .and_then(|value| value.to_str().ok())
        .map(|value| value.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|value| !value.is_empty())
    {
        if let Some(normalized) = normalize_image_extension(&ext) {
            return Ok(normalized.to_string());
        }
    }
    if let Some(ext) = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(content_type_extension)
    {
        return Ok(ext.to_string());
    }
    if let Some(ext) = sniff_image_extension(bytes) {
        return Ok(ext.to_string());
    }
    Err((
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        "unsupported image type".to_string(),
    ))
}

fn normalize_image_extension(ext: &str) -> Option<&'static str> {
    match ext
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" => Some("jpg"),
        "png" | "apng" => Some("png"),
        "webp" => Some("webp"),
        _ => None,
    }
}

fn content_type_extension(content_type: &str) -> Option<&'static str> {
    match content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "image/png" | "image/x-png" | "image/apng" => Some("png"),
        "image/jpeg" | "image/jpg" | "image/pjpeg" => Some("jpg"),
        "image/webp" => Some("webp"),
        _ => None,
    }
}

fn sniff_image_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        return Some("png");
    }
    if bytes.len() >= 3 && bytes[0] == 0xff && bytes[1] == 0xd8 && bytes[2] == 0xff {
        return Some("jpg");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("webp");
    }
    None
}

fn header_f64(headers: &HeaderMap, name: &str) -> Option<f64> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value > 0.0)
}

fn initial_image_bounds(
    overlay_bounds: &Bounds,
    width: Option<f64>,
    height: Option<f64>,
) -> Bounds {
    let overlay_width = overlay_bounds.width.max(64.0);
    let overlay_height = overlay_bounds.height.max(64.0);
    let (width, height) = match (width, height) {
        (Some(w), Some(h)) => {
            let scale = (overlay_width / w).min(overlay_height / h).min(1.0);
            ((w * scale).max(1.0), (h * scale).max(1.0))
        }
        _ => (overlay_width, overlay_height),
    };
    Bounds {
        x: ((overlay_width - width) / 2.0).max(0.0),
        y: ((overlay_height - height) / 2.0).max(0.0),
        width,
        height,
    }
}

fn content_type_for_path(path: &Path) -> Option<&'static str> {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => Some("image/png"),
        Some("jpg") | Some("jpeg") => Some("image/jpeg"),
        Some("webp") => Some("image/webp"),
        _ => None,
    }
}

fn internal_error(error: impl std::fmt::Display) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn initial_bounds_preserve_original_size_when_it_fits() {
        let overlay = Bounds {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        };
        let bounds = initial_image_bounds(&overlay, Some(640.0), Some(480.0));
        assert_eq!(bounds.width, 640.0);
        assert_eq!(bounds.height, 480.0);
        assert_eq!(bounds.x, 640.0);
        assert_eq!(bounds.y, 300.0);
    }

    #[test]
    fn initial_bounds_fit_large_images_to_overlay() {
        let overlay = Bounds {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 500.0,
        };
        let bounds = initial_image_bounds(&overlay, Some(2000.0), Some(2000.0));
        assert_eq!(bounds.width, 500.0);
        assert_eq!(bounds.height, 500.0);
        assert_eq!(bounds.x, 250.0);
        assert_eq!(bounds.y, 0.0);
    }

    #[test]
    fn image_extension_accepts_png_from_header_mime_and_signature() {
        let mut headers = HeaderMap::new();
        headers.insert("x-file-extension", HeaderValue::from_static("PNG"));
        assert_eq!(image_extension(&headers, b"").unwrap(), "png");

        headers.clear();
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("image/x-png"),
        );
        assert_eq!(image_extension(&headers, b"").unwrap(), "png");

        headers.clear();
        let bytes = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0x00];
        assert_eq!(image_extension(&headers, &bytes).unwrap(), "png");
    }
}
