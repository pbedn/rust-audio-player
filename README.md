# Audio Player

A small, minimalistic, customizable Windows music player built with Tauri and Rust.

- Pick accent colors for light and dark themes; choose a font and text size.
- Play MP3, WAV, FLAC, Ogg Vorbis, and AAC in M4A/MP4 files. Add files or scan folders.
- Search and save named playlists; use shuffle and repeat controls.
- Remembers the last selected track and restores it paused on startup.
- Works offline after WebView2 is installed. No accounts, ads, network requests, or telemetry.
- Fonts, colors, and other settings are in `%APPDATA%\Rust Audio Player\settings.toml`; playlists are kept separately in `playlists.json` in the same folder.

![Audio Player library screen](docs/screen.png)

## Requirements

- Windows 10 or 11.
- Microsoft Edge WebView2 Runtime.
- No FFmpeg or separate codec pack required.

Microsoft Edge WebView2 Runtime is included with Windows 11 and is present on most current Windows 10 systems. If it is missing, install the [WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).
