//! Color Tools の純粋ロジック。

use serde::{Deserialize, Serialize};

use crate::app_state::{HslColor, HsvColor, OklchColor, PickedColor, Point, RgbaColor};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContrastRequest {
    pub foreground: String,
    pub background: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContrastReport {
    pub foreground: String,
    pub background: String,
    pub contrast_ratio: f64,
    pub normal_text: WcagLevel,
    pub large_text: WcagLevel,
    pub ui_component: WcagLevel,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WcagLevel {
    pub aa: bool,
    pub aaa: Option<bool>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenSampleRegion {
    pub x: i32,
    pub y: i32,
    pub size: usize,
    pub center_color: PickedColor,
    pub pixels: Vec<RgbaColor>,
}

pub fn picked_color_at(position: Point, rgb: RgbaColor) -> PickedColor {
    PickedColor {
        position,
        hex: rgb_to_hex(&rgb),
        hsl: rgb_to_hsl(&rgb),
        hsv: rgb_to_hsv(&rgb),
        oklch: Some(rgb_to_oklch(&rgb)),
        rgb,
    }
}

pub fn check_contrast(foreground: &str, background: &str) -> Result<ContrastReport, String> {
    let fg = parse_hex_color(foreground)?;
    let bg = parse_hex_color(background)?;
    let ratio = contrast_ratio(&fg, &bg);
    Ok(ContrastReport {
        foreground: rgb_to_hex(&fg),
        background: rgb_to_hex(&bg),
        contrast_ratio: round2(ratio),
        normal_text: WcagLevel {
            aa: ratio >= 4.5,
            aaa: Some(ratio >= 7.0),
        },
        large_text: WcagLevel {
            aa: ratio >= 3.0,
            aaa: Some(ratio >= 4.5),
        },
        ui_component: WcagLevel {
            aa: ratio >= 3.0,
            aaa: None,
        },
    })
}

pub fn parse_hex_color(value: &str) -> Result<RgbaColor, String> {
    let raw = value.trim().trim_start_matches('#');
    let expanded = match raw.len() {
        3 => raw
            .chars()
            .flat_map(|c| [c, c])
            .collect::<String>()
            .to_ascii_lowercase(),
        6 => raw.to_ascii_lowercase(),
        _ => return Err("HEX color must be #RGB or #RRGGBB".to_string()),
    };
    if !expanded.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("HEX color contains invalid characters".to_string());
    }
    let r = u8::from_str_radix(&expanded[0..2], 16).map_err(|e| e.to_string())?;
    let g = u8::from_str_radix(&expanded[2..4], 16).map_err(|e| e.to_string())?;
    let b = u8::from_str_radix(&expanded[4..6], 16).map_err(|e| e.to_string())?;
    Ok(RgbaColor { r, g, b, a: 255 })
}

pub fn rgb_to_hex(rgb: &RgbaColor) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb.r, rgb.g, rgb.b)
}

pub fn rgb_to_hsl(rgb: &RgbaColor) -> HslColor {
    let (r, g, b) = normalized_rgb(rgb);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let lightness = (max + min) / 2.0;

    if delta == 0.0 {
        return HslColor {
            h: 0.0,
            s: 0.0,
            l: round1(lightness * 100.0),
        };
    }

    let saturation = delta / (1.0 - (2.0 * lightness - 1.0).abs());
    HslColor {
        h: round1(hue(r, g, b, max, delta)),
        s: round1(saturation * 100.0),
        l: round1(lightness * 100.0),
    }
}

pub fn rgb_to_hsv(rgb: &RgbaColor) -> HsvColor {
    let (r, g, b) = normalized_rgb(rgb);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let saturation = if max == 0.0 { 0.0 } else { delta / max };
    HsvColor {
        h: if delta == 0.0 {
            0.0
        } else {
            round1(hue(r, g, b, max, delta))
        },
        s: round1(saturation * 100.0),
        v: round1(max * 100.0),
    }
}

