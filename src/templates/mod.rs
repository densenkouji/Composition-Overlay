//! テンプレートエンジン。
//!
//! テンプレートは OS・描画方式に非依存の純粋ロジックとして実装し (FR-TE-01)、
//! 0〜1 の正規化座標で図形プリミティブを返す (FR-TE-02)。

pub mod primitives;

mod advanced;
mod center_cross;
mod designer;
mod diagonals;
mod frame;
mod golden_ratio;
mod golden_spiral;
mod grid;
mod quarters;
mod rule_of_thirds;
mod silver_ratio;
mod x_composition;

use serde::Serialize;
use serde_json::{Map, Value};

use primitives::Primitive;

use crate::app_state::CustomTemplate;

/// 黄金比 φ = (1 + √5) / 2。
pub(crate) const PHI: f64 = 1.618_033_988_749_895;

/// テンプレートのパラメータ (例: グリッドの分割数)。
pub type TemplateParams = Map<String, Value>;

/// テンプレートのカテゴリ。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    Basic,
    Ratio,
    Grid,
    Frame,
    Perspective,
    Ui,
    Manga,
    Social,
    Custom,
}

/// すべてのテンプレートが実装する共通インターフェース。
pub trait Template: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn category(&self) -> Category;
    fn render(&self, params: &TemplateParams) -> Vec<Primitive>;
}

/// API で一覧表示するためのテンプレート概要。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateInfo {
    pub id: String,
    pub name: String,
    pub category: Category,
}

/// 利用可能な全テンプレートのレジストリ。
pub fn registry() -> Vec<Box<dyn Template>> {
    vec![
        // 基本
        Box::new(rule_of_thirds::RuleOfThirds),
        Box::new(center_cross::CenterCross),
        Box::new(quarters::Quarters),
        Box::new(diagonals::Diagonals),
        Box::new(x_composition::XComposition),
        Box::new(grid::Grid),
        Box::new(advanced::TriangleComposition),
        Box::new(advanced::CircleComposition),
        Box::new(advanced::EllipseComposition),
        Box::new(advanced::ConcentricCircles),
        Box::new(advanced::RadialRays),
        // 比率
        Box::new(golden_ratio::GoldenRatio),
        Box::new(golden_spiral::GoldenSpiral),
        Box::new(silver_ratio::SilverRatio),
        // フレーム
        Box::new(frame::Frame {
            id: "frame-16-9",
            name: "16:9 フレーム",
            aspect_w: 16.0,
            aspect_h: 9.0,
        }),
        Box::new(frame::Frame {
            id: "frame-4-3",
            name: "4:3 フレーム",
            aspect_w: 4.0,
            aspect_h: 3.0,
        }),
        Box::new(frame::Frame {
            id: "frame-1-1",
            name: "1:1 フレーム",
            aspect_w: 1.0,
            aspect_h: 1.0,
        }),
        // パース / 制作用ガイド
        Box::new(advanced::OnePointPerspective),
        Box::new(advanced::TwoPointPerspective),
        Box::new(advanced::IsometricGrid),
        Box::new(advanced::UiGrid),
        Box::new(advanced::TwelveColumns),
        Box::new(designer::DesignerGrid),
        Box::new(designer::ColumnGrid),
        Box::new(advanced::MangaGuide),
        Box::new(advanced::SnsSafeArea),
        Box::new(designer::SafeArea),
    ]
}

/// テンプレート一覧 (概要) を返す。
pub fn list() -> Vec<TemplateInfo> {
    registry()
        .iter()
        .map(|t| TemplateInfo {
            id: t.id().to_string(),
            name: t.name().to_string(),
            category: t.category(),
        })
        .collect()
}

/// ビルトイン + ユーザー定義テンプレート一覧を返す。
pub fn list_with_custom(custom_templates: &[CustomTemplate]) -> Vec<TemplateInfo> {
    let mut out = list();
    out.extend(custom_templates.iter().map(|template| TemplateInfo {
        id: template.id.clone(),
        name: template.name.clone(),
        category: Category::Custom,
    }));
    out
}

/// 指定 id のテンプレートを描画する。存在しなければ `None`。
pub fn render(id: &str, params: &TemplateParams) -> Option<Vec<Primitive>> {
    registry()
        .into_iter()
        .find(|t| t.id() == id)
        .map(|t| t.render(params))
}

/// ビルトインに無ければユーザー定義テンプレートを描画する。
pub fn render_with_custom(
    id: &str,
    params: &TemplateParams,
    custom_templates: &[CustomTemplate],
) -> Option<Vec<Primitive>> {
    render(id, params).or_else(|| {
        custom_templates
            .iter()
            .find(|template| template.id == id)
            .map(|template| template.primitives.clone())
    })
}

