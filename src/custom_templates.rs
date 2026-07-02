//! ユーザー定義テンプレートの保存・検証。
//!
//! Phase 7 では JSON で定義された固定プリミティブ列を扱う。式評価や外部 SVG の
//! 自動変換は行わず、安全に検証できる最小形式に寄せる。

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::{
    app_state::CustomTemplate,
    storage,
    templates::primitives::{Point, Primitive},
};

const MAX_NAME_LEN: usize = 80;
const MAX_PRIMITIVES: usize = 512;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTemplateInput {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    pub primitives: Vec<Primitive>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTemplatePackage {
    #[serde(default)]
    pub schema_version: Option<u32>,
    pub templates: Vec<CustomTemplateInput>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationReport {
    pub valid: bool,
    pub template_count: usize,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum ImportPayload {
    One(CustomTemplateInput),
    Many(Vec<CustomTemplateInput>),
}

pub fn list() -> io::Result<Vec<CustomTemplate>> {
    list_from(&storage::app_data_dir())
}

pub fn list_from(base: &Path) -> io::Result<Vec<CustomTemplate>> {
    let dir = storage::custom_templates_dir_from(base);
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let mut templates = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        match storage::read_json::<CustomTemplate>(&path) {
            Ok(template) => templates.push(template),
            Err(error) => eprintln!("failed to load custom template {:?}: {error}", path),
        }
    }
    templates.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    Ok(templates)
}

pub fn read_from(base: &Path, id: &str) -> io::Result<Option<CustomTemplate>> {
    let path = template_path(base, id)?;
    if !path.exists() {
        return Ok(None);
    }
    storage::read_json(&path).map(Some)
}

pub fn save(input: CustomTemplateInput) -> io::Result<CustomTemplate> {
    save_to(&storage::app_data_dir(), input)
}

pub fn save_to(base: &Path, input: CustomTemplateInput) -> io::Result<CustomTemplate> {
    validate_input(&input).map_err(validation_error)?;
    let id = normalize_id(input.id.as_deref());
    let existing = read_from(base, &id)?;
    let now = unix_now();
    let template = CustomTemplate {
        id,
        name: input.name.trim().to_string(),
        created_at: existing.as_ref().map(|t| t.created_at).unwrap_or(now),
        updated_at: now,
        primitives: input.primitives,
    };
    let path = template_path(base, &template.id)?;
    storage::write_json(&path, &template)?;
    Ok(template)
}

pub fn save_many(payload: ImportPayload) -> io::Result<Vec<CustomTemplate>> {
    save_many_to(&storage::app_data_dir(), payload)
}

pub fn save_many_to(base: &Path, payload: ImportPayload) -> io::Result<Vec<CustomTemplate>> {
    let inputs = match payload {
        ImportPayload::One(input) => vec![input],
        ImportPayload::Many(inputs) => inputs,
    };
    validate_inputs(&inputs).map_err(validation_error)?;
    let mut saved = Vec::with_capacity(inputs.len());
    for input in inputs {
        saved.push(save_to(base, input)?);
    }
    Ok(saved)
}

pub fn delete(id: &str) -> io::Result<bool> {
    delete_from(&storage::app_data_dir(), id)
}

pub fn delete_from(base: &Path, id: &str) -> io::Result<bool> {
    let path = template_path(base, id)?;
    if path.exists() {
        fs::remove_file(path)?;
        Ok(true)
    } else {
        Ok(false)
    }
}

pub fn parse_payload(value: Value) -> Result<ImportPayload, Vec<String>> {
    if value.get("templates").is_some() {
        let package: CustomTemplatePackage =
            serde_json::from_value(value).map_err(|error| vec![error.to_string()])?;
        if let Some(version) = package.schema_version {
            if version != 1 {
                return Err(vec![format!("unsupported schemaVersion: {version}")]);
            }
        }
        return Ok(ImportPayload::Many(package.templates));
    }
    if value.is_array() {
        let inputs: Vec<CustomTemplateInput> =
            serde_json::from_value(value).map_err(|error| vec![error.to_string()])?;
        return Ok(ImportPayload::Many(inputs));
    }
    let input: CustomTemplateInput =
        serde_json::from_value(value).map_err(|error| vec![error.to_string()])?;
    Ok(ImportPayload::One(input))
}

pub fn validate_payload(value: Value) -> ValidationReport {
    match parse_payload(value) {
        Ok(ImportPayload::One(input)) => report_for_inputs(&[input]),
        Ok(ImportPayload::Many(inputs)) => report_for_inputs(&inputs),
        Err(errors) => ValidationReport {
            valid: false,
            template_count: 0,
            errors,
        },
    }
}

fn report_for_inputs(inputs: &[CustomTemplateInput]) -> ValidationReport {
    let errors = match validate_inputs(inputs) {
        Ok(()) => Vec::new(),
        Err(errors) => errors,
    };
    ValidationReport {
        valid: errors.is_empty(),
        template_count: inputs.len(),
        errors,
    }
}

fn validate_inputs(inputs: &[CustomTemplateInput]) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    if inputs.is_empty() {
        errors.push("templates must contain at least one template".to_string());
    }
    for (index, input) in inputs.iter().enumerate() {
        for error in validate_input(input).err().unwrap_or_default() {
            errors.push(format!("template {}: {}", index + 1, error));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn validate_input(input: &CustomTemplateInput) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    let name = input.name.trim();
    if name.is_empty() {
        errors.push("name is required".to_string());
    }
    if name.chars().count() > MAX_NAME_LEN {
        errors.push(format!("name must be {MAX_NAME_LEN} characters or fewer"));
    }
    if input.primitives.is_empty() {
        errors.push("primitives must contain at least one item".to_string());
    }
    if input.primitives.len() > MAX_PRIMITIVES {
        errors.push(format!(
            "primitives must be {MAX_PRIMITIVES} items or fewer"
        ));
    }
    for (index, primitive) in input.primitives.iter().enumerate() {
        for error in validate_primitive(primitive) {
            errors.push(format!("primitive {}: {}", index + 1, error));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn validate_primitive(primitive: &Primitive) -> Vec<String> {
    match primitive {
        Primitive::Line { from, to, .. } => validate_points(&[*from, *to]),
        Primitive::Rect {
            x,
            y,
            width,
            height,
            ..
        } => validate_rect(*x, *y, *width, *height),
        Primitive::Circle { center, radius, .. } => {
            let mut errors = validate_points(&[*center]);
            if *radius <= 0.0 {
                errors.push("radius must be positive".to_string());
            }
            if center[0] - radius < 0.0
                || center[0] + radius > 1.0
                || center[1] - radius < 0.0
                || center[1] + radius > 1.0
            {
                errors.push("circle must fit inside the unit box".to_string());
            }
            errors
        }
        Primitive::Ellipse { center, rx, ry, .. } => {
            let mut errors = validate_points(&[*center]);
            if *rx <= 0.0 || *ry <= 0.0 {
                errors.push("rx and ry must be positive".to_string());
            }
            if center[0] - rx < 0.0
                || center[0] + rx > 1.0
                || center[1] - ry < 0.0
                || center[1] + ry > 1.0
            {
                errors.push("ellipse must fit inside the unit box".to_string());
            }
            errors
        }
        Primitive::Polyline { points, .. } => {
            let mut errors = Vec::new();
            if points.len() < 2 {
                errors.push("polyline needs at least two points".to_string());
            }
            errors.extend(validate_points(points));
            errors
        }
        Primitive::PointMarker { at, .. } => validate_points(&[*at]),
    }
}

fn validate_rect(x: f64, y: f64, width: f64, height: f64) -> Vec<String> {
    let mut errors = Vec::new();
    if width <= 0.0 || height <= 0.0 {
        errors.push("width and height must be positive".to_string());
    }
    if x < 0.0 || y < 0.0 || x + width > 1.0 || y + height > 1.0 {
        errors.push("rect must fit inside the unit box".to_string());
    }
    errors
}

fn validate_points(points: &[Point]) -> Vec<String> {
    let mut errors = Vec::new();
    for point in points {
        if !(0.0..=1.0).contains(&point[0]) || !(0.0..=1.0).contains(&point[1]) {
            errors.push(format!(
                "point [{:.3}, {:.3}] is outside the unit box",
                point[0], point[1]
            ));
        }
    }
    errors
}

fn validation_error(errors: Vec<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, errors.join("; "))
}

fn template_path(base: &Path, id: &str) -> io::Result<PathBuf> {
    let id = normalize_id(Some(id));
    Ok(storage::custom_templates_dir_from(base).join(format!("{id}.json")))
}

fn normalize_id(id: Option<&str>) -> String {
    let raw = id.unwrap_or("").trim().to_ascii_lowercase();
    let mut sanitized = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            sanitized.push(ch);
        } else if ch.is_whitespace() {
            sanitized.push('-');
        }
    }
    let trimmed = sanitized.trim_matches('-').to_string();
    if trimmed.is_empty() {
        return format!("custom-{}", Uuid::new_v4());
    }
    if trimmed.starts_with("custom-") {
        trimmed
    } else {
        format!("custom-{trimmed}")
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_base() -> PathBuf {
        std::env::temp_dir().join(format!("composition-overlay-custom-{}", Uuid::new_v4()))
    }

    fn sample_input() -> CustomTemplateInput {
        CustomTemplateInput {
            id: Some("safe-box".to_string()),
            name: "Safe Box".to_string(),
            primitives: vec![Primitive::Rect {
                x: 0.1,
                y: 0.1,
                width: 0.8,
                height: 0.8,
                style: crate::templates::primitives::Style::Primary,
            }],
        }
    }

    #[test]
    fn saves_lists_reads_and_deletes_template() {
        let base = temp_base();
        let saved = save_to(&base, sample_input()).unwrap();
        assert_eq!(saved.id, "custom-safe-box");
        assert_eq!(list_from(&base).unwrap().len(), 1);
        assert!(read_from(&base, &saved.id).unwrap().is_some());
        assert!(delete_from(&base, &saved.id).unwrap());
        assert!(list_from(&base).unwrap().is_empty());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn rejects_out_of_range_primitives() {
        let mut input = sample_input();
        input.primitives = vec![Primitive::Line {
            from: [0.0, 0.0],
            to: [1.2, 1.0],
            style: crate::templates::primitives::Style::Primary,
        }];
        let errors = validate_input(&input).unwrap_err();
        assert!(errors.iter().any(|e| e.contains("outside the unit box")));
    }

    #[test]
    fn parses_package_payload() {
        let value = serde_json::json!({
            "schemaVersion": 1,
            "templates": [{
                "name": "Center Line",
                "primitives": [{
                    "type": "line",
                    "from": [0.5, 0.0],
                    "to": [0.5, 1.0],
                    "style": "primary"
                }]
            }]
        });
        let report = validate_payload(value);
        assert!(report.valid, "{:?}", report.errors);
        assert_eq!(report.template_count, 1);
    }
}
