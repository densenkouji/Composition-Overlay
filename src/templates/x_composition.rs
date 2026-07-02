//! X 字構図。2 本の対角線に加え、辺の中点を結ぶダイヤ (菱形) と中心マーカーを描く。
//! 対角線テンプレートとの違いは、交点 (焦点) を強調する点にある。

use super::primitives::{Primitive, Style};
use super::{Category, Template, TemplateParams};

pub struct XComposition;

impl Template for XComposition {
    fn id(&self) -> &'static str {
        "x-composition"
    }

    fn name(&self) -> &'static str {
        "X字構図"
    }

    fn category(&self) -> Category {
        Category::Basic
    }

    fn render(&self, _params: &TemplateParams) -> Vec<Primitive> {
        vec![
            Primitive::Line {
                from: [0.0, 0.0],
                to: [1.0, 1.0],
                style: Style::Primary,
            },
            Primitive::Line {
                from: [1.0, 0.0],
                to: [0.0, 1.0],
                style: Style::Primary,
            },
            Primitive::Polyline {
                points: vec![[0.5, 0.0], [1.0, 0.5], [0.5, 1.0], [0.0, 0.5], [0.5, 0.0]],
                style: Style::Secondary,
            },
            Primitive::PointMarker {
                at: [0.5, 0.5],
                style: Style::Accent,
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_diagonals_diamond_and_marker() {
        let prims = XComposition.render(&TemplateParams::new());
        assert_eq!(prims.len(), 4);
        assert!(matches!(prims[3], Primitive::PointMarker { .. }));
    }
}