pub fn rgb_to_oklch(rgb: &RgbaColor) -> OklchColor {
    let (r, g, b) = normalized_rgb(rgb);
    let r = srgb_to_linear(r);
    let g = srgb_to_linear(g);
    let b = srgb_to_linear(b);

    let l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b;
    let m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b;
    let s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b;

    let l_ = l.cbrt();
    let m_ = m.cbrt();
    let s_ = s.cbrt();

    let ok_l = 0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_;
    let ok_a = 1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_;
    let ok_b = 0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_;

    let chroma = (ok_a * ok_a + ok_b * ok_b).sqrt();
    let hue = if chroma < 0.000_001 {
        0.0
    } else {
        let h = ok_b.atan2(ok_a).to_degrees();
        if h < 0.0 { h + 360.0 } else { h }
    };

    OklchColor {
        l: round1(ok_l * 100.0),
        c: round4(chroma),
        h: round1(hue),
    }
}

pub fn contrast_ratio(foreground: &RgbaColor, background: &RgbaColor) -> f64 {
    let fg = relative_luminance(foreground);
    let bg = relative_luminance(background);
    let lighter = fg.max(bg);
    let darker = fg.min(bg);
    (lighter + 0.05) / (darker + 0.05)
}

fn normalized_rgb(rgb: &RgbaColor) -> (f64, f64, f64) {
    (
        rgb.r as f64 / 255.0,
        rgb.g as f64 / 255.0,
        rgb.b as f64 / 255.0,
    )
}

fn hue(r: f64, g: f64, b: f64, max: f64, delta: f64) -> f64 {
    let h = if max == r {
        60.0 * (((g - b) / delta) % 6.0)
    } else if max == g {
        60.0 * (((b - r) / delta) + 2.0)
    } else {
        60.0 * (((r - g) / delta) + 4.0)
    };
    if h < 0.0 { h + 360.0 } else { h }
}

fn relative_luminance(rgb: &RgbaColor) -> f64 {
    fn channel(value: u8) -> f64 {
        srgb_to_linear(value as f64 / 255.0)
    }
    0.2126 * channel(rgb.r) + 0.7152 * channel(rgb.g) + 0.0722 * channel(rgb.b)
}

fn srgb_to_linear(value: f64) -> f64 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn round4(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_and_converts_color_spaces() {
        let red = parse_hex_color("#f00").unwrap();
        assert_eq!(rgb_to_hex(&red), "#FF0000");
        assert_eq!(rgb_to_hsl(&red).h, 0.0);
        assert_eq!(rgb_to_hsl(&red).s, 100.0);
        assert_eq!(rgb_to_hsl(&red).l, 50.0);
        assert_eq!(rgb_to_hsv(&red).h, 0.0);
        assert_eq!(rgb_to_hsv(&red).s, 100.0);
        assert_eq!(rgb_to_hsv(&red).v, 100.0);
        let oklch = rgb_to_oklch(&red);
        assert_eq!(oklch.l, 62.8);
        assert!(oklch.c > 0.25);
    }

    #[test]
    fn rejects_invalid_hex() {
        assert!(parse_hex_color("#12").is_err());
        assert!(parse_hex_color("#zzzzzz").is_err());
    }

    #[test]
    fn calculates_known_wcag_contrast_values() {
        let black = parse_hex_color("#000000").unwrap();
        let white = parse_hex_color("#ffffff").unwrap();
        assert_eq!(round2(contrast_ratio(&black, &white)), 21.0);

        let report = check_contrast("#777777", "#FFFFFF").unwrap();
        assert_eq!(report.contrast_ratio, 4.48);
        assert!(!report.normal_text.aa);
        assert!(report.large_text.aa);
    }

    #[test]
    fn converts_neutral_colors_to_oklch() {
        let black = rgb_to_oklch(&parse_hex_color("#000000").unwrap());
        let white = rgb_to_oklch(&parse_hex_color("#ffffff").unwrap());
        assert_eq!(black.l, 0.0);
        assert_eq!(black.c, 0.0);
        assert_eq!(white.l, 100.0);
        assert!(white.c < 0.0001);
    }
}
