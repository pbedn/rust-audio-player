# Audio Player

A small, minimalistic, customizable Windows music player built with Tauri and Rust.

- Pick accent colors for light and dark themes; choose a font and text size.
- Play MP3, WAV, FLAC, Ogg Vorbis, and AAC in M4A/MP4 files. Add files or scan folders.
- Search and save named playlists; use shuffle and repeat controls.
- Works offline after WebView2 is installed. No accounts, ads, network requests, or telemetry.
- Settings and playlists are saved in `%APPDATA%\Mica\Media Player\data\playlist.json`.

## Requirements

- Windows 10 or 11.
- Microsoft Edge WebView2 Runtime.
- No FFmpeg or separate codec pack required.
