# OpenPDFEditor

A fast, clean, open-source **native desktop PDF reader and study annotator** built in **Rust** for **Windows and Linux** (with macOS support).

No Electron. No browser wrapper. No \$20/month subscription. No cloud uploads.

Designed around the things students and researchers actually do every day — reading lecture slides, highlighting key definitions, underlining theorems, scribbling quick notes, searching, and exporting clean study summaries — while keeping the interface calm and uncluttered.

## Features

- **Focused Study Markup Tools:** Highlight (text-snap **or** freehand marker for equations/slides), Underline, Squiggly Underline, Strikethrough, Sticky / Margin Notes, Freehand Pen, Eraser, Inline Text Notes, and Callout Shapes (Arrow, Box, Line).
- **Quick Markup Popup:** Select any text in **Select (`V`)** mode to get an instant floating bar with 5 curated study colors, underline, squiggly, strike, note, and copy.
- **Spec-Compliant PDF Saving:** Annotations are serialized with standard ISO 32000-1 `/Annots` entries and `/AP` Form XObject appearance streams (plus UTF-16BE `/Contents` for full Unicode / German `äöüß€` support), so saved files display properly in Adobe Reader, Firefox, Chrome, Okular, and Preview.
- **Study-First Themes & Night Page Mode:** Switch between **Light**, **Sepia**, and **Dark** studio themes, plus a luminance-preserving **Night Study Page Filter** that softens white slides without ruining colored diagrams.
- **Study Notes Sidebar & Markdown Export:** Review all highlights and notes grouped by page, filter by type or color, jump straight to the source page, and export to a Markdown (`.md`) study guide.
- **Lightweight Page Utilities:** Thumbnail rail with rotate, reorder, delete, **Insert Blank / Lined / 5mm Grid / Dotted Note Page**, **Merge PDF**, and **Extract Page**.
- **Built-in Sample Lecture:** Click **Try Sample Lecture** on the start screen to test every tool immediately without needing a file.
- **Atomic Local Saves:** Saves write to a temporary file, sync to disk, and replace atomically so your notes never corrupt.

## Stack

- **UI:** [`iced`](https://iced.rs) `0.14` (pure native Rust GPU/software rendering, no webview)
- **Rendering & Text Geometry:** Google **PDFium** via [`pdfium-render`](https://github.com/ajrcarey/pdfium-render) (Apache-2.0)
- **Annotation Serialization & Study Templates:** [`lopdf`](https://github.com/J-F-Liu/lopdf) (MIT)

## Download Windows `.exe` (GitHub Actions / Releases)

Every push to `main` (and manual run of the **CI** workflow) builds a **single-file standalone `openpdfeditor.exe`** with PDFium embedded inside — no separate `pdfium.dll` needed:

1. Open the repository's **Actions** tab on GitHub and click the latest green **CI** run.
2. Under **Artifacts**, download **`openpdfeditor-windows-x64-exe`** (raw `.exe`) or **`openpdfeditor-windows-x64-zip`** (`.exe` + licenses/README).
3. Unzip (if using the `.zip`) and double-click `openpdfeditor.exe`.

For permanent versioned downloads, push a tag like `v0.1.0` (or trigger the **Release** workflow manually) to publish assets to GitHub **Releases**.

## Building from Source

### Prerequisites
- Rust toolchain (`1.88+`)
- **Linux:** `libfontconfig1-dev`, `libfreetype6-dev`, `libxkbcommon-dev`, `libwayland-dev`, `libgtk-3-dev`

### 1. Fetch PDFium (`chromium/8179`)

**Linux / macOS:**
```bash
./scripts/fetch-pdfium.sh
```

**Windows (PowerShell):**
```powershell
.\scripts\fetch-pdfium.ps1
```

### 2. Run

```bash
cargo run --release
# Or open a file directly:
cargo run --release -- lecture07.pdf
```

### 3. Single-File Standalone Build (`embed-pdfium`)

To bundle PDFium (gzip-compressed) directly into the executable so it runs standalone without a separate `libpdfium.so` / `pdfium.dll`:

```bash
cargo build --release --features embed-pdfium
```

On first launch, the binary extracts PDFium once into your OS cache directory and reuses it on subsequent launches.

> Without `--features embed-pdfium`, place `libpdfium.so` (Linux) or `pdfium.dll` (Windows) next to the `openpdfeditor` executable when distributing.

### 4. Test

```bash
cargo test
```

## Keyboard Shortcuts

| Key | Action |
| --- | --- |
| `V` | Select text & edit annotations |
| `H` | Highlight (text snap / freehand) |
| `U` | Underline |
| `W` | Squiggly underline |
| `S` | Strikethrough |
| `N` | Sticky / margin note |
| `P` | Freehand pen |
| `E` | Eraser |
| `T` | Inline text note |
| `A` | Shapes (arrow, box, line) |
| `Ctrl + S` / `Ctrl + Shift + S` | Save / Save As |
| `Ctrl + O` | Open PDF |
| `Ctrl + F` | Find in document |
| `Ctrl + Z` / `Ctrl + Y` | Undo / Redo |
| `Ctrl + B` | Toggle sidebar |
| `Ctrl + +/-/0` | Zoom in / out / Fit width |
| `?` | Keyboard shortcuts cheat sheet |

## License

Licensed under the **GNU General Public License v3.0** — see [LICENSE](LICENSE).
