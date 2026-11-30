# Asena-dlp

A Rust port of [Seal](https://github.com/JunkFood02/Seal), the yt-dlp front end for Android. The UI is Slint, the download logic is a port of Seal's `DownloadUtil`, and the app updates yt-dlp by itself, which is what keeps downloads working when a site changes.

Python, ffmpeg and QuickJS come from the same `youtubedl-android` build Seal ships; yt-dlp itself is downloaded on first start and kept current.

## Build

```
cargo test --lib                       # engine and settings tests
cargo run                              # desktop preview (needs python3)
cargo run --example smoke -- <url>     # one real download through the engine
```

APKs are built by GitHub Actions (cargo-ndk + Gradle). Run **Release** to bump the version from the commit messages and publish every APK.
