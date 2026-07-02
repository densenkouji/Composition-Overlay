//! Designer-* phases: UI / web / social design oriented guide templates.

use super::primitives::{Primitive, Style};
use super::{Category, Template, TemplateParams, param_bool, param_f64, param_str, param_usize};

fn line(from: [f64; 2], to: [f64; 2], style: Style) -> Primitive {
    Primitive::Line { from, to, style }
}

fn rect(x: f64, y: f64, width: f64, height: f64, style: Style) -> Primitive {
    Primitive::Rect {
        x,
        y,
        width,
        height,
        style,
    }
}

fn viewport(params: &TemplateParams) -> (f64, f64) {
    let vw = param_f64(params, "vw", 1920.0).max(1.0);
    let vh = param_f64(params, "vh", 1080.0).max(1.0);
    (vw, vh)
}

fn positive_px(params: &TemplateParams, key: &str, default: f64, min: f64, max: f64) -> f64 {
    param_f64(params, key, default).clamp(min, max)
}

fn normalized_rect_from_px(x: f64, y: f64, width: f64, height: f64, vw: f64, vh: f64) -> Primitive {
    rect(x / vw, y / vh, width / vw, height / vh, Style::Accent)
}

pub struct DesignerGrid;

impl Template for DesignerGrid {
    fn id(&self) -> &'static str {
        "designer-grid"
    }

    fn name(&self) -> &'static str {
        "Designer Grid"
    }

    fn category(&self) -> Category {
        Category::Grid
    }

    fn render(&self, params: &TemplateParams) -> Vec<Primitive> {
        let (vw, vh) = viewport(params);
        let unit = positive_px(params, "unit", 8.0, 1.0, 512.0);
        let subdivision = positive_px(params, "subdivision", 1.0, 1.0, 16.0).round();
        let step = (unit / subdivision).max(1.0);
        let major_every = param_usize(params, "majorEvery", 5, 1, 100);
        let origin_x = param_f64(params, "originX", 0.0);
        let origin_y = param_f64(params, "originY", 0.0);

        let mut out = Vec::new();
        append_axis_grid(&mut out, vw, vh, step, origin_x, major_every, true);
        append_axis_grid(&mut out, vw, vh, step, origin_y, major_every, false);
        out
    }
}

fn append_axis_grid(
    out: &mut Vec<Primitive>,
    vw: f64,
    vh: f64,
    step: f64,
    origin: f64,
    major_every: usize,
    vertical: bool,
) {
    let span = if vertical { vw } else { vh };
    let mut pos = origin.rem_euclid(step);
    let mut guard = 0usize;
    while pos <= span + 0.5 && guard < 10_000 {
        let index = ((pos - origin) / step).round() as i64;
        let style = if index.rem_euclid(major_every as i64) == 0 {
            Style::Primary
        } else {
            Style::Secondary
        };
        if vertical {
            let x = (pos / vw).clamp(0.0, 1.0);
            out.push(line([x, 0.0], [x, 1.0], style));
        } else {
            let y = (pos / vh).clamp(0.0, 1.0);
            out.push(line([0.0, y], [1.0, y], style));
        }
        pos += step;
        guard += 1;
    }
}

pub struct ColumnGrid;

