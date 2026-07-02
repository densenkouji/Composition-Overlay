//! 四分割。各軸を 1/4・2/4・3/4 で分割する (4 分割グリッド)。
//! 中央十字 (0.5 のみ) より細かく、構図の四分割を意識するためのガイド。

use super::primitives::{Primitive, Style};
use super::{Category, Template, TemplateParams};

pub struct Quarters;

impl Template for Quarters {
    fn id(&self) -> &'static str {
        "quarters"
    }

    fn name(&self) -> &'static str {
        "四分割"
    }

    fn category(&self) -> Category {
        Category::Basic
    }

    fn render(&self, _params: &TemplateParams) -> Vec<Primitive> {
        let mut out = Vec::with_capacity(6);
        for t in [0.25, 0.5, 0.75] {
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
    fn produces_six_lines() {
        assert_eq!(Quarters.render(&TemplateParams::new()).len(), 6);
    }
}
