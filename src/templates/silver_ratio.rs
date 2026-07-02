//! 白銀比分割。1:√2 (大和比) に基づき各軸を 0.414 / 0.586 で分割する。

use std::f64::consts::SQRT_2;

use super::primitives::{Primitive, Style};
use super::{Category, Template, TemplateParams};

pub struct SilverRatio;

impl Template for SilverRatio {
    fn id(&self) -> &'static str {
        "silver-ratio"
    }

    fn name(&self) -> &'static str {
        "白銀比分割"
    }

    fn category(&self) -> Category {
        Category::Ratio
    }

    fn render(&self, _params: &TemplateParams) -> Vec<Primitive> {
        let s = 1.0 / (1.0 + SQRT_2); // ≈ 0.414
        let c = 1.0 - s; // ≈ 0.586
        let mut out = Vec::with_capacity(4);
        for t in [s, c] {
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
    fn divides_at_silver_points() {
        let lines = SilverRatio.render(&TemplateParams::new());
        assert_eq!(lines.len(), 4);
        let mut xs: Vec<f64> = lines
            .iter()
            .filter_map(|p| match p {
                Primitive::Line { from, to, .. } if (from[0] - to[0]).abs() < 1e-9 => Some(from[0]),
                _ => None,
            })
            .collect();
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert!((xs[0] - 0.414_214).abs() < 1e-5, "got {}", xs[0]);
        assert!((xs[1] - 0.585_786).abs() < 1e-5, "got {}", xs[1]);
    }
}