impl Template for ColumnGrid {
    fn id(&self) -> &'static str {
        "column-grid"
    }

    fn name(&self) -> &'static str {
        "Column Grid"
    }

    fn category(&self) -> Category {
        Category::Ui
    }

    fn render(&self, params: &TemplateParams) -> Vec<Primitive> {
        let (vw, vh) = viewport(params);
        let columns = param_usize(params, "columns", 12, 1, 48);
        let gutter = positive_px(params, "gutter", 24.0, 0.0, vw);
        let margin_left = positive_px(params, "marginLeft", 0.0, 0.0, vw);
        let margin_right = positive_px(params, "marginRight", 0.0, 0.0, vw);
        let max_content_width = positive_px(params, "maxContentWidth", 1200.0, 1.0, vw * 4.0);
        let show_fill = param_bool(params, "showColumnFill", true);
        let show_lines = param_bool(params, "showColumnLines", true);
        let show_gutters = param_bool(params, "showGutters", false);

        let available = (vw - margin_left - margin_right).max(0.0);
        let content_width = available.min(max_content_width);
        let column_width =
            (content_width - gutter * (columns.saturating_sub(1)) as f64) / columns as f64;
        if column_width <= 0.0 || content_width <= 0.0 {
            return Vec::new();
        }

        let content_left = match param_str(params, "alignment").unwrap_or("center") {
            "left" => margin_left,
            "right" => vw - margin_right - content_width,
            _ => margin_left + (available - content_width) / 2.0,
        }
        .clamp(0.0, vw);

        let mut out = Vec::new();
        out.push(rect(
            content_left / vw,
            0.0,
            content_width / vw,
            1.0,
            Style::Primary,
        ));
        for i in 0..columns {
            let x = content_left + i as f64 * (column_width + gutter);
            if show_fill {
                out.push(normalized_rect_from_px(x, 0.0, column_width, vh, vw, vh));
            }
            if show_lines {
                let left = x / vw;
                let right = (x + column_width) / vw;
                out.push(line([left, 0.0], [left, 1.0], Style::Primary));
                out.push(line([right, 0.0], [right, 1.0], Style::Primary));
            }
            if show_gutters && i + 1 < columns {
                out.push(rect(
                    (x + column_width) / vw,
                    0.0,
                    gutter / vw,
                    1.0,
                    Style::Secondary,
                ));
            }
        }
        out
    }
}

pub struct SafeArea;

impl Template for SafeArea {
    fn id(&self) -> &'static str {
        "safe-area"
    }

    fn name(&self) -> &'static str {
        "Safe Area"
    }

    fn category(&self) -> Category {
        Category::Social
    }

    fn render(&self, params: &TemplateParams) -> Vec<Primitive> {
        let (vw, vh) = viewport(params);
        let preset = param_str(params, "preset").unwrap_or("youtube-thumbnail");
        let (aspect_w, aspect_h) = preset_aspect(preset, params);
        let frame = frame_rect(vw, vh, aspect_w, aspect_h, params);
        let mut out = Vec::new();

        if param_bool(params, "dimOutside", true) {
            append_outside_dim(&mut out, frame);
        }

        out.push(rect(frame.x, frame.y, frame.w, frame.h, Style::Primary));

        let safe = safe_rect(frame, params, vw, vh);
        out.push(rect(safe.x, safe.y, safe.w, safe.h, Style::Secondary));

        for percent in [
            param_f64(params, "titleSafe", 90.0),
            param_f64(params, "actionSafe", 95.0),
        ] {
            if (1.0..100.0).contains(&percent) {
                let r = centered_percent_rect(frame, percent);
                out.push(rect(r.x, r.y, r.w, r.h, Style::Secondary));
            }
        }

        if param_bool(params, "showCenter", true) {
            let cx = frame.x + frame.w / 2.0;
            let cy = frame.y + frame.h / 2.0;
            out.push(line(
                [cx, frame.y],
                [cx, frame.y + frame.h],
                Style::Secondary,
            ));
            out.push(line(
                [frame.x, cy],
                [frame.x + frame.w, cy],
                Style::Secondary,
            ));
            out.push(Primitive::PointMarker {
                at: [cx, cy],
                style: Style::Accent,
            });
        }

        append_preset_obstructions(&mut out, preset, frame);
        out
    }
}

#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

