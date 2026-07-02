//! 三分割法。縦横を 1/3, 2/3 で分割する 4 本のラインを引く。

use super::primitives::{Primitive, Style};
use super::{Category, Template, TemplateParams};

pub struct RuleOfThirds;

impl Template for RuleOfThirds {
    fn id(&self) -> &'static str {
        "rule-of-thirds"
    }

    fn name(&self) -> &'static str {
        "三分割法"
    }

    fn category(&self) -> Category {
        Category::Basic
    }

    fn render(&self, _params: &TemplateParams) -> Vec<Primitive> {
        let mut out = Vec::with_capacity(4);
        for i in 1..=2 {
            let t = i as f64 / 3.0;
            out.push(Primitive::vertical(t, Style::Primary));
            out.push(Primitive::horizontal(t, Style::Primary));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn produces_four_lines_at_thirds() {
        let lines = RuleOfThirds.render(&TemplateParams::new());
        assert_eq!(lines.len(), 4);

        // 縦線の x 座標が 1/3, 2/3 であること。
        let mut xs: Vec<f64> = lines
            .iter()
            .filter_map(|p| match p {
                Primitive::Line { from, to, .. } if (from[0] - to[0]).abs() < 1e-9 => Some(from[0]),
                _ => None,
            })
            .collect();
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert!((xs[0] - 1.0 / 3.0).abs() < 1e-9);
        assert!((xs[1] - 2.0 / 3.0).abs() < 1e-9);
    }
}
