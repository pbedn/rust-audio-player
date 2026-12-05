#![windows_subsystem = "windows"]

use std::{
    collections::HashSet,
    fs::{self, File},
    io::BufReader,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

use directories::ProjectDirs;
use rand::RngExt;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use serde::Serialize;
use tauri::{Manager, State};

const SUPPORTED_EXTENSIONS: &[&str] = &["mp3", "wav", "flac", "ogg", "m4a", "mp4"];
const DEFAULT_ACCENT: &str = "#bf5420";
const DEFAULT_FONT_FAMILY: &str = "Segoe UI";
const DEFAULT_FONT_SIZE: u8 = 13;
const FONT_FAMILIES: &[&str] = &[
    "Segoe UI", "Arial", "Verdana", "Tahoma", "Georgia", "Consolas", "DM Sans", "Inter",
];
const FONT_SIZES: &[u8] = &[11, 12, 13, 14, 15, 16, 18];

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum RepeatMode {
    Off,
    All,
    One,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedState {
    playlist: Vec<PathBuf>,
    volume: f32,
    accent_light: String,
    accent_dark: String,
    dark_theme: bool,
    font_family: String,
    font_size: u8,
    shuffle: bool,
    repeat_mode: RepeatMode,
}

impl SavedState {
    fn defaults() -> Self {
        Self {
            playlist: Vec::new(),
            volume: 0.8,
            accent_light: DEFAULT_ACCENT.to_owned(),
            accent_dark: DEFAULT_ACCENT.to_owned(),
            dark_theme: true,
            font_family: DEFAULT_FONT_FAMILY.to_owned(),
            font_size: DEFAULT_FONT_SIZE,
            shuffle: false,
            repeat_mode: RepeatMode::Off,
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TrackView {
    path: String,
    title: String,
    artist: String,
    duration_secs: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlaybackSnapshot {
    playlist: Vec<TrackView>,
    current_index: Option<usize>,
    playing: bool,
    position_secs: f64,
    duration_secs: Option<f64>,
    volume: f32,
    accent: String,
    dark_theme: bool,
    font_family: String,
    font_size: u8,
    shuffle: bool,
    repeat_mode: RepeatMode,
    status: String,
}

struct Track {
    path: PathBuf,
    duration: Option<Duration>,
}

struct PlayerState {
    playlist: Vec<Track>,
    current: Option<usize>,
    _sink: Option<MixerDeviceSink>,
    player: Option<Player>,
    volume: f32,
    accent_light: String,
    accent_dark: String,
    dark_theme: bool,
    font_family: String,
    font_size: u8,
    shuffle: bool,
    repeat_mode: RepeatMode,
    shuffle_played: HashSet<PathBuf>,
    playing: bool,
    position: Duration,
    duration: Option<Duration>,
    status: String,
}

struct AppState {
    inner: Mutex<PlayerState>,
}

impl PlayerState {
    fn new() -> Self {
        let saved = load_saved();
        let playlist: Vec<_> = saved
            .playlist
            .into_iter()
            .filter(|path| path.exists())
            .map(|path| Track {
                duration: read_duration(&path),
                path,
            })
            .collect();
        let mut state = Self {
            playlist,
            current: None,
            _sink: None,
            player: None,
            volume: saved.volume.clamp(0.0, 1.0),
            accent_light: if valid_hex_color(&saved.accent_light) {
                saved.accent_light
            } else {
                DEFAULT_ACCENT.to_owned()
            },
            accent_dark: if valid_hex_color(&saved.accent_dark) {
                saved.accent_dark
            } else {
                DEFAULT_ACCENT.to_owned()
            },
            dark_theme: saved.dark_theme,
            font_family: saved.font_family,
            font_size: saved.font_size,
            shuffle: saved.shuffle,
            repeat_mode: saved.repeat_mode,
            shuffle_played: HashSet::new(),
            playing: false,
            position: Duration::ZERO,
            duration: None,
            status: "Choose a track to start playing".into(),
        };

        match DeviceSinkBuilder::open_default_sink() {
            Ok(sink) => {
                state.player = Some(Player::connect_new(&sink.mixer()));
                state._sink = Some(sink);
                if !state.playlist.is_empty() {
                    state.status = format!("Playlist restored · {} tracks", state.playlist.len());
                }
            }
            Err(error) => state.status = format!("Audio output unavailable: {error}"),
        }
        state
    }

    fn snapshot(&mut self) -> PlaybackSnapshot {
        let ended = if let Some(player) = &self.player {
            self.position = player.get_pos();
            self.playing && player.empty() && self.current.is_some() && !self.playlist.is_empty()
        } else {
            false
        };
        if ended {
            if self.repeat_mode == RepeatMode::One {
                if let Some(current) = self.current {
                    self.play_track(current);
                }
            } else if let Some(next) = self.next_index(true) {
                self.play_track(next);
            } else {
                self.playing = false;
                self.status = "Finished playlist".into();
            }
        }

        PlaybackSnapshot {
            playlist: self
                .playlist
                .iter()
                .map(|track| TrackView {
                    path: track.path.to_string_lossy().into_owned(),
                    title: display_name(&track.path),
                    artist: "Local file".into(),
                    duration_secs: track.duration.map(|duration| duration.as_secs_f64()),
                })
                .collect(),
            current_index: self.current,
            playing: self.playing,
            position_secs: self.position.as_secs_f64(),
            duration_secs: self.duration.map(|duration| duration.as_secs_f64()),
            volume: self.volume,
            accent: self.active_accent().to_owned(),
            dark_theme: self.dark_theme,
            font_family: self.font_family.clone(),
            font_size: self.font_size,
            shuffle: self.shuffle,
            repeat_mode: self.repeat_mode,
            status: self.status.clone(),
        }
    }

    fn next_index(&mut self, automatic: bool) -> Option<usize> {
        let playlist_len = self.playlist.len();
        if playlist_len == 0 {
            return None;
        }
        if automatic && self.repeat_mode == RepeatMode::One {
            return self.current;
        }

        if self.shuffle {
            let mut candidates: Vec<_> = self
                .playlist
                .iter()
                .enumerate()
                .filter(|(_, track)| !self.shuffle_played.contains(&track.path))
                .map(|(index, _)| index)
                .collect();
            if candidates.is_empty() {
                if automatic && self.repeat_mode != RepeatMode::All {
                    return None;
                }
                self.shuffle_played.clear();
                if let Some(current) = self.current.and_then(|index| self.playlist.get(index)) {
                    self.shuffle_played.insert(current.path.clone());
                }
                candidates = self
                    .playlist
                    .iter()
                    .enumerate()
                    .filter(|(_, track)| !self.shuffle_played.contains(&track.path))
                    .map(|(index, _)| index)
                    .collect();
            }
            if candidates.is_empty() {
                return self.current;
            }
            let selected = rand::rng().random_range(0..candidates.len());
            return Some(candidates[selected]);
        }

        match self.current {
            Some(index) if index + 1 < playlist_len => Some(index + 1),
            Some(_) if !automatic || self.repeat_mode == RepeatMode::All => Some(0),
            Some(_) => None,
            None => Some(0),
        }
    }

    fn active_accent(&self) -> &str {
        if self.dark_theme {
            &self.accent_dark
        } else {
            &self.accent_light
        }
    }

    fn play_track(&mut self, index: usize) {
        let Some(path) = self.playlist.get(index).map(|track| track.path.clone()) else {
            return;
        };
        if self.shuffle {
            self.shuffle_played.insert(path.clone());
        }
        let Some(player) = self.player.as_ref() else {
            self.status = "Audio output is unavailable".into();
            return;
        };
        player.clear();
        match File::open(&path)
            .map(BufReader::new)
            .map_err(|error| error.to_string())
            .and_then(|file| Decoder::try_from(file).map_err(|error| error.to_string()))
        {
            Ok(source) => {
                self.duration = source.total_duration();
                if let Some(track) = self.playlist.get_mut(index) {
                    track.duration = self.duration;
                }
                player.append(source);
                player.set_volume(self.volume);
                player.play();
                self.current = Some(index);
                self.position = Duration::ZERO;
                self.playing = true;
                self.status = format!("Playing · {}", display_name(&path));
            }
            Err(error) => {
                self.current = Some(index);
                self.duration = None;
                self.position = Duration::ZERO;
                self.playing = false;
                self.status = format!("Could not play {}: {error}", display_name(&path));
            }
        }
    }

    fn add_paths(&mut self, paths: Vec<PathBuf>) {
        let mut added = 0;
        for path in paths {
            if is_supported(&path)
                && path.exists()
                && !self.playlist.iter().any(|track| track.path == path)
            {
                self.playlist.push(Track {
                    duration: read_duration(&path),
                    path,
                });
                added += 1;
            }
        }
        self.status = if added > 0 {
            format!("Added {added} tracks · select a track to play")
        } else {
            "No new supported audio files were added".into()
        };
    }

    fn saved_state(&self) -> SavedState {
        SavedState {
            playlist: self
                .playlist
                .iter()
                .map(|track| track.path.clone())
                .collect(),
            volume: self.volume,
            accent_light: self.accent_light.clone(),
            accent_dark: self.accent_dark.clone(),
            dark_theme: self.dark_theme,
            font_family: self.font_family.clone(),
            font_size: self.font_size,
            shuffle: self.shuffle,
            repeat_mode: self.repeat_mode,
        }
    }
}

#[tauri::command]
fn get_snapshot(state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    Ok(inner.snapshot())
}

#[tauri::command]
fn open_audio_files(state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    if let Some(files) = rfd::FileDialog::new()
        .add_filter("Audio files", SUPPORTED_EXTENSIONS)
        .pick_files()
    {
        let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
        inner.add_paths(files);
        persist(&inner)?;
        Ok(inner.snapshot())
    } else {
        let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
        Ok(inner.snapshot())
    }
}

#[tauri::command]
fn add_dropped_files(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    inner.add_paths(paths.into_iter().map(PathBuf::from).collect());
    persist(&inner)?;
    Ok(inner.snapshot())
}

#[tauri::command]
fn play_track(state: State<'_, AppState>, index: usize) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    inner.play_track(index);
    Ok(inner.snapshot())
}

#[tauri::command]
fn toggle_playback(state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    if inner.current.is_none() {
        if !inner.playlist.is_empty() {
            let first = inner.next_index(false).unwrap_or(0);
            inner.play_track(first);
        }
    } else if let Some(player) = &inner.player {
        if player.is_paused() {
            player.play();
            inner.playing = true;
            inner.status = inner
                .current
                .and_then(|index| inner.playlist.get(index))
                .map(|track| format!("Playing · {}", display_name(&track.path)))
                .unwrap_or_else(|| "Playing".into());
        } else {
            player.pause();
            inner.playing = false;
            inner.status = "Paused".into();
        }
    }
    Ok(inner.snapshot())
}

#[tauri::command]
fn next_track(state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    if let Some(next) = inner.next_index(false) {
        inner.play_track(next);
    }
    Ok(inner.snapshot())
}

#[tauri::command]
fn previous_track(state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    if !inner.playlist.is_empty() {
        let previous = inner.current.map_or(0, |index| {
            if index == 0 {
                inner.playlist.len() - 1
            } else {
                index - 1
            }
        });
        inner.play_track(previous);
    }
    Ok(inner.snapshot())
}

#[tauri::command]
fn seek_to(state: State<'_, AppState>, position_secs: f64) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    if position_secs.is_finite() && position_secs >= 0.0 {
        if let Some(player) = &inner.player {
            let target = Duration::from_secs_f64(position_secs);
            match player.try_seek(target) {
                Ok(()) => {
                    inner.position = target;
                }
                Err(error) => inner.status = format!("This file cannot seek: {error}"),
            }
        }
    }
    Ok(inner.snapshot())
}

#[tauri::command]
fn set_volume(state: State<'_, AppState>, volume: f32) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    inner.volume = volume.clamp(0.0, 1.0);
    if let Some(player) = &inner.player {
        player.set_volume(inner.volume);
    }
    persist(&inner)?;
    Ok(inner.snapshot())
}

#[tauri::command]
fn remove_track(state: State<'_, AppState>, index: usize) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    if index < inner.playlist.len() {
        let removed_path = inner.playlist[index].path.clone();
        inner.playlist.remove(index);
        inner.shuffle_played.remove(&removed_path);
        match inner.current {
            Some(current) if current == index => {
                if let Some(player) = &inner.player {
                    player.clear();
                }
                inner.current = None;
                inner.duration = None;
                inner.position = Duration::ZERO;
                inner.playing = false;
                inner.status = "Track removed".into();
            }
            Some(current) if current > index => inner.current = Some(current - 1),
            _ => {}
        }
        persist(&inner)?;
    }
    Ok(inner.snapshot())
}

#[tauri::command]
fn clear_playlist(state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    if let Some(player) = &inner.player {
        player.clear();
    }
    inner.playlist.clear();
    inner.shuffle_played.clear();
    inner.current = None;
    inner.duration = None;
    inner.position = Duration::ZERO;
    inner.playing = false;
    inner.status = "Playlist cleared".into();
    persist(&inner)?;
    Ok(inner.snapshot())
}

#[tauri::command]
fn toggle_shuffle(state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    inner.shuffle = !inner.shuffle;
    inner.shuffle_played.clear();
    if inner.shuffle {
        let current_path = inner
            .current
            .and_then(|index| inner.playlist.get(index))
            .map(|track| track.path.clone());
        if let Some(path) = current_path {
            inner.shuffle_played.insert(path);
        }
    }
    persist(&inner)?;
    Ok(inner.snapshot())
}

#[tauri::command]
fn cycle_repeat_mode(state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    inner.repeat_mode = match inner.repeat_mode {
        RepeatMode::Off => RepeatMode::All,
        RepeatMode::All => RepeatMode::One,
        RepeatMode::One => RepeatMode::Off,
    };
    persist(&inner)?;
    Ok(inner.snapshot())
}

#[tauri::command]
fn set_accent(state: State<'_, AppState>, accent: String) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    if valid_hex_color(&accent) {
        if inner.dark_theme {
            inner.accent_dark = accent;
        } else {
            inner.accent_light = accent;
        }
    }
    persist(&inner)?;
    Ok(inner.snapshot())
}

#[tauri::command]
fn set_theme(state: State<'_, AppState>, dark_theme: bool) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    inner.dark_theme = dark_theme;
    persist(&inner)?;
    Ok(inner.snapshot())
}

#[tauri::command]
fn set_font_family(
    state: State<'_, AppState>,
    font_family: String,
) -> Result<PlaybackSnapshot, String> {
    if !FONT_FAMILIES.contains(&font_family.as_str()) {
        return Err("Unsupported font family".into());
    }
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    inner.font_family = font_family;
    persist(&inner)?;
    Ok(inner.snapshot())
}

#[tauri::command]
fn set_font_size(state: State<'_, AppState>, font_size: u8) -> Result<PlaybackSnapshot, String> {
    if !FONT_SIZES.contains(&font_size) {
        return Err("Unsupported font size".into());
    }
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    inner.font_size = font_size;
    persist(&inner)?;
    Ok(inner.snapshot())
}

fn load_saved() -> SavedState {
    let Some(path) = state_path() else {
        return SavedState::defaults();
    };
    let Some(value) = fs::read(path)
        .ok()
        .and_then(|contents| serde_json::from_slice::<serde_json::Value>(&contents).ok())
    else {
        return SavedState::defaults();
    };

    let playlist = value
        .get("playlist")
        .cloned()
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default();
    let volume = value
        .get("volume")
        .and_then(serde_json::Value::as_f64)
        .map(|volume| volume as f32)
        .unwrap_or(0.8)
        .clamp(0.0, 1.0);
    let legacy_accent = read_accent(value.get("accent"));
    let accent_light = read_accent(value.get("accentLight"))
        .or_else(|| legacy_accent.clone())
        .unwrap_or_else(|| DEFAULT_ACCENT.to_owned());
    let accent_dark = read_accent(value.get("accentDark"))
        .or(legacy_accent)
        .unwrap_or_else(|| DEFAULT_ACCENT.to_owned());
    let dark_theme = value
        .get("darkTheme")
        .or_else(|| value.get("dark_theme"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true);
    let font_family = value
        .get("fontFamily")
        .and_then(serde_json::Value::as_str)
        .filter(|family| FONT_FAMILIES.contains(family))
        .unwrap_or(DEFAULT_FONT_FAMILY)
        .to_owned();
    let font_size = value
        .get("fontSize")
        .and_then(serde_json::Value::as_u64)
        .and_then(|size| u8::try_from(size).ok())
        .filter(|size| FONT_SIZES.contains(size))
        .unwrap_or(DEFAULT_FONT_SIZE);
    let shuffle = value
        .get("shuffle")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let repeat_mode = match value.get("repeatMode").and_then(serde_json::Value::as_str) {
        Some("all") => RepeatMode::All,
        Some("one") => RepeatMode::One,
        _ => RepeatMode::Off,
    };

    SavedState {
        playlist,
        volume,
        accent_light,
        accent_dark,
        dark_theme,
        font_family,
        font_size,
        shuffle,
        repeat_mode,
    }
}

fn read_accent(value: Option<&serde_json::Value>) -> Option<String> {
    match value? {
        serde_json::Value::String(accent) if valid_hex_color(accent) => Some(accent.clone()),
        serde_json::Value::Array(channels) if channels.len() >= 3 => {
            let rgb: Vec<u8> = channels
                .iter()
                .take(3)
                .filter_map(|channel| channel.as_u64().and_then(|value| u8::try_from(value).ok()))
                .collect();
            (rgb.len() == 3).then(|| format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]))
        }
        _ => None,
    }
}

fn persist(state: &PlayerState) -> Result<(), String> {
    let Some(path) = state_path() else {
        return Err("Could not find the application data directory".into());
    };
    let directory = path
        .parent()
        .ok_or_else(|| "Invalid application data path".to_owned())?;
    fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    let bytes =
        serde_json::to_vec_pretty(&state.saved_state()).map_err(|error| error.to_string())?;
    fs::write(path, bytes).map_err(|error| error.to_string())
}

fn state_path() -> Option<PathBuf> {
    ProjectDirs::from("com", "Mica", "Media Player")
        .map(|dirs| dirs.data_dir().join("playlist.json"))
}

fn read_duration(path: &Path) -> Option<Duration> {
    let file = File::open(path).ok()?;
    Decoder::try_from(BufReader::new(file))
        .ok()?
        .total_duration()
}

fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            SUPPORTED_EXTENSIONS
                .iter()
                .any(|supported| extension.eq_ignore_ascii_case(supported))
        })
}

fn display_name(path: &Path) -> String {
    path.file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("Unknown track")
        .replace('_', " ")
        .replace(" - ", "  —  ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn valid_hex_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            app.manage(AppState {
                inner: Mutex::new(PlayerState::new()),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            open_audio_files,
            add_dropped_files,
            play_track,
            toggle_playback,
            next_track,
            previous_track,
            seek_to,
            set_volume,
            remove_track,
            clear_playlist,
            set_accent,
            set_theme,
            set_font_family,
            set_font_size,
            toggle_shuffle,
            cycle_repeat_mode
        ])
        .run(tauri::generate_context!())
        .expect("error while running Audio Player");
}