fn preset_aspect(preset: &str, params: &TemplateParams) -> (f64, f64) {
    if let Some(value) = param_str(params, "aspectRatio") {
        if let Some((w, h)) = value.split_once(':') {
            let w = w.parse::<f64>().unwrap_or(16.0).max(1.0);
            let h = h.parse::<f64>().unwrap_or(9.0).max(1.0);
            return (w, h);
        }
    }
    match preset {
        "youtube-shorts" | "instagram-stories" | "tiktok" => (9.0, 16.0),
        "instagram-square" | "facebook-ad-square" | "line-rich-menu" => (1.0, 1.0),
        "instagram-portrait" => (4.0, 5.0),
        "x-header" => (3.0, 1.0),
        "google-display-300x250" => (300.0, 250.0),
        "google-display-728x90" => (728.0, 90.0),
        "a4-print" => (210.0, 297.0),
        "b5-manga-cover" => (176.0, 250.0),
        _ => (16.0, 9.0),
    }
}

fn frame_rect(vw: f64, vh: f64, aspect_w: f64, aspect_h: f64, params: &TemplateParams) -> Rect {
    if param_str(params, "fitMode") == Some("stretch") {
        return Rect {
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
        };
    }
    let target = aspect_w / aspect_h;
    let viewport_aspect = vw / vh;
    let fit_mode = param_str(params, "fitMode").unwrap_or("contain");
    let (w, h) = if fit_mode == "cover" && viewport_aspect >= target {
        (1.0, viewport_aspect / target)
    } else if fit_mode == "cover" {
        (target / viewport_aspect, 1.0)
    } else if viewport_aspect >= target {
        (target / viewport_aspect, 1.0)
    } else {
        (1.0, viewport_aspect / target)
    };
    anchored_rect(w, h, param_str(params, "anchor").unwrap_or("center"))
}

fn anchored_rect(w: f64, h: f64, anchor: &str) -> Rect {
    let (x, y) = match anchor {
        "top" => ((1.0 - w) / 2.0, 0.0),
        "bottom" => ((1.0 - w) / 2.0, 1.0 - h),
        "left" => (0.0, (1.0 - h) / 2.0),
        "right" => (1.0 - w, (1.0 - h) / 2.0),
        _ => ((1.0 - w) / 2.0, (1.0 - h) / 2.0),
    };
    Rect { x, y, w, h }
}

fn append_outside_dim(out: &mut Vec<Primitive>, frame: Rect) {
    if frame.y > 0.0 {
        out.push(rect(0.0, 0.0, 1.0, frame.y, Style::Accent));
    }
    if frame.y + frame.h < 1.0 {
        out.push(rect(
            0.0,
            frame.y + frame.h,
            1.0,
            1.0 - frame.y - frame.h,
            Style::Accent,
        ));
    }
    if frame.x > 0.0 {
        out.push(rect(0.0, frame.y, frame.x, frame.h, Style::Accent));
    }
    if frame.x + frame.w < 1.0 {
        out.push(rect(
            frame.x + frame.w,
            frame.y,
            1.0 - frame.x - frame.w,
            frame.h,
            Style::Accent,
        ));
    }
}

fn safe_rect(frame: Rect, params: &TemplateParams, vw: f64, vh: f64) -> Rect {
    let margin_type = param_str(params, "safeMarginType").unwrap_or("percent");
    let fallback = param_f64(params, "safeMargin", 5.0);
    let top = margin_value(params, "safeMarginTop", fallback, margin_type, frame.h, vh);
    let right = margin_value(
        params,
        "safeMarginRight",
        fallback,
        margin_type,
        frame.w,
        vw,
    );
    let bottom = margin_value(
        params,
        "safeMarginBottom",
        fallback,
        margin_type,
        frame.h,
        vh,
    );
    let left = margin_value(params, "safeMarginLeft", fallback, margin_type, frame.w, vw);
    Rect {
        x: frame.x + left,
        y: frame.y + top,
        w: (frame.w - left - right).max(0.01),
        h: (frame.h - top - bottom).max(0.01),
    }
}

