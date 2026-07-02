//! 描画プリミティブ。すべて 0〜1 の正規化座標で表現する (FR-TE-02)。
//! フロントエンドがウィンドウの実ピクセルサイズへスケールして描画する。

use serde::{Deserialize, Serialize};

/// 正規化座標の点 `[x, y]` (各 0.0〜1.0)。
pub type Point = [f64; 2];

/// 線の論理スタイル。実際の色・線幅は Overlay レイヤー側で解決する。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    Primary,
    Secondary,
    Accent,
}

/// 構図ガイドを構成する図形プリミティブ。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Primitive {
    Line {
        from: Point,
        to: Point,
        style: Style,
    },
    Rect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        style: Style,
    },
    Circle {
        center: Point,
        radius: f64,
        style: Style,
    },
    Ellipse {
        center: Point,
        rx: f64,
        ry: f64,
        style: Style,
    },
    Polyline {
        points: Vec<Point>,
        style: Style,
    },
    PointMarker {
        at: Point,
        style: Style,
    },
}

impl Primitive {
    /// 縦線 (x 一定) を生成するヘルパ。
    pub fn vertical(x: f64, style: Style) -> Self {
        Primitive::Line {
            from: [x, 0.0],
            to: [x, 1.0],
            style,
        }
    }

    /// 横線 (y 一定) を生成するヘルパ。
    pub fn horizontal(y: f64, style: Style) -> Self {
        Primitive::Line {
            from: [0.0, y],
            to: [1.0, y],
            style,
        }
    }
}
