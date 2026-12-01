<p align="center">
  <img src="apps/photoprint/assets/icon-512.png" width="128" height="128" alt="Better PhotoPrint icon">
</p>

<h1 align="center">Better PhotoPrint</h1>

<p align="center">Put several photos on one sheet of paper and print them at their real size.</p>

---

Windows' (and macOS's) built-in photo printing only offers a few fixed layouts and often shrinks or crops your photos. Better PhotoPrint lets you decide exactly how a page is split, which photo goes where, and prints every photo at the size you see on screen. Two A5 photos on one A4 sheet, four 10 × 15 cm prints on Letter paper, a passport-style grid: all in a few clicks.

The app's interface is in Vietnamese. This guide gives the Vietnamese name of each button in quotes, with its English meaning.

## Download and install

### Windows

1. Open the [Releases page](https://github.com/dotuananhz/better-photoprint/releases/latest).
2. Download `BetterPhotoPrint-Setup-<version>.exe`.
3. Run it and follow the steps. It installs for your Windows account only, so no admin rights are needed. You can also tick the option to add a desktop shortcut.
4. Start **Better PhotoPrint** from the Start menu.

To update, download and run the newer setup file: it replaces the old version and keeps your settings. To uninstall, open Windows **Settings > Apps > Installed apps**, find Better PhotoPrint and click **Uninstall**.

Windows 10 or 11 (64-bit) is required.

The installer is not code-signed, so Windows SmartScreen may show "Windows protected your PC". Click **More info**, then **Run anyway**.

### macOS

1. On the [Releases page](https://github.com/dotuananhz/better-photoprint/releases/latest), download `BetterPhotoPrint-<version>-macOS.dmg`.
2. Open it and drag **Better PhotoPrint** onto **Applications**.
3. Start it from Applications or Launchpad.

To update, do the same and choose **Replace**. To uninstall, drag Better PhotoPrint from Applications to the Trash. The app is signed and notarized by Apple, so it opens without warnings. macOS 11 or newer, on Apple silicon or Intel Macs.

## Print your first page

1. **Pick the paper.** On the toolbar choose the paper size ("Khổ giấy"), portrait or landscape ("Dọc" / "Ngang"), the margin ("Lề") and the spacing between photos ("Khoảng cách").
2. **Split the page.** Click **"Chia ô"** (layout) and pick a layout: one photo, 2 columns, 2 rows, 1 + 2, 2 × 2, 3 × 3 and more, or type your own number of rows and columns.
3. **Add photos.** Drag photos or a whole folder from File Explorer (Finder on a Mac) onto the window, or click **"Thêm ảnh"** (add photos, Ctrl+O, ⌘O on a Mac). They appear in the list on the right.
4. **Place them.** Drag a photo from the list into a cell. Double-click a photo to drop it into the next empty cell. Drag one cell onto another to swap them.
5. **Print.** Click **"In"** (print, Ctrl+P, ⌘P on a Mac), check the settings and print.

New pages are added automatically when you place more photos than fit, and you can add or remove pages with the bar under the page.

## Adjust a photo

Click a photo on the page to show its toolbar:

| Button | What it does |
| --- | --- |
| Rotate left / right | Turn the photo 90° (Shift+R / R) |
| **"Vừa ô"** (fit) | Show the whole photo inside the cell, leaving blank space if the shapes differ |
| **"Lấp đầy"** (fill) | Cover the whole cell, cropping what does not fit |
| **"Kéo giãn"** (stretch) | Stretch the photo to the cell, ignoring its proportions |
| Zoom in / out | Make the photo bigger or smaller inside the cell (or use the mouse wheel) |
| Remove | Take the photo out of the cell (Delete) |

In fill mode, drag inside the cell to choose which part of the photo shows. Photos are turned automatically to match the cell, so a landscape photo in a portrait cell is rotated for you.

## Print settings

The print dialog lets you choose:

- **Pages ("Trang")**: all pages, only the page you are looking at, or a custom range such as `1-3, 5`.
- **Printer, number of copies, color or black and white, high quality, two-sided printing.**
- **"Cài đặt khác"** (more settings, Windows): opens your printer's own settings, where you can pick the paper type (for example glossy photo paper) or borderless printing if your printer supports it.
- **"Loại giấy"** (paper type) and **"In không viền"** (borderless, macOS): the same choices, right in the print dialog, as your printer reports them.

Before you print, the app warns you about:

- **Low resolution**: a photo printed larger than its pixels allow (below 150 DPI) may look blurry. The cell shows an orange "DPI" label.
- **Unprintable edges**: most printers cannot print right up to the edge of the paper. That strip is shown in red on the page. Anything inside it will be cut off, so the app suggests a margin that keeps your photos whole.

## More

- **Select several photos** in the list by clicking them (Shift+click selects a range), then press Delete to remove them all.
- **Undo / redo**: Ctrl+Z / Ctrl+Y.
- **Light or dark look**: use the sun, moon and screen buttons in the bottom-left corner. The screen button follows your Windows setting.
- **Updates**: click the ⓘ button in the bottom-left corner to see the app version and check whether a new release is available.
- The app remembers your paper, layout, printer and look for next time.

## Troubleshooting

- **The preview and the print look different in size.** Make sure the printer's own settings ("Cài đặt khác") are not set to "fit to page" or a different paper size.
- **The edges of my photos are cut off.** Increase the margin until no photo touches the red area, or turn on borderless printing in "Cài đặt khác" if your printer has it.
- **The app does not open.** If your graphics card does not support DirectX 12 or Vulkan, the app switches to OpenGL by itself. If it still cannot start, it shows an error message, and what happened is saved to `%TEMP%\better-photoprint\startup.log`. Please attach this file when you report the problem.
- **The app froze.** A log of what the app was doing is saved to `%TEMP%\better-photoprint\treo.log`. Please attach this file when you report the problem.

Questions and bug reports are welcome on the [Issues page](https://github.com/dotuananhz/better-photoprint/issues).

Better PhotoPrint does not collect any personal data: see the [privacy policy](PRIVACY.md).

## License

© Kahald Team. Maintained by Do Tuan Anh.

Better PhotoPrint is source-available under the [PolyForm Noncommercial License 1.0.0](LICENSE.md). You may use, copy, change and share it for free for any **noncommercial** purpose: personal use, study, research, charities, schools and public institutions. You may **not** use it, or its source code, to make money. For commercial use, please contact the maintainer.

The app uses the [Inter](https://rsms.me/inter/) font (SIL Open Font License 1.1) and [Lucide](https://lucide.dev) icons (ISC License).

Want to build the app yourself or contribute? See [CONTRIBUTING.md](CONTRIBUTING.md).
