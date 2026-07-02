# Composition Overlay

**Composition Overlay** は、普段使っている制作ツールの上に、構図・レイアウト・測定・色確認のガイドを重ねて表示するクロスプラットフォームのデスクトップアプリです。イラストソフト、デザインツール、ブラウザ、動画編集ソフト、スクリーンショットの上に透明な最前面レイヤーを浮かべ、必要なときはクリックを下のアプリへ透過できます。

**言語:** [English](README.md) | **日本語**

**Rust**、**Tauri 2**、**axum 0.8**、素の **SVG** で構築しています。対象プラットフォームは Windows です。

## なんのためのアプリケーションか？

制作ツールごとにガイド機能はありますが、ツールをまたいで同じ構図補助を使うのは意外と面倒です。
Composition Overlay は、イラスト、漫画、UI レビュー、サムネイル制作、実装画面との比較、余白確認、色確認を 1 つの透明オーバーレイで扱えるようにします。

- 作品ファイルやデザインファイルに触れず、任意のガイドを重ねる。
- 構図テンプレート、グリッド、フレーム、セーフエリアをすぐ切り替える。
- クリック透過で、ガイドを見ながら下のアプリをそのまま操作する。
- JSON プリセットやカスタムテンプレートで作業環境を再利用する。
- 距離測定、スポイト、コントラスト確認まで同じツールで行う。

## 主な機能

| 領域 | 内容 |
| --- | --- |
| Overlay | 透明・最前面ウィンドウ、クリック透過切替、表示切替、透明度、線色、線幅、破線スタイル。 |
| 構図ガイド | 三分割法、中央十字、四分割、対角線、X 字構図、黄金比、黄金螺旋、白銀比、フレーム、三角構図、円、楕円、同心円、放射状。 |
| レイアウトガイド | 方眼、Designer Grid、UI グリッド、12 カラム、カラムグリッド、アイソメグリッド、漫画ガイド、SNS / 動画セーフエリア。 |
| パース | 1 点透視 / 2 点透視。消失点や水平線を調整可能。 |
| レイヤー | 複数テンプレートレイヤー、レイヤーごとのスタイル・パラメータ、PNG / JPEG / WebP の画像オーバーレイ。 |
| ワークフロー | プリセット、カスタムテンプレート JSON の検証 / import / export、グローバルホットキー、一時表示、トレイ / メニューバー常駐、マルチモニター配置。 |
| ツール | 線 / 矩形の測定、画面スポイト、色履歴、HEX / RGB / HSL / HSV / OKLCH 表示、WCAG コントラスト判定、スポイトルーペ、自動コピー。 |

## クイックスタート

### 必要なもの

- Rust edition 2024 に対応した Rust toolchain。
- Tauri 2 のプラットフォーム要件:
  - Windows: WebView2 と MSVC Build Tools。
  - macOS: Xcode Command Line Tools。

### デスクトップアプリとして起動

```bash
cargo run
```

アプリは `127.0.0.1:38713` でローカル axum サーバを起動します。ポートが使用中の場合は loopback の一時ポートへフォールバックします。その後、Tauri が 2 つのウィンドウを開きます。

- **Overlay**: 透明・最前面・クリック透過可能なガイド表示面。
- **Control Panel**: ガイド、レイヤー、ツール、プリセット、ホットキー、設定を操作する画面。

### サーバーモードで起動

API や HTML をブラウザで確認したい場合に使います。

```bash
cargo run -- -s 127.0.0.1:8000
```

起動後に以下へアクセスできます。

- `/health`
- `/diagnostics`
- `/templates`
- `/overlay`
- `/control`

## アーキテクチャ

Composition Overlay は、できるだけ小さな構成を保っています。

```text
Tauri desktop shell
  -> Overlay window + Control Panel window
  -> OS / window 操作は Tauri invoke

axum local server on 127.0.0.1
  -> HTML UI
  -> state, templates, presets, custom templates, diagnostics

Template engine
  -> pure Rust logic
  -> 0..1 の正規化座標
  -> Overlay ページで SVG 描画

Platform layer
  -> Windows / macOS のクリック透過・画面サンプリング境界
```

