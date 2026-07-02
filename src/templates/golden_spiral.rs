//! 黄金螺旋。黄金長方形を再帰的に正方形へ分割し、その各正方形に
//! 四分円を描く近似で Polyline を生成する。
//!
//! `aspectMode=stretch` では Overlay 全体へ引き伸ばして配置する。
//! `aspectMode=preserve` ではビューポート `vw` / `vh` に対して黄金長方形の
//! 実表示アスペクト比を維持し、`placement` で配置を選べる。

use std::f64::consts::PI;

use super::primitives::{Primitive, Style};
use super::{Category, PHI, Template, TemplateParams, param_f64, param_str};

const TURNS: usize = 10;
const ARC_SAMPLES: usize = 24;

pub struct GoldenSpiral;

impl Template for GoldenSpiral {
    fn id(&self) -> &'static str {
        "golden-spiral"
    }

    fn name(&self) -> &'static str {
        "黄金螺旋"
    }

    fn category(&self) -> Category {
        Category::Ratio
    }

    fn render(&self, params: &TemplateParams) -> Vec<Primitive> {
        let direction = param_str(params, "direction").unwrap_or("top-left");
        let aspect_mode = param_str(params, "aspectMode").unwrap_or("stretch");
        let placement = param_str(params, "placement").unwrap_or("center");
        let orientation = param_str(params, "orientation").unwrap_or("landscape");
        let viewport = (
            param_f64(params, "vw", 16.0).max(1.0),
            param_f64(params, "vh", 9.0).max(1.0),
        );
        let rect = golden_rect(aspect_mode, placement, orientation, viewport);
        let points = spiral_points(direction, orientation)
            .into_iter()
            .map(|[x, y]| [rect.x + rect.width * x, rect.y + rect.height * y])
            .collect();

        vec![
            Primitive::Rect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
                style: Style::Secondary,
            },
            Primitive::Polyline {
                points,
                style: Style::Primary,
            },
        ]
    }
}

#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

