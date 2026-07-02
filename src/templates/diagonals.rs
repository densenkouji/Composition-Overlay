//! 対角線。四隅を結ぶ 2 本の対角線。

use super::primitives::{Primitive, Style};
use super::{Category, Template, TemplateParams};

pub struct Diagonals;

impl Template for Diagonals {
    fn id(&self) -> &'static str {
        "diagonals"
    }

    fn name(&self) -> &'static str {
        "対角線"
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
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn produces_two_diagonals() {
        assert_eq!(Diagonals.render(&TemplateParams::new()).len(), 2);
    }
}
