//! Phase 6 の高度なテンプレート群。
//!
//! ここでは構図補助としてよく使う幾何ガイドを、既存テンプレートと同じく
//! 0〜1 の正規化座標だけで返す。消失点も画面内座標として扱い、OS や実ピクセル
//! には依存しない。

use std::f64::consts::PI;

use super::primitives::{Point, Primitive, Style};
use super::{Category, Template, TemplateParams, param_f64, param_str, param_unit, param_usize};

fn line(from: Point, to: Point, style: Style) -> Primitive {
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

fn marker(at: Point) -> Primitive {
    Primitive::PointMarker {
        at,
        style: Style::Accent,
    }
}

fn fit_radius(cx: f64, cy: f64, radius: f64) -> f64 {
    radius.min(cx).min(1.0 - cx).min(cy).min(1.0 - cy).max(0.01)
}

fn fit_axis_radius(center: f64, radius: f64) -> f64 {
    radius.min(center).min(1.0 - center).max(0.01)
}

fn ray_to_edge(center: Point, angle: f64) -> Point {
    let dx = angle.cos();
    let dy = angle.sin();
    let tx = if dx > 0.0 {
        (1.0 - center[0]) / dx
    } else if dx < 0.0 {
        (0.0 - center[0]) / dx
    } else {
        f64::INFINITY
    };
    let ty = if dy > 0.0 {
        (1.0 - center[1]) / dy
    } else if dy < 0.0 {
        (0.0 - center[1]) / dy
    } else {
        f64::INFINITY
    };
    let t = tx.min(ty).max(0.0);
    [
        (center[0] + dx * t).clamp(0.0, 1.0),
        (center[1] + dy * t).clamp(0.0, 1.0),
    ]
}

fn clipped_slope_line(slope: f64, intercept: f64) -> Option<(Point, Point)> {
    let mut pts: Vec<Point> = Vec::with_capacity(4);
    for x in [0.0, 1.0] {
        let y = slope * x + intercept;
        if (0.0..=1.0).contains(&y) {
            pts.push([x, y]);
        }
    }
    if slope.abs() > f64::EPSILON {
        for y in [0.0, 1.0] {
            let x = (y - intercept) / slope;
            if (0.0..=1.0).contains(&x) {
                pts.push([x, y]);
            }
        }
    }
    pts.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9);
    (pts.len() >= 2).then(|| (pts[0], pts[1]))
}

pub struct TriangleComposition;

impl Template for TriangleComposition {
    fn id(&self) -> &'static str {
        "triangle-composition"
    }

    fn name(&self) -> &'static str {
        "三角構図"
    }

    fn category(&self) -> Category {
        Category::Basic
    }

    fn render(&self, params: &TemplateParams) -> Vec<Primitive> {
        let apex_x = param_unit(params, "apexX", 0.5);
        let apex_y = param_unit(params, "apexY", 0.14);
        let base_y = param_unit(params, "baseY", 0.86).max(apex_y + 0.05);
        let left = [0.16, base_y];
        let right = [0.84, base_y];
        let apex = [apex_x, apex_y];
        vec![
            Primitive::Polyline {
                points: vec![apex, right, left, apex],
                style: Style::Primary,
            },
            line([apex_x, apex_y], [apex_x, base_y], Style::Secondary),
            line([0.0, base_y], [1.0, base_y], Style::Secondary),
            marker(apex),
        ]
    }
}

pub struct CircleComposition;

impl Template for CircleComposition {
    fn id(&self) -> &'static str {
        "circle-composition"
    }

    fn name(&self) -> &'static str {
        "円構図"
    }

    fn category(&self) -> Category {
        Category::Basic
    }

    fn render(&self, params: &TemplateParams) -> Vec<Primitive> {
        let cx = param_unit(params, "centerX", 0.5);
        let cy = param_unit(params, "centerY", 0.5);
        let radius = fit_radius(cx, cy, param_f64(params, "radius", 0.34));
        vec![
            Primitive::Circle {
                center: [cx, cy],
                radius,
                style: Style::Primary,
            },
            line([cx - radius, cy], [cx + radius, cy], Style::Secondary),
            line([cx, cy - radius], [cx, cy + radius], Style::Secondary),
            marker([cx, cy]),
        ]
    }
}