fn golden_rect(
    aspect_mode: &str,
    placement: &str,
    orientation: &str,
    (vw, vh): (f64, f64),
) -> Rect {
    if aspect_mode != "preserve" {
        return Rect {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        };
    }

    let target = if orientation == "portrait" {
        1.0 / PHI
    } else {
        PHI
    };
    let viewport = vw / vh;
    let (width, height) = if viewport >= target {
        (target / viewport, 1.0)
    } else {
        (1.0, viewport / target)
    };
    let (x, y) = match placement {
        "top-left" => (0.0, 0.0),
        "top-right" => (1.0 - width, 0.0),
        "bottom-left" => (0.0, 1.0 - height),
        "bottom-right" => (1.0 - width, 1.0 - height),
        _ => ((1.0 - width) / 2.0, (1.0 - height) / 2.0),
    };
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn spiral_points(direction: &str, orientation: &str) -> Vec<[f64; 2]> {
    let mut points: Vec<[f64; 2]> = landscape_spiral_points()
        .into_iter()
        .map(|[x, y]| {
            let normalized = [x / PHI, y];
            if orientation == "portrait" {
                [normalized[1], normalized[0]]
            } else {
                normalized
            }
        })
        .collect();

    align_start_corner(&mut points, direction);
    points
}

fn landscape_spiral_points() -> Vec<[f64; 2]> {
    let mut rect = Rect {
        x: 0.0,
        y: 0.0,
        width: PHI,
        height: 1.0,
    };
    let mut points = Vec::with_capacity(TURNS * (ARC_SAMPLES + 1));

    for turn in 0..TURNS {
        let side = rect.width.min(rect.height);
        let square = match turn % 4 {
            // left
            0 => {
                let square = Rect {
                    x: rect.x,
                    y: rect.y,
                    width: side,
                    height: side,
                };
                rect.x += side;
                rect.width -= side;
                square
            }
            // top
            1 => {
                let square = Rect {
                    x: rect.x,
                    y: rect.y,
                    width: side,
                    height: side,
                };
                rect.y += side;
                rect.height -= side;
                square
            }
            // right
            2 => {
                let square = Rect {
                    x: rect.x + rect.width - side,
                    y: rect.y,
                    width: side,
                    height: side,
                };
                rect.width -= side;
                square
            }
            // bottom
            _ => {
                let square = Rect {
                    x: rect.x,
                    y: rect.y + rect.height - side,
                    width: side,
                    height: side,
                };
                rect.height -= side;
                square
            }
        };
        append_arc(&mut points, square, turn % 4);
    }

    points
}

fn append_arc(out: &mut Vec<[f64; 2]>, square: Rect, phase: usize) {
    let s = square.width;
    let (center, start, end) = match phase {
        0 => ([square.x + s, square.y + s], PI, PI * 1.5),
        1 => ([square.x, square.y + s], PI * 1.5, PI * 2.0),
        2 => ([square.x, square.y], 0.0, PI * 0.5),
        _ => ([square.x + s, square.y], PI * 0.5, PI),
    };

    for i in 0..=ARC_SAMPLES {
        if !out.is_empty() && i == 0 {
            continue;
        }
        let t = i as f64 / ARC_SAMPLES as f64;
        let theta = start + (end - start) * t;
        out.push([center[0] + s * theta.cos(), center[1] + s * theta.sin()]);
    }
}

fn align_start_corner(points: &mut [[f64; 2]], direction: &str) {
    let Some(first) = points.first().copied() else {
        return;
    };
    let want_right = direction.ends_with("right");
    let want_bottom = direction.starts_with("bottom");
    let flip_x = (want_right && first[0] < 0.5) || (!want_right && first[0] > 0.5);
    let flip_y = (want_bottom && first[1] < 0.5) || (!want_bottom && first[1] > 0.5);

    for point in points {
        if flip_x {
            point[0] = 1.0 - point[0];
        }
        if flip_y {
            point[1] = 1.0 - point[1];
        }
        point[0] = point[0].clamp(0.0, 1.0);
        point[1] = point[1].clamp(0.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn polyline(prims: &[Primitive]) -> Vec<[f64; 2]> {
        prims
            .iter()
            .find_map(|p| match p {
                Primitive::Polyline { points, .. } => Some(points.clone()),
                _ => None,
            })
            .unwrap()
    }

    #[test]
    fn points_stay_within_unit_box() {
        for dir in ["top-left", "top-right", "bottom-left", "bottom-right"] {
            let mut params = TemplateParams::new();
            params.insert("direction".into(), serde_json::json!(dir));
            for [x, y] in polyline(&GoldenSpiral.render(&params)) {
                assert!((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y));
            }
        }
    }

    #[test]
    fn direction_flips_mirror_each_other() {
        let mut tl = TemplateParams::new();
        tl.insert("direction".into(), serde_json::json!("top-left"));
        let mut br = TemplateParams::new();
        br.insert("direction".into(), serde_json::json!("bottom-right"));
        let a = polyline(&GoldenSpiral.render(&tl))[0];
        let c = polyline(&GoldenSpiral.render(&br))[0];
        assert!((a[0] - (1.0 - c[0])).abs() < 1e-9);
        assert!((a[1] - (1.0 - c[1])).abs() < 1e-9);
    }

    #[test]
    fn curve_is_continuous() {
        let mut p = TemplateParams::new();
        p.insert("direction".into(), serde_json::json!("top-left"));
        let pts = polyline(&GoldenSpiral.render(&p));
        let mut max_step = 0.0_f64;
        for w in pts.windows(2) {
            let d = ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt();
            max_step = max_step.max(d);
        }
        assert!(max_step < 0.15, "max step {max_step}");
    }

    #[test]
    fn stretch_mode_fills_unit_box() {
        let rect = GoldenSpiral
            .render(&TemplateParams::new())
            .into_iter()
            .find_map(|p| match p {
                Primitive::Rect {
                    x,
                    y,
                    width,
                    height,
                    ..
                } => Some((x, y, width, height)),
                _ => None,
            })
            .unwrap();
        assert_eq!(rect, (0.0, 0.0, 1.0, 1.0));
    }

    #[test]
    fn preserve_mode_keeps_golden_rectangle_in_viewport() {
        let mut p = TemplateParams::new();
        p.insert("aspectMode".into(), serde_json::json!("preserve"));
        p.insert("orientation".into(), serde_json::json!("landscape"));
        p.insert("placement".into(), serde_json::json!("top-right"));
        p.insert("vw".into(), serde_json::json!(1920.0));
        p.insert("vh".into(), serde_json::json!(1080.0));
        let rect = GoldenSpiral
            .render(&p)
            .into_iter()
            .find_map(|primitive| match primitive {
                Primitive::Rect {
                    x,
                    y,
                    width,
                    height,
                    ..
                } => Some((x, y, width, height)),
                _ => None,
            })
            .unwrap();
        let actual_aspect = (rect.2 * 1920.0) / (rect.3 * 1080.0);
        assert!((actual_aspect - PHI).abs() < 1e-9);
        assert!(rect.0 > 0.0 && rect.1.abs() < 1e-9);
    }

    #[test]
    fn preserve_portrait_keeps_inverse_golden_ratio() {
        let mut p = TemplateParams::new();
        p.insert("aspectMode".into(), serde_json::json!("preserve"));
        p.insert("orientation".into(), serde_json::json!("portrait"));
        p.insert("vw".into(), serde_json::json!(1920.0));
        p.insert("vh".into(), serde_json::json!(1080.0));
        let rect = GoldenSpiral
            .render(&p)
            .into_iter()
            .find_map(|primitive| match primitive {
                Primitive::Rect { width, height, .. } => Some((width, height)),
                _ => None,
            })
            .unwrap();
        let actual_aspect = (rect.0 * 1920.0) / (rect.1 * 1080.0);
        assert!((actual_aspect - (1.0 / PHI)).abs() < 1e-9);
    }
}
