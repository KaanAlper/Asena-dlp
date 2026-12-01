<div align="center">

<img src="ui/logo.png" alt="Asena-dlp Logo" width="140" />

# Asena-dlp

**Fast, Material You video & audio downloader powered by Rust, Slint, and yt-dlp.**

[![Latest Release](https://img.shields.io/github/v/release/KaanAlper/Asena-dlp?style=for-the-badge&logo=github&color=a3d48d&labelColor=1f1f1f)](https://github.com/KaanAlper/Asena-dlp/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/KaanAlper/Asena-dlp/total?style=for-the-badge&color=8ec5fc&labelColor=1f1f1f)](https://github.com/KaanAlper/Asena-dlp/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/KaanAlper/Asena-dlp/build.yml?branch=main&style=for-the-badge&logo=githubactions&labelColor=1f1f1f)](https://github.com/KaanAlper/Asena-dlp/actions/workflows/build.yml)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-blue.svg?style=for-the-badge&labelColor=1f1f1f)](https://www.gnu.org/licenses/gpl-3.0)

*A faithful Rust + Slint port of [Seal](https://github.com/JunkFood02/Seal) for **Android** and **Linux Desktop**.*

[Download](#-download) • [Features](#-features) • [Screenshots](#-screenshots) • [Build from Source](#-build-from-source) • [Credits](#-credits)

</div>

---

## 📱 Screenshots

<div align="center">
  <table>
    <tr>
      <td align="center"><img src="docs/screenshots/01-home.png" alt="Home & Download Queue" width="210" /><br/><sub><b>Home & Queue</b></sub></td>
      <td align="center"><img src="docs/screenshots/02-download-sheet.png" alt="Configure Before Download" width="210" /><br/><sub><b>Configure Sheet</b></sub></td>
      <td align="center"><img src="docs/screenshots/03-format-selection.png" alt="Format Selection & Video Clipper" width="210" /><br/><sub><b>Formats & Clipping</b></sub></td>
      <td align="center"><img src="docs/screenshots/04-appearance.png" alt="Material You Theme Engine" width="210" /><br/><sub><b>Material You</b></sub></td>
    </tr>
  </table>
</div>

---

## ✨ Features

- **Powered by `yt-dlp`, `FFmpeg`, `QuickJS` & `aria2c`** — Download video and audio from hundreds of supported platforms with automatic in-app `yt-dlp` updates (Stable & Nightly channels).
- **Interactive Format Selection & Video Clipping** — Inspect suggested, audio-only, and video-only streams, merge multiple audio tracks, split by chapters, or trim exact ranges with the draggable dual-thumb clip slider.
- **Playlists & Multi-Link Batches** — Pick individual entries or index ranges from playlists, or queue multiple URLs pasted from the clipboard at once.
- **Custom Command Templates & Task Logs** — Write, export, import, and run custom `yt-dlp` command templates with quick flag shortcuts and live auto-scrolling logs.
- **Cookie Profiles & Embedded WebView** — Manage Netscape `cookies.txt` profiles, sign in via Android's embedded WebView to capture cookies directly, and configure custom User-Agent headers.
- **Material You Dynamic Color Engine** — Full Monet/HCT tonal palette generator with 5 palette styles (`TonalSpot`, `Spritz`, `FruitSalad`, `Vibrant`, `Monochrome`), Android 12+ wallpaper dynamic color, AMOLED high contrast, and dark/light/system themes.
- **Downloads History & Backup** — Filterable download library with media details, quick open/share, and JSON export/import backup.
- **Multilingual UI** — English plus the 46 languages Seal is translated into (Türkçe, Deutsch, 日本語, العربية, español…), following the system language or chosen in Look & feel, with instant live switching.
- **Android & Linux Desktop** — One shared Rust + Slint codebase targeting Android (`arm64-v8a`, `armeabi-v7a`, `x86_64`, `universal`) and Linux (`x86_64`, `aarch64`).

---

## 📦 Download

Grab the latest builds from [**GitHub Releases**](https://github.com/KaanAlper/Asena-dlp/releases/latest):

| Platform | Architecture | Artifact | Recommended For |
| :--- | :--- | :--- | :--- |
| **Android** | `arm64-v8a` (`aarch64`) | `Asena-dlp-arm64-v8a.apk` | Most modern Android phones & tablets |
| **Android** | `armeabi-v7a` | `Asena-dlp-armeabi-v7a.apk` | Older 32-bit ARM Android devices |
| **Android** | `x86_64` | `Asena-dlp-x86_64.apk` | Android emulators & x86_64 tablets |
| **Android** | `universal` | `Asena-dlp-universal.apk` | Universal APK (works on all ABIs) |
| **Linux** | `x86_64` | `Asena-dlp-linux-x86_64.tar.gz` | 64-bit Intel/AMD Linux desktops |
| **Linux** | `aarch64` | `Asena-dlp-linux-aarch64.tar.gz` | 64-bit ARM Linux devices (SBCs, ARM laptops) |

Every release asset includes a matching `.sha256` checksum file.

---

## 🛠️ Build from Source

### Prerequisites (Linux Desktop)
- Rust stable toolchain (`rustup`)
- `python3` & `ffmpeg` on `PATH` (optional `aria2c` for external downloader)
- Slint Linux system libraries:
  ```bash
  # Debian / Ubuntu
  sudo apt install libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-dev libgl1-mesa-dev
  ```

### Run & Test
```bash
cargo test --lib                       # Run all unit tests
cargo run --release                    # Launch desktop app
cargo run --example smoke -- <url>     # Run a single CLI download through the engine
cargo run --example screenshots        # Re-render README phone screenshots
```

### Android APKs
Android APKs (`arm64-v8a`, `armeabi-v7a`, `x86_64`, `universal`) are built automatically via GitHub Actions (`cargo-ndk` + Gradle) using the bundled `youtubedl-android` (`library`, `ffmpeg`, `aria2c`) native packages.

---

## 🙏 Credits

- [**Seal**](https://github.com/JunkFood02/Seal) — Original Android app, UI/UX design, and download architecture (GPL-3.0).
- **Seal's translators** — Every language other than English and the hand-written Türkçe comes from Seal's translations ([Hosted Weblate](https://hosted.weblate.org/projects/seal/)), matched string by string by `tools/gen-translations.py`.
- [**yt-dlp**](https://github.com/yt-dlp/yt-dlp) & [**youtubedl-android**](https://github.com/JunkFood02/youtubedl-android) — Media extraction engine and Android runtime libraries.
- [**FFmpeg**](https://ffmpeg.org/) & [**aria2**](https://aria2.github.io/) — Media processing and high-speed downloads.
- [**Slint**](https://slint.dev/) & [**material-colors**](https://crates.io/crates/material-colors) — Native Rust UI toolkit and Material 3 HCT color utilities.

---

## 📄 License

Distributed under the **GNU General Public License v3.0 or later**. See the [Seal](https://github.com/JunkFood02/Seal) project for upstream license attributions.