pub struct EllipseComposition;

impl Template for EllipseComposition {
    fn id(&self) -> &'static str {
        "ellipse-composition"
    }

    fn name(&self) -> &'static str {
        "楕円構図"
    }

    fn category(&self) -> Category {
        Category::Basic
    }

    fn render(&self, params: &TemplateParams) -> Vec<Primitive> {
        let cx = param_unit(params, "centerX", 0.5);
        let cy = param_unit(params, "centerY", 0.5);
        let rx = fit_axis_radius(cx, param_f64(params, "rx", 0.38));
        let ry = fit_axis_radius(cy, param_f64(params, "ry", 0.24));
        vec![
            Primitive::Ellipse {
                center: [cx, cy],
                rx,
                ry,
                style: Style::Primary,
            },
            line([cx - rx, cy], [cx + rx, cy], Style::Secondary),
            line([cx, cy - ry], [cx, cy + ry], Style::Secondary),
            marker([cx, cy]),
        ]
    }
}

pub struct ConcentricCircles;

impl Template for ConcentricCircles {
    fn id(&self) -> &'static str {
        "concentric-circles"
    }

    fn name(&self) -> &'static str {
        "同心円"
    }

    fn category(&self) -> Category {
        Category::Basic
    }

    fn render(&self, params: &TemplateParams) -> Vec<Primitive> {
        let count = param_usize(params, "count", 4, 2, 12);
        let cx = param_unit(params, "centerX", 0.5);
        let cy = param_unit(params, "centerY", 0.5);
        let max_radius = fit_radius(cx, cy, param_f64(params, "radius", 0.45));
        let mut out = Vec::with_capacity(count + 1);
        for i in 1..=count {
            out.push(Primitive::Circle {
                center: [cx, cy],
                radius: max_radius * i as f64 / count as f64,
                style: if i == count {
                    Style::Primary
                } else {
                    Style::Secondary
                },
            });
        }
        out.push(marker([cx, cy]));
        out
    }
}

pub struct RadialRays;

impl Template for RadialRays {
    fn id(&self) -> &'static str {
        "radial-rays"
    }

    fn name(&self) -> &'static str {
        "放射状"
    }

    fn category(&self) -> Category {
        Category::Basic
    }

    fn render(&self, params: &TemplateParams) -> Vec<Primitive> {
        let rays = param_usize(params, "rays", 12, 4, 64);
        let center = [
            param_unit(params, "centerX", 0.5),
            param_unit(params, "centerY", 0.5),
        ];
        let mut out = Vec::with_capacity(rays + 2);
        for i in 0..rays {
            let angle = (i as f64 / rays as f64) * PI * 2.0;
            out.push(line(center, ray_to_edge(center, angle), Style::Secondary));
        }
        out.push(Primitive::Circle {
            center,
            radius: fit_radius(center[0], center[1], 0.25),
            style: Style::Primary,
        });
        out.push(marker(center));
        out
    }
}

pub struct OnePointPerspective;

impl Template for OnePointPerspective {
    fn id(&self) -> &'static str {
        "one-point-perspective"
    }

    fn name(&self) -> &'static str {
        "1点透視"
    }

    fn category(&self) -> Category {
        Category::Perspective
    }

    fn render(&self, params: &TemplateParams) -> Vec<Primitive> {
        let horizon_y = param_unit(params, "horizonY", 0.42);
        let vp = [param_unit(params, "vanishX", 0.5), horizon_y];
        let divisions = param_usize(params, "divisions", 8, 4, 24);
        let mut out = Vec::with_capacity(divisions * 2 + 4);
        out.push(Primitive::horizontal(horizon_y, Style::Primary));
        out.push(marker(vp));

        for i in 0..=divisions {
            let x = i as f64 / divisions as f64;
            out.push(line([x, 1.0], vp, Style::Secondary));
        }
        for i in 1..divisions {
            let t = i as f64 / divisions as f64;
            let y = horizon_y + (1.0 - horizon_y) * t.powf(1.55);
            out.push(line([0.0, y], [1.0, y], Style::Secondary));
        }
        out
    }
}

