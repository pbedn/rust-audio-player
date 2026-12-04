# Audio Player

Minimalistic Windows desktop audio player built with Tauri and Rust. The interface is a local HTML/CSS app, while Rust handles audio playback and the saved playlist.

![Audio Player library screen](docs/screen.png)

## Features

- Play, pause, skip, seek, and adjust volume.
- Add audio files with the file picker or drag and drop.
- Save the playlist and appearance settings between launches.
- Choose light or dark mode and save a separate accent color for each theme.
- Start playback only when you select a track or press Play.
- Decode MP3, WAV, FLAC, Ogg Vorbis, and AAC audio in M4A/MP4 containers with the bundled Rodio/Symphonia backend. No separate FFmpeg install or codec pack is required.

The first iteration targets Windows. Video playback and Linux support are possible future iterations.

## Requirements

- Windows 10 or 11.
- Stable Rust toolchain with the MSVC target.
- Microsoft C++ Build Tools and the Windows SDK, as required by Tauri.
- Microsoft Edge WebView2 Runtime. It is included with most current Windows installations.

## Build and run

From the repository root in PowerShell:

```powershell
cargo run --release
```

Build the Windows executable:

```powershell
cargo build --release
```

The executable is written to `target/release/audio-player.exe`. Tauri's configured Windows installer bundles can be built with the Tauri CLI after installing it:

```powershell
cargo install tauri-cli
cargo tauri build
```

## Project layout

- `frontend/` — app interface and styling.
- `src/` — Rust playback backend and Tauri entry point.
- `tauri.conf.json` — Tauri window, frontend, and bundle configuration.
- `docs/screen.png` — Library screen capture.
- `mockups/` — original interface direction.

`Cargo.lock` is included so builds use the recorded Rust dependency versions.

## Publish to GitHub

Create an empty repository on GitHub, then connect and push this local repository:

```powershell
git add .
git commit -m "Initial Audio Player release"
git branch -M main
git remote add origin https://github.com/<account>/<repository>.git
git push -u origin main
```

After pushing code, push a version tag to build the Windows executable and create a GitHub Release with generated notes:

```powershell
git tag v0.1.0
git push origin v0.1.0
```
