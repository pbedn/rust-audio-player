# Audio Player

A small, minimalistic, customizable Windows music player built with Tauri and Rust.

- Pick accent colors for light and dark themes; choose a font and text size.
- Play MP3, WAV, FLAC, Ogg Vorbis, and AAC in M4A/MP4 files. Add files or scan folders.
- Search and save named playlists; use shuffle and repeat controls.
- Works offline after WebView2 is installed. No accounts, ads, network requests, or telemetry.
- Settings and playlists are saved in `%APPDATA%\Mica\Media Player\data\playlist.json`.

![Audio Player library screen](docs/screen.png)

## Requirements

- Windows 10 or 11.
- Microsoft Edge WebView2 Runtime.
- No FFmpeg or separate codec pack required.

Microsoft Edge WebView2 Runtime is included with Windows 11 and is present on most current Windows 10 systems. If it is missing, install the [WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).
