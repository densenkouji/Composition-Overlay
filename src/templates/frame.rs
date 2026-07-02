//! アスペクト比フレーム (16:9 / 4:3 / 1:1 など)。
//!
//! 目標アスペクト比のフレームを、ビューポート (Overlay ウィンドウ) のアスペクト比に
//! 合わせてレターボックス配置する。ビューポートは `vw` / `vh` パラメータで受け取り、
//! 省略時は 16:9 を仮定する。フレーム内には三分割と中心マーカーを描く。

use super::primitives::{Primitive, Style};
use super::{Category, Template, TemplateParams, param_f64, param_str};

pub struct Frame {
    pub id: &'static str,
    pub name: &'static str,
    pub aspect_w: f64,
    pub aspect_h: f64,
}

impl Template for Frame {
    fn id(&self) -> &'static str {
        self.id
    }

    fn name(&self) -> &'static str {
        self.name
    }

    fn category(&self) -> Category {
        Category::Frame
    }

    fn render(&self, params: &TemplateParams) -> Vec<Primitive> {
        let vw = param_f64(params, "vw", 16.0);
        let vh = param_f64(params, "vh", 9.0);
        let aspect_mode = param_str(params, "aspectMode").unwrap_or("preserve");
        let placement = param_str(params, "placement").unwrap_or("center");
        let orientation = param_str(params, "orientation").unwrap_or("landscape");
        let (aspect_w, aspect_h) = if orientation == "portrait" {
            (self.aspect_h, self.aspect_w)
        } else {
            (self.aspect_w, self.aspect_h)
        };
        frame_primitives(aspect_w, aspect_h, vw, vh, aspect_mode, placement)
    }
}

fn frame_primitives(
    aspect_w: f64,
    aspect_h: f64,
    vw: f64,
    vh: f64,
    aspect_mode: &str,
    placement: &str,
) -> Vec<Primitive> {
    let target = aspect_w / aspect_h;
    let viewport = vw / vh;

    let (fw, fh) = if aspect_mode == "stretch" {
        (1.0, 1.0)
    } else if viewport >= target {
        // ビューポートが横長 → 高さいっぱい、左右にレターボックス
        let fw = target / viewport;
        (fw, 1.0)
    } else {
        // ビューポートが縦長 → 幅いっぱい、上下にレターボックス
        let fh = viewport / target;
        (1.0, fh)
    };
    let (x, y) = match placement {
        "top-left" => (0.0, 0.0),
        "top-right" => (1.0 - fw, 0.0),
        "bottom-left" => (0.0, 1.0 - fh),
        "bottom-right" => (1.0 - fw, 1.0 - fh),
        _ => ((1.0 - fw) / 2.0, (1.0 - fh) / 2.0),
    };

    let mut out = vec![Primitive::Rect {
        x,
        y,
        width: fw,
        height: fh,
        style: Style::Primary,
    }];

    for t in [1.0 / 3.0, 2.0 / 3.0] {
        out.push(Primitive::Line {
            from: [x + fw * t, y],
            to: [x + fw * t, y + fh],
            style: Style::Secondary,
        });
        out.push(Primitive::Line {
            from: [x, y + fh * t],
            to: [x + fw, y + fh * t],
            style: Style::Secondary,
        });
    }

    out.push(Primitive::PointMarker {
        at: [x + fw / 2.0, y + fh / 2.0],
        style: Style::Accent,
    });

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame_rect(prims: &[Primitive]) -> (f64, f64, f64, f64) {
        prims
            .iter()
            .find_map(|p| match p {
                Primitive::Rect {
                    x,
                    y,
                    width,
                    height,
                    ..
                } => Some((*x, *y, *width, *height)),
                _ => None,
            })
            .unwrap()
    }

    #[test]
    fn matching_aspect_fills_viewport() {
        let (x, y, w, h) = frame_rect(&frame_primitives(
            16.0, 9.0, 1920.0, 1080.0, "preserve", "center",
        ));
        assert!((w - 1.0).abs() < 1e-9 && (h - 1.0).abs() < 1e-9);
        assert!(x.abs() < 1e-9 && y.abs() < 1e-9);
    }

    #[test]
    fn square_in_landscape_is_letterboxed() {
        let (x, _y, w, _h) = frame_rect(&frame_primitives(
            1.0, 1.0, 1920.0, 1080.0, "preserve", "center",
        ));
        assert!((w - 0.5625).abs() < 1e-6, "w={w}");
        assert!((x - 0.21875).abs() < 1e-6, "x={x}");
    }

    #[test]
    fn placement_can_anchor_letterbox() {
        let (x, y, _w, _h) = frame_rect(&frame_primitives(
            1.0,
            1.0,
            1920.0,
            1080.0,
            "preserve",
            "top-right",
        ));
        assert!(x > 0.0);
        assert!(y.abs() < 1e-9);
    }

    #[test]
    fn stretch_mode_fills_viewport() {
        let (x, y, w, h) = frame_rect(&frame_primitives(
            1.0, 1.0, 1920.0, 1080.0, "stretch", "center",
        ));
        assert_eq!((x, y, w, h), (0.0, 0.0, 1.0, 1.0));
    }

    #[test]
    fn coords_within_unit_box() {
        for (aw, ah, vw, vh) in [
            (16.0, 9.0, 1080.0, 1920.0),
            (4.0, 3.0, 2560.0, 1080.0),
            (1.0, 1.0, 1920.0, 1200.0),
        ] {
            for p in frame_primitives(aw, ah, vw, vh, "preserve", "center") {
                let coords = match p {
                    Primitive::Rect {
                        x,
                        y,
                        width,
                        height,
                        ..
                    } => vec![x, y, x + width, y + height],
                    Primitive::Line { from, to, .. } => vec![from[0], from[1], to[0], to[1]],
                    Primitive::PointMarker { at, .. } => vec![at[0], at[1]],
                    _ => vec![],
                };
                for c in coords {
                    assert!((0.0..=1.0).contains(&c), "out of range {c}");
                }
            }
        }
    }
}
