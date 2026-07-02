# Composition Overlay

**Composition Overlay** is a cross-platform desktop app that overlays composition, layout, measurement, and color-checking guides on top of the creative tools you already use. It places a transparent always-on-top layer above illustration apps, design tools, browsers, video editors, and screenshots, and can pass clicks through to the app underneath when needed.

**Languages:** **English** | [日本語](README.ja.md)

Built with **Rust**, **Tauri 2**, **axum 0.8**, and plain **SVG**. The target platform is Windows.

## What Is This Application For?

Many creative tools have guide features, but using the same composition aid across different tools is surprisingly inconvenient.
Composition Overlay lets you handle illustration, manga, UI review, thumbnail creation, implementation comparison, spacing checks, and color checks with one transparent overlay.

- Overlay any guide without touching the artwork or design file.
- Quickly switch between composition templates, grids, frames, and safe areas.
- Keep working in the app underneath while viewing guides with click-through mode.
- Reuse working environments with JSON presets and custom templates.
- Measure distances, pick colors, and check contrast in the same tool.

## Main Features

| Area | Details |
| --- | --- |
| Overlay | Transparent always-on-top window, click-through toggle, visibility toggle, opacity, line color, line width, and dashed line style. |
| Composition guides | Rule of thirds, center cross, quarters, diagonals, X composition, golden ratio, golden spiral, silver ratio, frames, triangle composition, circle, ellipse, concentric circles, and radial rays. |
| Layout guides | Grid, Designer Grid, UI grid, 12 columns, column grid, isometric grid, manga guide, and SNS / video safe areas. |
| Perspective | One-point and two-point perspective with adjustable vanishing points and horizon line. |
| Layers | Multiple template layers, per-layer styles and parameters, and PNG / JPEG / WebP image overlays. |
| Workflow | Presets, custom template JSON validation / import / export, global hotkeys, temporary display, tray / menu-bar residency, and multi-monitor placement. |
| Tools | Line / rectangle measurement, screen eyedropper, color history, HEX / RGB / HSL / HSV / OKLCH display, WCAG contrast checking, eyedropper loupe, and auto-copy. |

## Quick Start

### Prerequisites

- Rust toolchain with edition 2024 support.
- Tauri 2 platform prerequisites:
  - Windows: WebView2 and MSVC Build Tools.
  - macOS: Xcode Command Line Tools.

### Run as a Desktop App

```bash
cargo run
```

The app starts a local axum server on `127.0.0.1:38713`. If the port is already in use, it falls back to an ephemeral loopback port. Tauri then opens two windows:

- **Overlay**: a transparent, always-on-top, click-through-capable guide surface.
- **Control Panel**: the UI for guides, layers, tools, presets, hotkeys, and settings.

### Run in Server Mode

Use this when you want to inspect the API or HTML in a browser.

```bash
cargo run -- -s 127.0.0.1:8000
```

After startup, the following paths are available:

- `/health`
- `/diagnostics`
- `/templates`
- `/overlay`
- `/control`

## Architecture

Composition Overlay keeps the overall structure as small as possible.

```text
Tauri desktop shell
  -> Overlay window + Control Panel window
  -> Tauri invoke for OS / window operations

axum local server on 127.0.0.1
  -> HTML UI
  -> state, templates, presets, custom templates, diagnostics

Template engine
  -> pure Rust logic
  -> normalized 0..1 coordinates
  -> SVG rendering in the Overlay page

Platform layer
  -> Windows / macOS click-through and screen-sampling boundaries
```

Key design decisions:

- **axum handles data / state APIs.** Only OS and window operations are centralized in Tauri invoke.
- **The frontend is HTML served by axum.** There is no React / Vite build pipeline.
- **Guides are rendered as SVG.** Templates return normalized-coordinate primitives, and the Overlay scales them to the window size.
- **The server binds only to `127.0.0.1`.** The local API is not exposed to external networks.
- **OS-specific processing is isolated in `src/platform/`.**

## API Overview

Main local endpoints:

| Method | Path | Purpose |
| --- | --- | --- |
| `GET` | `/health` | Minimal health check. |
| `GET` | `/diagnostics` | Version, target, data/log paths, template / preset counts, and related information. |
| `GET` / `PATCH` | `/state` | Get / update application state. |
| `GET` | `/templates` | Built-in + custom template list. |
| `GET` | `/templates/{id}` | Render a template as normalized primitives. |
| `GET` / `POST` | `/presets` | List / save presets. |
| `POST` | `/presets/import` | Import preset JSON. |
| `GET` / `POST` | `/custom-templates` | List / save custom templates. |
| `POST` | `/custom-templates/validate` | Validate custom template JSON without saving it. |

See [docs/api/index.md](docs/api/index.md) for API notes.

## Directory Structure

```text
/
├── Cargo.toml              # Rust dependencies
├── build.rs                # tauri-build setup
├── tauri.conf.json         # Tauri configuration
├── dist/index.html         # Tauri placeholder
├── scripts/                # Smoke / verification scripts
├── src/
│   ├── main.rs             # axum + Tauri startup, commands, tray, hotkeys
│   ├── views.rs            # HTML handlers for root / overlay / control
│   ├── app_state.rs        # AppState, OverlayState, presets, tools, settings
│   ├── api/                # state / template / preset / custom-template routes
│   ├── templates/          # normalized-coordinate guide templates
│   ├── overlay/            # Tauri window creation
│   ├── platform/           # Windows / macOS-specific processing
│   ├── ui/                 # overlay.html / control.html
│   ├── presets.rs          # file-based preset repository
│   ├── custom_templates.rs # custom template storage / validation
│   ├── storage.rs          # data directory, settings, logs
│   └── color_tools.rs      # color conversion / contrast calculation
├── icons/                  # Bundle icons
├── res/                    # Windows resources
└── docs/                   # product / requirements / design / roadmap / ADR
```

## Verification

Rust tests:

```bash
cargo test
```

After starting server mode with `cargo run -- -s 127.0.0.1:8000`, run the smoke check:

```powershell
.\scripts\phase8_smoke.ps1 -BaseUrl http://127.0.0.1:8000
```

GUI behavior such as click-through, always-on-top behavior, screen pixel sampling, permissions, DPI, and multi-monitor placement should be verified on real Windows / macOS machines.

## Data and Privacy

- The HTTP server binds only to loopback.
- Settings, presets, custom templates, logs, and uploaded reference images are stored under the OS application data directory.
- `COMPOSITION_OVERLAY_DATA_DIR` can override the data directory for portable use or testing.
- Image overlays target local files selected by the user.

## License

MIT
