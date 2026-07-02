//! 方眼グリッド。`divisions` パラメータ (既定 8、範囲 2〜64) で等間隔に分割する。

use super::primitives::{Primitive, Style};
use super::{Category, Template, TemplateParams, param_usize};

pub struct Grid;

impl Template for Grid {
    fn id(&self) -> &'static str {
        "grid"
    }

    fn name(&self) -> &'static str {
        "方眼グリッド"
    }

    fn category(&self) -> Category {
        Category::Grid
    }

    fn render(&self, params: &TemplateParams) -> Vec<Primitive> {
        let divisions = param_usize(params, "divisions", 8, 2, 64);
        let mut out = Vec::with_capacity((divisions - 1) * 2);
        for i in 1..divisions {
            let t = i as f64 / divisions as f64;
            out.push(Primitive::vertical(t, Style::Secondary));
            out.push(Primitive::horizontal(t, Style::Secondary));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_divisions_produce_internal_lines() {
        // 8 分割 → 内部線は (8-1) 本ずつ、縦横で計 14 本。
        let lines = Grid.render(&TemplateParams::new());
        assert_eq!(lines.len(), 14);
    }

    #[test]
    fn divisions_param_changes_count() {
        let mut p = TemplateParams::new();
        p.insert("divisions".into(), serde_json::json!(4));
        let lines = Grid.render(&p);
        assert_eq!(lines.len(), (4 - 1) * 2);
    }

    #[test]
    fn lines_are_evenly_spaced() {
        let mut p = TemplateParams::new();
        p.insert("divisions".into(), serde_json::json!(4));
        let lines = Grid.render(&p);
        let xs: Vec<f64> = lines
            .iter()
            .filter_map(|p| match p {
                Primitive::Line { from, to, .. } if (from[0] - to[0]).abs() < 1e-9 => Some(from[0]),
                _ => None,
            })
            .collect();
        // 0.25, 0.5, 0.75 が含まれること。
        for expected in [0.25, 0.5, 0.75] {
            assert!(xs.iter().any(|x| (x - expected).abs() < 1e-9));
        }
    }
}
