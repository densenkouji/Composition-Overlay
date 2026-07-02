//! 黄金比分割。φ に基づき各軸を 0.382 / 0.618 で分割する。

use super::primitives::{Primitive, Style};
use super::{Category, PHI, Template, TemplateParams};

pub struct GoldenRatio;

impl Template for GoldenRatio {
    fn id(&self) -> &'static str {
        "golden-ratio"
    }

    fn name(&self) -> &'static str {
        "黄金比分割"
    }

    fn category(&self) -> Category {
        Category::Ratio
    }

    fn render(&self, _params: &TemplateParams) -> Vec<Primitive> {
        let a = 1.0 / PHI; // ≈ 0.618
        let b = 1.0 - a; // ≈ 0.382
        let mut out = Vec::with_capacity(4);
        for t in [b, a] {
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
    fn divides_at_golden_points() {
        let lines = GoldenRatio.render(&TemplateParams::new());
        assert_eq!(lines.len(), 4);
        let mut xs: Vec<f64> = lines
            .iter()
            .filter_map(|p| match p {
                Primitive::Line { from, to, .. } if (from[0] - to[0]).abs() < 1e-9 => Some(from[0]),
                _ => None,
            })
            .collect();
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert!((xs[0] - 0.381_966).abs() < 1e-5, "got {}", xs[0]);
        assert!((xs[1] - 0.618_034).abs() < 1e-5, "got {}", xs[1]);
    }
}
