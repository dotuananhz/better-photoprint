<p align="center">
  <img src="apps/photoprint/assets/icon-512.png" width="128" height="128" alt="Better PhotoPrint icon">
</p>

<h1 align="center">Better PhotoPrint</h1>

<p align="center">Put several photos on one sheet of paper and print them at their real size.</p>

---

Windows' (and macOS's) built-in photo printing only offers a few fixed layouts and often shrinks or crops your photos. Better PhotoPrint lets you decide exactly how a page is split, which photo goes where, and prints every photo at the size you see on screen. Two A5 photos on one A4 sheet, four 10 × 15 cm prints on Letter paper, a passport-style grid: all in a few clicks.

The app speaks **English** and **Vietnamese** (Tiếng Việt). It starts in your system language (Vietnamese on a Vietnamese system, English otherwise); change it with the language picker in the bottom-left corner. This guide uses the English button names.

## Get the app

Better PhotoPrint is a paid app: a **7-day free trial** starts when you first open it, and a one-time **lifetime license** (about $1) unlocks it for good. Layout and preview always work; once the trial ends, printing asks you to buy.

- **Windows 10 or 11 (64-bit):** install it from the [Microsoft Store](https://apps.microsoft.com/detail/9MZ8HJS1WCHK). The Store handles the trial, the purchase and updates.
- **macOS:** planned for the Mac App Store.

## Print your first page

1. **Pick the paper.** On the toolbar choose the paper size, portrait or landscape, the margin and the spacing between photos.
2. **Split the page.** Click **Layout** and pick a layout: one photo, 2 columns, 2 rows, 1 + 2, 2 × 2, 3 × 3 and more, or type your own number of rows and columns.
3. **Add photos.** Drag photos or a whole folder from File Explorer (Finder on a Mac) onto the window, or click **Add photos** (Ctrl+O, ⌘O on a Mac). They appear in the list on the right.
4. **Place them.** Drag a photo from the list into a cell. Double-click a photo to drop it into the next empty cell. Drag one cell onto another to swap them.
5. **Print.** Click **Print** (Ctrl+P, ⌘P on a Mac), check the settings and print.

New pages are added automatically when you place more photos than fit, and you can add or remove pages with the bar under the page.

## Adjust a photo

Click a photo on the page to show its toolbar:

| Button | What it does |
| --- | --- |
| Rotate left / right | Turn the photo 90° (Shift+R / R) |
| **Fit** | Show the whole photo inside the cell, leaving blank space if the shapes differ |
| **Fill** | Cover the whole cell, cropping what does not fit |
| **Stretch** | Stretch the photo to the cell, ignoring its proportions |
| Zoom in / out | Make the photo bigger or smaller inside the cell (or use the mouse wheel) |
| Remove | Take the photo out of the cell (Delete) |

In fill mode, drag inside the cell to choose which part of the photo shows. Photos are turned automatically to match the cell, so a landscape photo in a portrait cell is rotated for you.

## Print settings

The print dialog lets you choose:

- **Pages**: all pages, only the page you are looking at, or a custom range such as `1-3, 5`.
- **Printer, number of copies, color or black and white, high quality, two-sided printing.**
- **More settings** (Windows): opens your printer's own settings, where you can pick the paper type (for example glossy photo paper) or borderless printing if your printer supports it.
- **Paper type** and **Borderless** (macOS): the same choices, right in the print dialog, as your printer reports them.

Before you print, the app warns you about:

- **Low resolution**: a photo printed larger than its pixels allow (below 150 DPI) may look blurry. The cell shows an orange "DPI" label.
- **Unprintable edges**: most printers cannot print right up to the edge of the paper. That strip is shown in red on the page. Anything inside it will be cut off, so the app suggests a margin that keeps your photos whole.

## More

- **Select several photos** in the list by clicking them (Shift+click selects a range), then press Delete to remove them all.
- **Undo / redo**: Ctrl+Z / Ctrl+Y.
- **Light or dark look**: use the sun, moon and screen buttons in the bottom-left corner. The screen button follows your Windows setting.
- **Language**: pick English or Tiếng Việt next to the light/dark buttons. The app remembers your choice.
- **About and license**: click the ⓘ button in the bottom-left corner to see the version, your trial status, a **Buy license** button and the license terms. Updates come from the Store; the app does not check for them itself.
- The app remembers your paper, layout, printer and look for next time.

## Troubleshooting

- **The preview and the print look different in size.** Make sure the printer's own settings ("More settings") are not set to "fit to page" or a different paper size.
- **The edges of my photos are cut off.** Increase the margin until no photo touches the red area, or turn on borderless printing in "More settings" if your printer has it.
- **The app does not open.** If your graphics card does not support DirectX 12 or Vulkan, the app switches to OpenGL by itself. If it still cannot start, it shows an error message, and what happened is saved to `%TEMP%\better-photoprint\startup.log`. Please attach this file when you report the problem.
- **The app froze.** A log of what the app was doing is saved to `%TEMP%\better-photoprint\treo.log`. Please attach this file when you report the problem.

Need help or want to report a problem? Use the support link on the app's Microsoft Store page.

Better PhotoPrint does not collect any personal data: see the [privacy policy](PRIVACY.md).

## License

© 2026 Kahald Team. Maintained by Do Tuan Anh.

Better PhotoPrint is proprietary software, not open source. Using it is covered by the [End User License Agreement](LICENSE.md). The source code is private.

The app uses the [Inter](https://rsms.me/inter/) font (SIL Open Font License 1.1) and [Lucide](https://lucide.dev) icons (ISC License).

## If the app will not install or open

- **The Store will not install it.** Check that Windows is up to date and the Microsoft Store is signed in, then try again.
- **The trial or purchase is not recognised.** Open the Store once while online so it can refresh your license, then restart the app. After you buy, the app unlocks printing right away.
- **macOS says the app cannot be opened or verified.** Open **System Settings > Privacy & Security**, scroll down and click **Open Anyway** next to Better PhotoPrint.

Still stuck? Use the support link on the Store page with your system version and a screenshot of the message.