主な設計判断:

- **データ / 状態 API は axum が担当。** OS やウィンドウに踏み込む操作だけ Tauri invoke に集約。
- **フロントエンドは axum 配信 HTML。** React / Vite のビルドパイプラインは使わない。
- **ガイド描画は SVG。** テンプレートは正規化座標のプリミティブを返し、Overlay がウィンドウサイズへスケールする。
- **サーバは `127.0.0.1` のみで bind。** ローカル API を外部ネットワークへ公開しない。
- **OS 依存処理は `src/platform/` に隔離。**

## API 概要

主なローカルエンドポイント:

| Method | Path | 用途 |
| --- | --- | --- |
| `GET` | `/health` | 最小ヘルスチェック。 |
| `GET` | `/diagnostics` | version、target、data/log path、template / preset count など。 |
| `GET` / `PATCH` | `/state` | アプリ状態の取得 / 更新。 |
| `GET` | `/templates` | ビルトイン + カスタムテンプレート一覧。 |
| `GET` | `/templates/{id}` | テンプレートを正規化プリミティブとして描画。 |
| `GET` / `POST` | `/presets` | プリセット一覧 / 保存。 |
| `POST` | `/presets/import` | プリセット JSON の import。 |
| `GET` / `POST` | `/custom-templates` | カスタムテンプレート一覧 / 保存。 |
| `POST` | `/custom-templates/validate` | 保存せずにカスタムテンプレート JSON を検証。 |

API メモは [docs/api/index.md](docs/api/index.md) を参照してください。

## ディレクトリ構成

```text
/
├── Cargo.toml              # Rust 依存関係
├── build.rs                # tauri-build 設定
├── tauri.conf.json         # Tauri 設定
├── dist/index.html         # Tauri 用プレースホルダ
├── scripts/                # Smoke / 検証スクリプト
├── src/
│   ├── main.rs             # axum + Tauri 起動、commands、tray、hotkeys
│   ├── views.rs            # root / overlay / control の HTML ハンドラ
│   ├── app_state.rs        # AppState、OverlayState、presets、tools、settings
│   ├── api/                # state / template / preset / custom-template routes
│   ├── templates/          # 正規化座標のガイドテンプレート
│   ├── overlay/            # Tauri ウィンドウ生成
│   ├── platform/           # Windows / macOS 固有処理
│   ├── ui/                 # overlay.html / control.html
│   ├── presets.rs          # ファイルベースのプリセットリポジトリ
│   ├── custom_templates.rs # カスタムテンプレート保存・検証
│   ├── storage.rs          # データディレクトリ、設定、ログ
│   └── color_tools.rs      # 色変換・コントラスト計算
├── icons/                  # バンドル用アイコン
├── res/                    # Windows リソース
└── docs/                   # product / requirements / design / roadmap / ADR
```

## 検証

Rust テスト:

```bash
cargo test
```

`cargo run -- -s 127.0.0.1:8000` でサーバーモードを起動した後、smoke チェック:

```powershell
.\scripts\phase8_smoke.ps1 -BaseUrl http://127.0.0.1:8000
```

クリック透過、最前面維持、画面ピクセル取得、権限、DPI、マルチモニター配置などの GUI 挙動は Windows / macOS 実機で確認してください。

## データとプライバシー

- HTTP サーバは loopback のみに bind します。
- 設定、プリセット、カスタムテンプレート、ログ、アップロードした参照画像は OS のアプリデータディレクトリ配下に保存されます。
- `COMPOSITION_OVERLAY_DATA_DIR` でデータディレクトリを上書きできます。ポータブル運用やテストに使えます。
- 画像オーバーレイはユーザーが選択したローカルファイルを対象にします。

## ライセンス

MIT
