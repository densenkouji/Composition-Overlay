//! axum の HTML 配信ハンドラ。
//! フロントの HTML はハンドラ内で直接返す (テンプレートエンジン不使用、ADR-0002)。

use axum::response::Html;

/// Overlay ウィンドウ用ページ (SVG で構図ガイドを描画)。
pub(crate) async fn overlay_handler() -> Html<&'static str> {
    Html(include_str!("ui/overlay.html"))
}

/// Control Panel ウィンドウ用ページ (操作 UI)。
pub(crate) async fn control_handler() -> Html<&'static str> {
    Html(include_str!("ui/control.html"))
}

/// サーバーモード時にブラウザから動作確認するためのインデックス。
pub(crate) async fn root_handler() -> Html<&'static str> {
    Html(
        r#"<!doctype html><html lang="ja"><meta charset="utf-8">
<title>Composition Overlay</title>
<body style="font-family:'Segoe UI','Yu Gothic UI',sans-serif;background:#0f1419;color:#c9d1d9;display:grid;place-items:center;min-height:100vh;margin:0">
<main style="text-align:center">
<h1>Composition Overlay</h1>
<p><a style="color:#58a6ff" href="/overlay">/overlay</a> ・
<a style="color:#58a6ff" href="/control">/control</a></p>
<p><a style="color:#7d8590" href="/health">/health</a> ・
<a style="color:#7d8590" href="/state">/state</a> ・
<a style="color:#7d8590" href="/templates">/templates</a> ・
<a style="color:#7d8590" href="/diagnostics">/diagnostics</a></p>
</main></body></html>"#,
    )
}