/// params から正の整数を取り出すヘルパ (範囲外・欠落時は既定値)。
pub(crate) fn param_usize(
    params: &TemplateParams,
    key: &str,
    default: usize,
    min: usize,
    max: usize,
) -> usize {
    params
        .get(key)
        .and_then(|v| v.as_u64())
        .map(|n| n as usize)
        .filter(|n| *n >= min && *n <= max)
        .unwrap_or(default)
}

/// params から f64 を取り出すヘルパ (欠落時は既定値)。
pub(crate) fn param_f64(params: &TemplateParams, key: &str, default: f64) -> f64 {
    params.get(key).and_then(|v| v.as_f64()).unwrap_or(default)
}

/// params から 0.0〜1.0 の f64 を取り出すヘルパ。
pub(crate) fn param_unit(params: &TemplateParams, key: &str, default: f64) -> f64 {
    param_f64(params, key, default).clamp(0.0, 1.0)
}

/// params から文字列を取り出すヘルパ。
pub(crate) fn param_str<'a>(params: &'a TemplateParams, key: &str) -> Option<&'a str> {
    params.get(key).and_then(|v| v.as_str())
}

/// params から bool を取り出すヘルパ。
pub(crate) fn param_bool(params: &TemplateParams, key: &str, default: bool) -> bool {
    params.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_exposes_templates() {
        let ids: Vec<String> = list().iter().map(|t| t.id.clone()).collect();
        for expected in [
            "rule-of-thirds",
            "center-cross",
            "quarters",
            "diagonals",
            "x-composition",
            "grid",
            "triangle-composition",
            "circle-composition",
            "ellipse-composition",
            "concentric-circles",
            "radial-rays",
            "golden-ratio",
            "golden-spiral",
            "silver-ratio",
            "frame-16-9",
            "frame-4-3",
            "frame-1-1",
            "one-point-perspective",
            "two-point-perspective",
            "isometric-grid",
            "ui-grid",
            "twelve-columns",
            "designer-grid",
            "column-grid",
            "manga-guide",
            "sns-safe-area",
            "safe-area",
        ] {
            assert!(
                ids.iter().any(|id| id == expected),
                "missing template {expected}"
            );
        }
        assert_eq!(ids.len(), 27);
    }

    #[test]
    fn render_unknown_id_is_none() {
        assert!(render("does-not-exist", &TemplateParams::new()).is_none());
    }

    #[test]
    fn render_known_id_is_some() {
        assert!(render("rule-of-thirds", &TemplateParams::new()).is_some());
    }

    #[test]
    fn param_usize_clamps_and_defaults() {
        let mut p = TemplateParams::new();
        assert_eq!(param_usize(&p, "divisions", 8, 2, 64), 8);
        p.insert("divisions".into(), serde_json::json!(1));
        assert_eq!(param_usize(&p, "divisions", 8, 2, 64), 8);
        p.insert("divisions".into(), serde_json::json!(12));
        assert_eq!(param_usize(&p, "divisions", 8, 2, 64), 12);
    }

    /// FR-TE-02: 全テンプレートの全プリミティブ座標が 0〜1 に収まること。
    #[test]
    fn all_primitive_coordinates_are_normalized() {
        use primitives::Primitive;

        fn coords(p: &Primitive) -> Vec<f64> {
            match p {
                Primitive::Line { from, to, .. } => vec![from[0], from[1], to[0], to[1]],
                Primitive::Rect {
                    x,
                    y,
                    width,
                    height,
                    ..
                } => vec![*x, *y, *x + *width, *y + *height],
                Primitive::Circle { center, radius, .. } => vec![
                    center[0] - *radius,
                    center[1] - *radius,
                    center[0] + *radius,
                    center[1] + *radius,
                ],
                Primitive::Ellipse { center, rx, ry, .. } => vec![
                    center[0] - *rx,
                    center[1] - *ry,
                    center[0] + *rx,
                    center[1] + *ry,
                ],
                Primitive::Polyline { points, .. } => {
                    points.iter().flat_map(|pt| [pt[0], pt[1]]).collect()
                }
                Primitive::PointMarker { at, .. } => vec![at[0], at[1]],
            }
        }

        for tpl in registry() {
            for primitive in tpl.render(&TemplateParams::new()) {
                for c in coords(&primitive) {
                    assert!(
                        (0.0..=1.0).contains(&c),
                        "template `{}` produced out-of-range coordinate {}",
                        tpl.id(),
                        c
                    );
                }
            }
        }
    }
}