pub struct TwoPointPerspective;

impl Template for TwoPointPerspective {
    fn id(&self) -> &'static str {
        "two-point-perspective"
    }

    fn name(&self) -> &'static str {
        "2点透視"
    }

    fn category(&self) -> Category {
        Category::Perspective
    }

    fn render(&self, params: &TemplateParams) -> Vec<Primitive> {
        let horizon_y = param_unit(params, "horizonY", 0.42);
        let left_vp = [param_unit(params, "leftVanishX", 0.08), horizon_y];
        let right_vp = [param_unit(params, "rightVanishX", 0.92), horizon_y];
        let pivot_x = param_unit(params, "pivotX", 0.5);
        let top = (horizon_y - 0.24).clamp(0.02, 0.92);
        let bottom = (horizon_y + 0.34).clamp(top + 0.05, 0.98);
        let mut out = vec![
            Primitive::horizontal(horizon_y, Style::Primary),
            line([pivot_x, top], [pivot_x, bottom], Style::Primary),
            marker(left_vp),
            marker(right_vp),
        ];
        for y in [
            top,
            bottom,
            top + (bottom - top) * 0.32,
            top + (bottom - top) * 0.68,
        ] {
            out.push(line([pivot_x, y], left_vp, Style::Secondary));
            out.push(line([pivot_x, y], right_vp, Style::Secondary));
        }
        for t in [0.22, 0.38, 0.62, 0.78] {
            out.push(line([t, top], [t, bottom], Style::Secondary));
        }
        out
    }
}

pub struct IsometricGrid;

impl Template for IsometricGrid {
    fn id(&self) -> &'static str {
        "isometric-grid"
    }

    fn name(&self) -> &'static str {
        "アイソメグリッド"
    }

    fn category(&self) -> Category {
        Category::Perspective
    }

    fn render(&self, params: &TemplateParams) -> Vec<Primitive> {
        let divisions = param_usize(params, "divisions", 8, 4, 32);
        let mut out = Vec::new();
        for i in 1..divisions {
            let x = i as f64 / divisions as f64;
            out.push(Primitive::vertical(x, Style::Secondary));
        }
        let slope = 0.5;
        for i in -(divisions as isize)..=(divisions as isize * 2) {
            let b = i as f64 / divisions as f64;
            if let Some((from, to)) = clipped_slope_line(slope, b) {
                out.push(line(from, to, Style::Secondary));
            }
            if let Some((from, to)) = clipped_slope_line(-slope, b) {
                out.push(line(from, to, Style::Secondary));
            }
        }
        out.push(rect(0.0, 0.0, 1.0, 1.0, Style::Primary));
        out
    }
}

pub struct UiGrid;

impl Template for UiGrid {
    fn id(&self) -> &'static str {
        "ui-grid"
    }

    fn name(&self) -> &'static str {
        "UIグリッド"
    }

    fn category(&self) -> Category {
        Category::Ui
    }

    fn render(&self, params: &TemplateParams) -> Vec<Primitive> {
        let columns = param_usize(params, "columns", 8, 2, 16);
        let rows = param_usize(params, "rows", 6, 2, 16);
        layout_grid(columns, rows, 0.08, 0.07)
    }
}

pub struct TwelveColumns;

impl Template for TwelveColumns {
    fn id(&self) -> &'static str {
        "twelve-columns"
    }

    fn name(&self) -> &'static str {
        "12カラム"
    }

    fn category(&self) -> Category {
        Category::Ui
    }

    fn render(&self, _params: &TemplateParams) -> Vec<Primitive> {
        layout_grid(12, 4, 0.06, 0.08)
    }
}

