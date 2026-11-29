# Contributing to Better PhotoPrint

Better PhotoPrint is a Windows app written in Rust with [egui](https://github.com/emilk/egui).

## Build and run

You need stable Rust (1.95 or newer) and the MSVC build tools (Visual Studio Build Tools, "Desktop development with C++" workload).

```powershell
cargo run --release -p better-photoprint   # the app
cargo run -p ui-gallery                    # showcase of the UI components
cargo test --workspace                     # tests
cargo clippy --workspace --all-targets -- -D warnings
```

The program is `target\release\better-photoprint.exe` and needs nothing else to run.

## Project layout

| Folder | Contents |
| --- | --- |
| `crates/core` | Paper sizes, cell layouts, placing a photo in a cell (rotation, Fit/Fill, pan, zoom), the multi-page document. All measurements are in mm and shared by the preview and the print. |
| `crates/imaging` | Loading photos (JPEG, PNG, WebP, BMP, TIFF, GIF), EXIF rotation, thumbnails, cropping and rendering at the printer's resolution. |
| `crates/print-win` | Printing through Win32 GDI: printer list, DEVMODE, printable area, StretchDIBits. On Linux/macOS a simulated printer writes PNG files for testing. All of the app's `unsafe` code lives here. |
| `crates/ui` | The app's own UI kit (theme, buttons, icons, photo cards, layout tiles…). |
| `apps/photoprint` | The app. |
| `apps/ui-gallery` | Showcase of the `crates/ui` components. |

## The UI kit

The whole interface lives in `crates/ui`, written on top of egui without a third-party component library:

- `theme.rs`: light and dark palettes, corner radii, text sizes, applied to egui. Every component takes its colors from here.
- `fonts.rs`: the Inter font (full Vietnamese diacritics).
- `icons/`: icons are SVG files embedded in the binary, parsed by our own small SVG reader and rasterized with tiny-skia at the exact pixel size, once per size. To add one, copy the SVG into `crates/ui/assets/icons/` and add a line to `icons/mod.rs`.
- `button.rs`, `controls.rs` (Switch, Slider, Separator, Badge, Card, tooltip), `overlays.rs` (Select, Popover, Dialog), `tabs.rs`, `widgets.rs` (photo card, layout tile, window buttons…).

Bundled third-party assets (data, not code): [Lucide](https://lucide.dev) icons (ISC, `crates/ui/assets/icons/LICENSE-LUCIDE.txt`) and the [Inter](https://rsms.me/inter/) font (SIL OFL 1.1, `crates/ui/assets/fonts/LICENSE-INTER.txt`).

## App icon

The logo (printer with a "B" badge) is drawn in code by `bpp_ui::icons::app_logo_rgba`, which the window icon, the toolbar and the About dialog all use. The `.exe` icon is `apps/photoprint/assets/app.ico`, embedded by `apps/photoprint/build.rs`. After changing the logo, regenerate the files:

```powershell
cargo run -p bpp-ui --example export_logo -- apps/photoprint/assets
```

## Releases

Every push to `main` runs the tests and clippy on Windows (`.github/workflows/ci.yml`).

To publish a new version, push a tag:

```powershell
git tag v0.2.0
git push origin v0.2.0
```

`release.yml` builds the Windows app with the version taken from the tag and creates a GitHub Release with the single self-contained `BetterPhotoPrint-v0.2.0-windows-x64.exe` attached. The ⓘ button in the app checks this Releases page for new versions.

## Demo mode (automatic screenshots)

```powershell
$env:BPP_DEMO="C:\sample-photos"; $env:BPP_SCREENSHOT="shot.png"; $env:BPP_SCENE="main"   # main | layout | cell | print | printjob | select | about | toast | stress | empty
$env:BPP_THEME="dark"   # optional: light | dark
cargo run -p better-photoprint
```

## License

By contributing you agree that your contribution is licensed under the [PolyForm Noncommercial License 1.0.0](LICENSE.md), like the rest of the project.
