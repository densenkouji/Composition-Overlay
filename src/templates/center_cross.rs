//! 中央十字。中央 (x=0.5, y=0.5) に縦横の線を引く。

use super::primitives::{Primitive, Style};
use super::{Category, Template, TemplateParams};

pub struct CenterCross;

impl Template for CenterCross {
    fn id(&self) -> &'static str {
        "center-cross"
    }

    fn name(&self) -> &'static str {
        "中央十字"
    }

    fn category(&self) -> Category {
        Category::Basic
    }

    fn render(&self, _params: &TemplateParams) -> Vec<Primitive> {
        vec![
            Primitive::vertical(0.5, Style::Primary),
            Primitive::horizontal(0.5, Style::Primary),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn produces_two_centered_lines() {
        let lines = CenterCross.render(&TemplateParams::new());
        assert_eq!(lines.len(), 2);
        assert!(lines.contains(&Primitive::vertical(0.5, Style::Primary)));
        assert!(lines.contains(&Primitive::horizontal(0.5, Style::Primary)));
    }
}