fn layout_grid(columns: usize, rows: usize, margin_x: f64, margin_y: f64) -> Vec<Primitive> {
    let mut out = vec![rect(
        margin_x,
        margin_y,
        1.0 - margin_x * 2.0,
        1.0 - margin_y * 2.0,
        Style::Primary,
    )];
    let left = margin_x;
    let right = 1.0 - margin_x;
    let top = margin_y;
    let bottom = 1.0 - margin_y;
    for i in 1..columns {
        let x = left + (right - left) * i as f64 / columns as f64;
        out.push(line([x, top], [x, bottom], Style::Secondary));
    }
    for i in 1..rows {
        let y = top + (bottom - top) * i as f64 / rows as f64;
        out.push(line([left, y], [right, y], Style::Secondary));
    }
    out
}

pub struct MangaGuide;

impl Template for MangaGuide {
    fn id(&self) -> &'static str {
        "manga-guide"
    }

    fn name(&self) -> &'static str {
        "漫画ガイド"
    }

    fn category(&self) -> Category {
        Category::Manga
    }

    fn render(&self, _params: &TemplateParams) -> Vec<Primitive> {
        let page = (0.08, 0.04, 0.84, 0.92);
        let safe = (0.14, 0.10, 0.72, 0.80);
        vec![
            rect(page.0, page.1, page.2, page.3, Style::Primary),
            rect(safe.0, safe.1, safe.2, safe.3, Style::Secondary),
            line([0.5, page.1], [0.5, page.1 + page.3], Style::Secondary),
            line([safe.0, 0.5], [safe.0 + safe.2, 0.5], Style::Secondary),
            rect(0.14, 0.10, 0.34, 0.38, Style::Secondary),
            rect(0.52, 0.10, 0.34, 0.38, Style::Secondary),
            rect(0.14, 0.52, 0.72, 0.38, Style::Secondary),
            marker([0.5, 0.5]),
        ]
    }
}

pub struct SnsSafeArea;

impl Template for SnsSafeArea {
    fn id(&self) -> &'static str {
        "sns-safe-area"
    }

    fn name(&self) -> &'static str {
        "SNSセーフエリア"
    }

    fn category(&self) -> Category {
        Category::Social
    }

    fn render(&self, params: &TemplateParams) -> Vec<Primitive> {
        let profile = param_str(params, "profile").unwrap_or("instagram-square");
        let (x, y, w, h) = match profile {
            "reels" => (0.12, 0.10, 0.76, 0.74),
            "tiktok" => (0.13, 0.12, 0.74, 0.68),
            "youtube-thumbnail" => (0.08, 0.08, 0.84, 0.76),
            _ => (0.10, 0.10, 0.80, 0.80),
        };
        vec![
            rect(0.0, 0.0, 1.0, 1.0, Style::Secondary),
            rect(x, y, w, h, Style::Primary),
            line([x + w / 2.0, y], [x + w / 2.0, y + h], Style::Secondary),
            line([x, y + h / 2.0], [x + w, y + h / 2.0], Style::Secondary),
            marker([x + w / 2.0, y + h / 2.0]),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_point_vanishing_point_is_configurable() {
        let mut params = TemplateParams::new();
        params.insert("vanishX".into(), serde_json::json!(0.25));
        params.insert("horizonY".into(), serde_json::json!(0.35));
        let prims = OnePointPerspective.render(&params);
        assert!(matches!(
            prims[1],
            Primitive::PointMarker {
                at: [0.25, 0.35],
                ..
            }
        ));
    }

    #[test]
    fn radial_rays_use_requested_count() {
        let mut params = TemplateParams::new();
        params.insert("rays".into(), serde_json::json!(16));
        let lines = RadialRays
            .render(&params)
            .into_iter()
            .filter(|p| matches!(p, Primitive::Line { .. }))
            .count();
        assert_eq!(lines, 16);
    }

    #[test]
    fn sns_profiles_change_safe_rect() {
        let mut square = TemplateParams::new();
        square.insert("profile".into(), serde_json::json!("instagram-square"));
        let mut reels = TemplateParams::new();
        reels.insert("profile".into(), serde_json::json!("reels"));
        assert_ne!(SnsSafeArea.render(&square), SnsSafeArea.render(&reels));
    }
}
