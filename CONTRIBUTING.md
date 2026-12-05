# Contributing to Better PhotoPrint

Better PhotoPrint (proprietary, source private) is a Windows and macOS app written in Rust with [egui](https://github.com/emilk/egui).

## Build and run

You need stable Rust (1.95 or newer). On Windows you also need the MSVC build tools (Visual Studio Build Tools, "Desktop development with C++" workload); on macOS, the Xcode Command Line Tools (`xcode-select --install`).

```powershell
cargo run --release -p better-photoprint   # the app
cargo run -p ui-gallery                    # showcase of the UI components
cargo test --workspace                     # tests
cargo clippy --workspace --all-targets -- -D warnings
```

The program is `target\release\better-photoprint.exe` (`target/release/better-photoprint` on macOS) and needs nothing else to run.

### Printing on macOS

On macOS the app prints through CUPS, the system's printing service: every page becomes a PDF at the exact paper size and is sent with scaling turned off, so photos come out at their true size. The printable area, borderless support and paper types come from the printer through CUPS, and appear in the print dialog ("Loại giấy", "In không viền") instead of the Windows driver dialog.

To check what CUPS reports for each printer, or send a test page (a gray box filling the printable area, with a 10 mm square in each corner):

```bash
cargo run -p bpp-print-win --example printers -- A4            # or A5, A6, Letter, 10x15, 13x18; add --landscape
cargo run -p bpp-print-win --example printers -- 10x15 --print  # first printer, or --print <name>
```

Without a printer, `BPP_PDF_PRINTER=<folder> cargo run -p better-photoprint` adds a "PDF (test)" printer that writes each job to that folder as the PDF a real printer would receive. For the whole path through CUPS, Homebrew's `cups` package has a fake network printer, which macOS finds by itself:

```bash
brew install cups
/opt/homebrew/opt/cups/bin/ippeveprinter -2 -k -d /tmp/ipp-spool -f application/pdf "Test Printer"
```

Jobs it receives are kept in the spool folder.

## Project layout

| Folder | Contents |
| --- | --- |
| `crates/core` | Paper sizes, cell layouts, placing a photo in a cell (rotation, Fit/Fill, pan, zoom), the multi-page document. All measurements are in mm and shared by the preview and the print. |
| `crates/imaging` | Loading photos (JPEG, PNG, WebP, BMP, TIFF, GIF), EXIF rotation, thumbnails, cropping and rendering at the printer's resolution. |
| `crates/print-win` | Printing. Windows: Win32 GDI (printer list, DEVMODE, printable area, StretchDIBits). macOS: CUPS (`cups.rs`) with a small PDF writer (`pdf.rs`). On Linux a simulated printer writes PNG files for testing. All of the app's `unsafe` code lives here, except the macOS title-bar tweak in `apps/photoprint/src/macos.rs`. |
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

The logo (a solid printer printing a photo, on the lime, 8° tilted tile of the Kahald logo kit) is drawn in code by `bpp_ui::icons::app_logo_rgba`, which the window icon, the toolbar and the About dialog all use. The `.exe` icon is `apps/photoprint/assets/app.ico`, embedded by `apps/photoprint/build.rs`. On macOS the icon (`apps/photoprint/assets/icon-macos-1024.png`, also the Dock icon while the app runs) follows Apple's icon grid: a rounded square in the kit's dark green (`#20271F`) with the logo in its middle, drawn by `bpp_ui::icons::macos_icon_rgba`. After changing the logo, regenerate the files:

```powershell
cargo run -p bpp-ui --example export_logo -- apps/photoprint/assets
cargo run -p bpp-ui --example export_macos_icon -- apps/photoprint/assets
```

## Releases

Every push to `main` runs the tests and clippy on Windows and macOS (`.github/workflows/ci.yml`).

To publish a new version, push a tag:

```powershell
git tag v0.2.0
git push origin v0.2.0
```

`release.yml` builds the app with the version taken from the tag, on Windows and macOS, and creates a GitHub Release with both files attached:

- Windows: an installer made with [Inno Setup](https://jrsoftware.org/isinfo.php) (`installer/better-photoprint.iss`), `BetterPhotoPrint-Setup-0.2.0.exe`.
- macOS: a universal app (Apple silicon and Intel) in a disk image, `BetterPhotoPrint-0.2.0-macOS.dmg`, made by `installer/macos/build-dmg.sh` (window layout in `installer/macos/dmg-settings.py`, applied with [dmgbuild](https://dmgbuild.readthedocs.io)). It is signed with the Developer ID and notarized when the signing secrets are set (see below); otherwise it is signed ad hoc and macOS asks the user to allow it once in System Settings > Privacy & Security.

The Windows installer is per-user by default (no admin rights), adds a Start menu shortcut and an uninstaller. CI also builds the installer and the disk image on every push, so a broken script is caught early.

To build the installer locally, install Inno Setup 6, then:

```powershell
cargo build --release -p better-photoprint
./installer/build-installer.ps1 -Version 0.2.0   # writes dist\BetterPhotoPrint-Setup-0.2.0.exe
```

### Signing and notarizing the macOS app

With an Apple Developer account, the release signs the app with a Developer ID and has Apple notarize it, so macOS opens it without any warning. Without these secrets, the release still works but the app is signed ad hoc and users must click "Open Anyway" once. Only the account holder of the Apple Developer team can create the certificate.

1. **Developer ID certificate.** On a Mac, open Keychain Access > Certificate Assistant > Request a Certificate From a Certificate Authority, enter your email, choose "Saved to disk". On [developer.apple.com > Certificates](https://developer.apple.com/account/resources/certificates/list) click +, pick **Developer ID Application**, upload that request and download the certificate. Double-click it to add it to the keychain, then in Keychain Access > My Certificates right-click "Developer ID Application: …" > Export, as a `.p12` with a password.
2. **API key for notarization.** In [App Store Connect > Users and Access > Integrations > App Store Connect API](https://appstoreconnect.apple.com/access/integrations/api), create a team key with the **Developer** role and download the `.p8` file (it can only be downloaded once). Note its Key ID and the Issuer ID shown above the list.
3. **GitHub secrets.** In the repository's Settings > Secrets and variables > Actions, add:

| Secret | Value |
| --- | --- |
| `MACOS_CERTIFICATE` | the `.p12`, base64: `base64 -i DeveloperID.p12 \| pbcopy` |
| `MACOS_CERTIFICATE_PASSWORD` | the password chosen when exporting the `.p12` |
| `APPSTORE_API_KEY` | the text of the `.p8` file (`pbcopy < AuthKey_XXXX.p8`) |
| `APPSTORE_KEY_ID` | the key's Key ID |
| `APPSTORE_ISSUER_ID` | the Issuer ID |

The next release tag then produces a notarized disk image. To sign and notarize locally instead, with the certificate in your keychain: `xcrun notarytool store-credentials bpp` once, then `MACOS_SIGN_IDENTITY="Developer ID Application: …" NOTARY_PROFILE=bpp ./installer/macos/build-dmg.sh 0.2.0`.

To build the disk image locally on a Mac:

```bash
./installer/macos/build-dmg.sh 0.2.0   # writes dist/BetterPhotoPrint-0.2.0-macOS.dmg
```

The ⓘ button in the app checks this Releases page for new versions.

### Microsoft Store

The release also builds `BetterPhotoPrint-0.2.0-Store.msix`, kept as the `microsoft-store` artifact of the workflow run (not attached to the GitHub Release, since it is unsigned: Partner Center signs it). Upload it in [Partner Center](https://partner.microsoft.com/dashboard/apps-and-games/overview) > Better PhotoPrint > a new submission > Packages.

- The package identity in `installer/msix/AppxManifest.xml` comes from Partner Center (Product identity) and must not change.
- The Store version is `major.minor.patch.0` from the tag, and each submission needs a higher version than the last.
- The Store build sets `BPP_STORE=1`, so the About dialog says updates come from the Store instead of offering the GitHub update check.
- Logos are rendered by `cargo run -p bpp-ui --example export_msix_assets`; `installer/msix/build-msix.ps1` does it, then runs `makepri` and `makeappx` from the Windows SDK.
- The privacy policy for the Store listing is [PRIVACY.md](PRIVACY.md).

To build the package locally (Windows SDK needed):

```powershell
$env:BPP_STORE = "1"; cargo build --release -p better-photoprint; Remove-Item Env:BPP_STORE
./installer/msix/build-msix.ps1 -Version 0.2.0   # writes dist\BetterPhotoPrint-0.2.0-Store.msix
```

## Mac App Store

The macOS app is sold on the Mac App Store as a paid app (Apple handles payment and updates; there is no trial or purchase code in the app). `installer/macos/build-mas.sh` builds the sandboxed package (`entitlements-mas.plist`), and the release workflow's `macos-appstore` job runs it when these repository secrets exist:

| Secret | What |
| --- | --- |
| `MAS_CERTIFICATE` | base64 of a .p12 with the "Apple Distribution" (or "3rd Party Mac Developer Application") and "Mac Installer Distribution" (or "3rd Party Mac Developer Installer") certificates and their private key |
| `MAS_CERTIFICATE_PASSWORD` | the .p12 password |
| `MAS_PROVISION_PROFILE` | base64 of the Mac App Store provisioning profile for the app's App ID |
| `MAS_TEAM_ID` | the 10-character Team ID |

The App ID (bundle ID) is `com.kahaldteam.betterphotoprint` unless `MAS_BUNDLE_ID` says otherwise. Upload the `.pkg` from the run's `macos-appstore` artifact with the Transporter app.

## Demo mode (automatic screenshots)

```powershell
$env:BPP_DEMO="C:\sample-photos"; $env:BPP_SCREENSHOT="shot.png"; $env:BPP_SCENE="main"   # main | layout | cell | print | printjob | select | about | purchase | toast | stress | empty
$env:BPP_THEME="dark"   # optional: light | dark
$env:BPP_LANG="vi"      # optional: en | vi (default: the system language, English if it is not Vietnamese)
$env:BPP_LICENSE="trial:5"   # optional: fake the license: trial:<days> | expired | full (BPP_SCENE=purchase shows the buy dialog)
cargo run -p better-photoprint
```

## License

The code is proprietary and private to Kahald Team. By contributing you agree that your contribution belongs to Kahald Team and is covered by the [End User License Agreement](LICENSE.md) like the rest of the project.
