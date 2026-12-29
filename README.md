<div align="center">

<img src="app-icon.svg" width="96" alt="Rusty Books icon">

# Rusty Books

**Your books. Your library. Your computer.**

A fast, lightweight, offline e-book library and reader for Windows, macOS and Linux, built in Rust.

[**⬇ Download for Windows, macOS or Linux**](https://github.com/omerneeman2-coder/rusty-books/releases/latest) · [Features](#features) · [Screenshots](#screenshots) · [Build from source](#build-from-source)

![Library](docs/screenshots/library.png)

</div>

## Why Rusty Books?

- **Small and light.** The installer is about 9 MB. The Rust backend uses about 8 MB of RAM, and the whole app uses about 95 MB while you browse your library, as Windows Task Manager counts it. In the background it trims itself to about 60 MB.
- **Built in Rust.** Importing, metadata extraction, format conversion and the database all run in native Rust code ([Tauri 2](https://tauri.app)), not in a bundled browser like Electron.
- **100% offline.** No accounts, no cloud, no telemetry, no CDN. Everything the app needs, including the PDF engine and fonts, ships inside it. Your library and reading activity never leave your computer.
- **Your files stay yours.** Books are read where they are, or copied into a library folder if you prefer. Removing a book from the library never deletes the original file.
- **Handles big libraries.** The library views are virtualized and imports run in the background, so thousands of books stay smooth. The test suite imports 1,500 books.

## Features

**Library**
- Grid, compact list and detailed list layouts
- Search by title, author or description; sort by title, author, date added or progress; filter by format, author, collection or status
- Sections for All Books, Recently Added, Currently Reading, Finished, Favorites, Series, Collections and Authors
- Right-click menu: open, add to series or collection, edit metadata, mark as finished, favorite, show in Explorer / Finder, remove
- Multi-select with Ctrl/Shift-click
- Dark and light app themes. The light theme is cream with big, thin headlines and forest green accents

**Import**
- Drag and drop files or whole folders, or use the file picker (Ctrl+O)
- **Formats:** PDF, EPUB, MOBI, AZW, AZW3, FB2, TXT, RTF, HTML, Markdown
- Title, author, cover, description, publisher, language and ISBN are extracted automatically and can be edited by hand
- Broken or unsupported files get a clear message instead of a crash. DRM-protected Kindle files are detected and reported.

**Series and collections**
- Create, rename and delete them. Deleting one keeps its books.
- Reading order, series numbers (1, 2, 2.5…), custom cover and description
- A book can be in as many collections as you like

**PDF reader**
- Zoom (opens at 89%), fit width, fit page and Ctrl+mouse-wheel zoom
- Page thumbnails, document outline, full-text search with highlights
- Bookmarks, and it reopens where you left off
- Arrow keys, Page Up/Down and Space turn pages; Home/End jump to the start or end

**EPUB and every other format**
- Reflowable text with a table of contents
- Font, font size, line spacing and page width settings
- Light, sepia, dark and black themes
- Bookmarks, a progress slider, and it remembers your position

## Screenshots

Two app themes: **Light** (cream with forest green) and **Dark**. Pick one in Settings → Appearance.

| Light | Dark |
|---|---|
| ![Library, light theme](docs/screenshots/library.png) | ![Library, dark theme](docs/screenshots/library-dark.png) |
| ![Series, light theme](docs/screenshots/series.png) | ![Series, dark theme](docs/screenshots/series-dark.png) |

| PDF reader with thumbnails | EPUB reader |
|---|---|
| ![PDF reader](docs/screenshots/pdf-reader.png) | ![EPUB reader](docs/screenshots/epub-reader.png) |
| **Detailed list** | **On Linux (Ubuntu)** |
| ![Detailed list](docs/screenshots/list.png) | ![Rusty Books on Linux](docs/screenshots/linux.png) |

## Install

### Windows

1. Download `Rusty.Books_1.3.0_x64-setup.exe` from the [latest release](https://github.com/omerneeman2-coder/rusty-books/releases/latest).
2. Run it. It installs for your user only, with no admin rights needed, and adds a Start menu entry. The last page has a desktop-shortcut checkbox.

**Requirements:** Windows 10 or 11 (64-bit). The app uses Microsoft Edge WebView2, which Windows 10 and 11 normally already have. If it's missing, the installer downloads it once.

> Windows SmartScreen may warn about an unknown publisher, because the installer isn't code-signed. Click **More info → Run anyway**.

Your library is stored in `%APPDATA%\com.rustybooks.app` (`library.db` and `covers\`, plus a `Library\` folder if you turn on copy mode).

### macOS

1. Download `Rusty.Books_1.3.0_macOS_universal.dmg` from the [latest release](https://github.com/omerneeman2-coder/rusty-books/releases/latest). It runs on Apple Silicon (M1–M4) and Intel Macs with macOS 11 Big Sur or newer.
2. Open it and drag **Rusty Books** into **Applications**.
3. **One-time step:** Rusty Books isn't signed with a paid Apple developer certificate, so macOS blocks it with a message like *"Rusty Books can't be opened"* or *"is damaged"*. The app is fine. To unblock it, open **Terminal** and run:

   ```bash
   xattr -cr "/Applications/Rusty Books.app"
   ```

   This only removes the "downloaded from the internet" flag from the app. Then open Rusty Books normally. If you copy the app to the Mac in another way (AirDrop, a chat app, a USB drive), run the command again after copying.

On a Mac, shortcuts use ⌘ (⌘F search, ⌘O import, ⌘B bookmark, ⌃⌘F full screen). Your library is stored in `~/Library/Application Support/com.rustybooks.app`.

### Linux

The [latest release](https://github.com/omerneeman2-coder/rusty-books/releases/latest) has three Linux packages for 64-bit PCs. Download the one for your system, open a terminal in the folder you saved it to (usually `cd ~/Downloads`), and run the command:

| Package | For | Command |
|---|---|---|
| `.deb` | Ubuntu 22.04+, Debian 12+, Linux Mint 21+, Pop!_OS | `sudo apt install ./Rusty.Books_1.3.0_amd64.deb` |
| `.rpm` | Fedora | `sudo dnf install ./Rusty.Books-1.3.0-1.x86_64.rpm` |
| `.rpm` | openSUSE | `sudo zypper install --allow-unsigned-rpm ./Rusty.Books-1.3.0-1.x86_64.rpm` |
| `.AppImage` | Any distribution, no install | `chmod +x Rusty.Books_1.3.0_amd64.AppImage && ./Rusty.Books_1.3.0_amd64.AppImage` |

If the AppImage says it can't find `fusermount`, run it with `--appimage-extract-and-run` at the end, or install the `fuse3` package.

Keep the `./` in front of the file name: it tells the package manager to use the downloaded file. The package manager installs everything else the app needs (WebKitGTK). After installing, Rusty Books is in your applications menu.

These commands are tested on Ubuntu 22.04 and 24.04, Debian 12, Fedora and openSUSE Tumbleweed by the [install test](.github/workflows/linux-install-test.yml).

Your library is stored in `~/.local/share/com.rustybooks.app`.

## Build from source

**On Windows you need:**
- [Rust](https://rustup.rs) with the MSVC toolchain
- [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the "Desktop development with C++" workload
- [Node.js](https://nodejs.org) 20 or newer

```powershell
git clone https://github.com/omerneeman2-coder/rusty-books.git
cd rusty-books
npm install
npm run tauri dev       # run in development mode
npm run tauri build     # release build + NSIS installer in src-tauri/target/release/bundle/nsis
```

Run the backend tests:

```powershell
cd src-tauri
cargo test
```

Create sample books for testing (EPUB, PDF, FB2, TXT, MD, HTML, RTF, plus a broken file and an unsupported one). A set of them is already in [`samples/`](samples):

```powershell
cd src-tauri
cargo run --example make_samples -- ../samples
```

> If the MSVC linker fails with `LNK1104` because the project sits in a very long folder path, set a short build folder first, for example: `$env:CARGO_TARGET_DIR = "C:\rbt"`.

**On Linux** you need Rust, Node.js 20 or newer, and the WebKitGTK development packages. On Ubuntu or Debian:

```bash
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev patchelf
npm install
npm run tauri build -- --bundles appimage,deb,rpm
```

**On macOS** you need Rust, Node.js 20 or newer, and the Xcode command line tools (`xcode-select --install`):

```bash
npm install
npm run tauri build -- --bundles app,dmg
```

The Linux and macOS packages for each release are built automatically by GitHub Actions ([linux.yml](.github/workflows/linux.yml), [macos.yml](.github/workflows/macos.yml)).

## How it works

| Area | Where |
|---|---|
| Database (SQLite, WAL, migrations, transactions) | [`src-tauri/src/db.rs`](src-tauri/src/db.rs) |
| Import pipeline (background thread, folders, duplicate check, copy or reference) | [`src-tauri/src/import.rs`](src-tauri/src/import.rs) |
| Metadata extraction and conversion for each format | [`src-tauri/src/formats/`](src-tauri/src/formats) |
| Cover thumbnails | [`src-tauri/src/covers.rs`](src-tauri/src/covers.rs) |
| `rbook://` local protocol (covers, files, EPUB resources, path-traversal safe) | [`src-tauri/src/protocol.rs`](src-tauri/src/protocol.rs) |
| Commands the UI calls | [`src-tauri/src/commands.rs`](src-tauri/src/commands.rs) |
| Library UI, series, collections, authors | [`src/components/`](src/components) |
| Readers (bundled pdf.js for PDF, reflowable reader for everything else) | [`src/reader/`](src/reader) |

**Stack:** Rust, Tauri 2, SQLite (rusqlite), React 19, TypeScript, Vite, pdf.js.

**Memory:** GPU compositing is turned off in WebView2 because it alone used about 250 MB. The PDF reader keeps only the pages near the screen rendered and frees the rest. The PDF engine loads only when you open a book, and when the window is in the background the app asks WebView2 to trim its memory.

## License

[MIT](LICENSE)
