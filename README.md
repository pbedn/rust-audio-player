# Audio Player

A small desktop audio player for Windows.

![Audio Player library screen](docs/screen.png)

## Use the player

Download `audio-player.exe` from the project's GitHub Releases and open it. It does not start music automatically. Add tracks with **Add tracks** or drag audio files into the window, then select a track or press **Play**. Search by track title or artist to filter the playlist; click a result or press **Enter** to play it.

The playlist, theme, accent colors, font, and text size are saved on this device. The font menu includes bundled DM Sans and Inter, plus six system fonts.

Use the shuffle button to randomize playback. The repeat button cycles through repeat off, repeat all, and repeat one. Both settings are remembered.

Choose **Add tracks** to import audio files or scan a folder. Create an empty playlist with the **+** beside Playlists, or choose **Save playlist** to save the current tracks under a name. Select a playlist in the sidebar to switch to it; playlists are saved automatically on this device.

## Requirements

- Windows 10 or 11.
- Microsoft Edge WebView2 Runtime. It is included with Windows 11 and is present on most current Windows 10 systems. If it is missing, install the [WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

The `.exe` includes the player and audio decoders for MP3, WAV, FLAC, Ogg Vorbis, and AAC in M4A/MP4 files. It does not need FFmpeg or a separate codec pack. WebView2 is provided by Windows or installed separately.

For source builds and release publishing, see the [developer guide](docs/README.md).