fn margin_value(
    params: &TemplateParams,
    key: &str,
    fallback: f64,
    margin_type: &str,
    frame_axis: f64,
    viewport_axis_px: f64,
) -> f64 {
    let raw = param_f64(params, key, fallback).max(0.0);
    if margin_type == "px" {
        (raw / viewport_axis_px).clamp(0.0, frame_axis * 0.45)
    } else {
        frame_axis * (raw / 100.0).clamp(0.0, 0.45)
    }
}

fn centered_percent_rect(frame: Rect, percent: f64) -> Rect {
    let ratio = (percent / 100.0).clamp(0.01, 1.0);
    let w = frame.w * ratio;
    let h = frame.h * ratio;
    Rect {
        x: frame.x + (frame.w - w) / 2.0,
        y: frame.y + (frame.h - h) / 2.0,
        w,
        h,
    }
}

fn append_preset_obstructions(out: &mut Vec<Primitive>, preset: &str, frame: Rect) {
    match preset {
        "tiktok" | "youtube-shorts" | "instagram-stories" => {
            out.push(scale_rect(frame, 0.82, 0.35, 0.16, 0.45));
            out.push(scale_rect(frame, 0.0, 0.78, 1.0, 0.22));
        }
        "youtube-end-screen" => {
            out.push(scale_rect(frame, 0.05, 0.08, 0.90, 0.18));
            out.push(scale_rect(frame, 0.05, 0.72, 0.90, 0.20));
        }
        _ => {}
    }
}

fn scale_rect(frame: Rect, x: f64, y: f64, w: f64, h: f64) -> Primitive {
    rect(
        frame.x + frame.w * x,
        frame.y + frame.h * y,
        frame.w * w,
        frame.h * h,
        Style::Accent,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count_lines(primitives: &[Primitive]) -> usize {
        primitives
            .iter()
            .filter(|p| matches!(p, Primitive::Line { .. }))
            .count()
    }

    #[test]
    fn designer_grid_uses_pixel_unit() {
        let mut params = TemplateParams::new();
        params.insert("vw".into(), serde_json::json!(80));
        params.insert("vh".into(), serde_json::json!(40));
        params.insert("unit".into(), serde_json::json!(8));
        params.insert("majorEvery".into(), serde_json::json!(5));
        let primitives = DesignerGrid.render(&params);
        assert_eq!(count_lines(&primitives), 17);
        assert!(matches!(
            primitives[0],
            Primitive::Line {
                style: Style::Primary,
                ..
            }
        ));
    }

    #[test]
    fn column_grid_centers_max_width() {
        let mut params = TemplateParams::new();
        params.insert("vw".into(), serde_json::json!(3440));
        params.insert("vh".into(), serde_json::json!(1440));
        params.insert("columns".into(), serde_json::json!(12));
        params.insert("gutter".into(), serde_json::json!(24));
        params.insert("maxContentWidth".into(), serde_json::json!(1200));
        let primitives = ColumnGrid.render(&params);
        assert!(!primitives.is_empty());
        assert!(matches!(
            primitives[0],
            Primitive::Rect {
                x,
                width,
                ..
            } if (x - (1120.0 / 3440.0)).abs() < 1e-9 && (width - (1200.0 / 3440.0)).abs() < 1e-9
        ));
    }

    #[test]
    fn column_grid_returns_empty_when_columns_do_not_fit() {
        let mut params = TemplateParams::new();
        params.insert("vw".into(), serde_json::json!(320));
        params.insert("columns".into(), serde_json::json!(12));
        params.insert("gutter".into(), serde_json::json!(40));
        assert!(ColumnGrid.render(&params).is_empty());
    }

    #[test]
    fn safe_area_tiktok_adds_obstructions() {
        let mut params = TemplateParams::new();
        params.insert("preset".into(), serde_json::json!("tiktok"));
        let primitives = SafeArea.render(&params);
        let accent_rects = primitives
            .iter()
            .filter(|p| {
                matches!(
                    p,
                    Primitive::Rect {
                        style: Style::Accent,
                        ..
                    }
                )
            })
            .count();
        assert!(accent_rects >= 2);
    }
}
