# Developer Guide

## Build requirements

- Windows 10 or 11 with the MSVC toolchain.
- A stable Rust toolchain.
- Microsoft C++ Build Tools and the Windows SDK.
- WebView2 Runtime to run the built application. Windows 11 and most current Windows 10 installations already include it.
- Tauri CLI only if you want to build installer packages. The frontend is plain HTML, CSS, and JavaScript, so Node.js and npm are not required.

## Build and run

From the repository root in PowerShell:

```powershell
cargo run --release
```

Build the Windows executable:

```powershell
cargo build --locked --release
```

The executable is written to `target/release/audio-player.exe`.

## Build installer packages

Install the Tauri CLI, then build the configured NSIS setup executable and MSI:

```powershell
cargo install tauri-cli
cargo tauri build
```

The default Tauri installer downloads and runs the WebView2 bootstrapper if the runtime is missing, so installation in that case requires an internet connection. Tauri also supports embedding an offline WebView2 installer, which adds roughly 127 MB to the installer.

## GitHub releases

The workflow in `.github/workflows/release-windows.yml` runs when a `v*` tag is pushed. It builds `audio-player.exe` on Windows and attaches it to a GitHub Release with generated notes.

After pushing the source branch, publish a version tag with:

```powershell
git tag v0.1.0
git push origin v0.1.0
```

## Project layout

- `frontend/` — app interface and styling.
- `frontend/fonts/` — the bundled DM Sans and Inter variable fonts with their OFL licenses.
- `src/` — Rust playback backend and Tauri entry point.
- `tauri.conf.json` — Tauri window, frontend, and bundle configuration.
- `capabilities/` — Tauri permissions for the window.
- `docs/screen.png` — Library screen capture.

`Cargo.lock` is committed to keep dependency versions consistent.
