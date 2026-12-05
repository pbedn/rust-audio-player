#![windows_subsystem = "windows"]

use std::{
    collections::HashSet,
    fs::{self, File},
    io::BufReader,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use directories::BaseDirs;
use rand::RngExt;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};

const SUPPORTED_EXTENSIONS: &[&str] = &["mp3", "wav", "flac", "ogg", "m4a", "mp4"];
const DEFAULT_ACCENT: &str = "#bf5420";
const DEFAULT_FONT_FAMILY: &str = "Segoe UI";
const DEFAULT_FONT_SIZE: u8 = 13;
const FONT_FAMILIES: &[&str] = &[
    "Segoe UI", "Arial", "Verdana", "Tahoma", "Georgia", "Consolas", "DM Sans", "Inter",
];
const FONT_SIZES: &[u8] = &[11, 12, 13, 14, 15, 16, 18];

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum RepeatMode {
    Off,
    All,
    One,
}

struct SavedState {
    playlist: Vec<PathBuf>,
    playlists: Vec<SavedPlaylist>,
    active_playlist_id: String,
    last_played_track: Option<PathBuf>,
    volume: f32,
    accent_light: String,
    accent_dark: String,
    dark_theme: bool,
    font_family: String,
    font_size: u8,
    shuffle: bool,
    repeat_mode: RepeatMode,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct SettingsFile {
    volume: f32,
    accent_light: String,
    accent_dark: String,
    dark_theme: bool,
    font_family: String,
    font_size: u8,
    shuffle: bool,
    repeat_mode: RepeatMode,
}

impl Default for SettingsFile {
    fn default() -> Self {
        Self {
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

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct PlaylistFile {
    playlist: Vec<PathBuf>,
    playlists: Vec<SavedPlaylist>,
    active_playlist_id: String,
    last_played_track: Option<PathBuf>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedPlaylist {
    id: String,
    name: String,
    tracks: Vec<PathBuf>,
}

impl SavedState {
    fn defaults() -> Self {
        Self {
            playlist: Vec::new(),
            playlists: vec![SavedPlaylist {
                id: "default".into(),
                name: "Saved playlist".into(),
                tracks: Vec::new(),
            }],
            active_playlist_id: "default".into(),
            last_played_track: None,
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
    duration_secs: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlaylistView {
    id: String,
    name: String,
    track_count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlaybackSnapshot {
    playlist: Vec<TrackView>,
    playlists: Vec<PlaylistView>,
    active_playlist_id: String,
    playlist_name: String,
    current_index: Option<usize>,
    current_title: Option<String>,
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
    playlists: Vec<SavedPlaylist>,
    active_playlist_id: String,
    current: Option<PathBuf>,
    last_played_track: Option<PathBuf>,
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
        let mut saved = load_saved();
        if saved.playlists.is_empty() {
            saved.playlists.push(SavedPlaylist {
                id: "default".into(),
                name: "Saved playlist".into(),
                tracks: saved.playlist.clone(),
            });
        }
        let active_index = saved
            .playlists
            .iter()
            .position(|playlist| playlist.id == saved.active_playlist_id)
            .unwrap_or(0);
        let active_playlist_id = saved.playlists[active_index].id.clone();
        let playlist: Vec<_> = saved.playlists[active_index]
            .tracks
            .iter()
            .cloned()
            .into_iter()
            .filter(|path| path.exists())
            .map(|path| Track {
                duration: read_duration(&path),
                path,
            })
            .collect();
        let last_played_track = saved.last_played_track.filter(|path| path.exists());
        let current = if playlist.is_empty() {
            None
        } else {
            last_played_track.clone()
        };
        let duration = current.as_ref().and_then(|current| {
            playlist
                .iter()
                .find(|track| &track.path == current)
                .and_then(|track| track.duration)
                .or_else(|| read_duration(current))
        });
        let mut state = Self {
            playlist,
            playlists: saved.playlists,
            active_playlist_id,
            current,
            last_played_track,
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
            duration,
            status: String::new(),
        };

        match DeviceSinkBuilder::open_default_sink() {
            Ok(sink) => {
                state.player = Some(Player::connect_new(&sink.mixer()));
                state._sink = Some(sink);
            }
            Err(error) => state.status = format!("Audio output unavailable: {error}"),
        }
        state
    }

    fn snapshot(&mut self) -> PlaybackSnapshot {
        let ended = if let Some(player) = &self.player {
            self.position = player.get_pos();
            self.playing && player.empty() && self.current.is_some()
        } else {
            false
        };
        if ended {
            let previous_track = self.last_played_track.clone();
            if self.repeat_mode == RepeatMode::One {
                if let Some(current) = self.current.clone() {
                    self.play_path(current);
                }
            } else if let Some(next) = self.next_index(true) {
                self.play_track(next);
            } else {
                self.playing = false;
                self.status = "Finished playlist".into();
            }
            if self.last_played_track != previous_track {
                let _ = persist(self);
            }
        }

        PlaybackSnapshot {
            playlist: self
                .playlist
                .iter()
                .map(|track| TrackView {
                    path: track.path.to_string_lossy().into_owned(),
                    title: display_name(&track.path),
                    duration_secs: track.duration.map(|duration| duration.as_secs_f64()),
                })
                .collect(),
            playlists: self
                .playlists
                .iter()
                .map(|playlist| PlaylistView {
                    id: playlist.id.clone(),
                    name: playlist.name.clone(),
                    track_count: if playlist.id == self.active_playlist_id {
                        self.playlist.len()
                    } else {
                        playlist.tracks.len()
                    },
                })
                .collect(),
            active_playlist_id: self.active_playlist_id.clone(),
            playlist_name: self
                .playlists
                .iter()
                .find(|playlist| playlist.id == self.active_playlist_id)
                .map(|playlist| playlist.name.clone())
                .unwrap_or_else(|| "Saved playlist".into()),
            current_index: self.current.as_ref().and_then(|current| {
                self.playlist
                    .iter()
                    .position(|track| &track.path == current)
            }),
            current_title: self.current.as_ref().map(|path| display_name(path)),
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
        let current_index = self.current.as_ref().and_then(|current| {
            self.playlist
                .iter()
                .position(|track| &track.path == current)
        });
        if automatic && self.repeat_mode == RepeatMode::One {
            return current_index;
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
                if let Some(current) = &self.current {
                    self.shuffle_played.insert(current.clone());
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
                return current_index;
            }
            let selected = rand::rng().random_range(0..candidates.len());
            return Some(candidates[selected]);
        }

        match current_index {
            Some(index) if index + 1 < playlist_len => Some(index + 1),
            Some(_) if !automatic || self.repeat_mode == RepeatMode::All => Some(0),
            Some(_) => None,
            None => Some(0),
        }
    }

    fn reset_shuffle_cycle(&mut self) {
        self.shuffle_played.clear();
        if self.shuffle {
            if let Some(current) = &self.current {
                self.shuffle_played.insert(current.clone());
            }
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
        self.play_path(path);
    }

    fn play_path(&mut self, path: PathBuf) {
        self.current = Some(path.clone());
        self.last_played_track = Some(path.clone());
        self.duration = None;
        self.position = Duration::ZERO;
        self.playing = false;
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
                if let Some(track) = self.playlist.iter_mut().find(|track| track.path == path) {
                    track.duration = self.duration;
                }
                player.append(source);
                player.set_volume(self.volume);
                player.play();
                self.current = Some(path.clone());
                self.position = Duration::ZERO;
                self.playing = true;
                self.status.clear();
            }
            Err(error) => {
                self.current = Some(path.clone());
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
        let playlist: Vec<_> = self
            .playlist
            .iter()
            .map(|track| track.path.clone())
            .collect();
        let mut playlists = self.playlists.clone();
        if let Some(active) = playlists
            .iter_mut()
            .find(|playlist| playlist.id == self.active_playlist_id)
        {
            active.tracks = playlist.clone();
        }
        SavedState {
            playlist,
            playlists,
            active_playlist_id: self.active_playlist_id.clone(),
            last_played_track: self.last_played_track.clone(),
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
fn open_audio_folder(state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
        let mut files = Vec::new();
        collect_audio_files(&folder, &mut files).map_err(|error| error.to_string())?;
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
fn save_playlist(state: State<'_, AppState>, name: String) -> Result<PlaybackSnapshot, String> {
    let name = validate_playlist_name(name)?;
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    if inner.playlists.iter().any(|playlist| {
        playlist.id != inner.active_playlist_id && playlist.name.eq_ignore_ascii_case(&name)
    }) {
        return Err("A playlist with that name already exists".into());
    }
    let active_name = inner
        .playlists
        .iter()
        .find(|playlist| playlist.id == inner.active_playlist_id)
        .map(|playlist| playlist.name.clone());
    if active_name.as_deref() != Some(&name) {
        let id = new_playlist_id();
        let tracks = inner
            .playlist
            .iter()
            .map(|track| track.path.clone())
            .collect();
        inner.playlists.push(SavedPlaylist {
            id: id.clone(),
            name,
            tracks,
        });
        inner.active_playlist_id = id;
    }
    persist(&inner)?;
    Ok(inner.snapshot())
}

#[tauri::command]
fn create_playlist(state: State<'_, AppState>, name: String) -> Result<PlaybackSnapshot, String> {
    let name = validate_playlist_name(name)?;
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    if inner
        .playlists
        .iter()
        .any(|playlist| playlist.name.eq_ignore_ascii_case(&name))
    {
        return Err("A playlist with that name already exists".into());
    }
    let id = new_playlist_id();
    let active_id = inner.active_playlist_id.clone();
    let current_tracks = inner
        .playlist
        .iter()
        .map(|track| track.path.clone())
        .collect();
    if let Some(active) = inner
        .playlists
        .iter_mut()
        .find(|playlist| playlist.id == active_id)
    {
        active.tracks = current_tracks;
    }
    inner.playlists.push(SavedPlaylist {
        id: id.clone(),
        name,
        tracks: Vec::new(),
    });
    inner.active_playlist_id = id;
    inner.playlist.clear();
    inner.reset_shuffle_cycle();
    inner.status.clear();
    persist(&inner)?;
    Ok(inner.snapshot())
}

#[tauri::command]
fn switch_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    if playlist_id == inner.active_playlist_id {
        return Ok(inner.snapshot());
    }
    let paths = inner
        .playlists
        .iter()
        .find(|playlist| playlist.id == playlist_id)
        .ok_or_else(|| "Playlist not found".to_owned())?
        .tracks
        .clone();
    let active_id = inner.active_playlist_id.clone();
    let current_tracks = inner
        .playlist
        .iter()
        .map(|track| track.path.clone())
        .collect();
    if let Some(active) = inner
        .playlists
        .iter_mut()
        .find(|playlist| playlist.id == active_id)
    {
        active.tracks = current_tracks;
    }
    inner.active_playlist_id = playlist_id;
    inner.playlist = paths
        .into_iter()
        .filter(|path| path.exists())
        .map(|path| Track {
            duration: read_duration(&path),
            path,
        })
        .collect();
    inner.reset_shuffle_cycle();
    inner.status.clear();
    persist(&inner)?;
    Ok(inner.snapshot())
}

#[tauri::command]
fn delete_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    let removed_index = inner
        .playlists
        .iter()
        .position(|playlist| playlist.id == playlist_id)
        .ok_or_else(|| "Playlist not found".to_owned())?;
    let deleting_active = inner.active_playlist_id == playlist_id;
    inner.playlists.remove(removed_index);
    if inner.playlists.is_empty() {
        inner.playlists.push(SavedPlaylist {
            id: "default".into(),
            name: "Saved playlist".into(),
            tracks: Vec::new(),
        });
    }
    if deleting_active {
        let next_index = removed_index.min(inner.playlists.len() - 1);
        let next_playlist = &inner.playlists[next_index];
        let next_id = next_playlist.id.clone();
        let next_paths = next_playlist.tracks.clone();
        inner.active_playlist_id = next_id;
        inner.playlist = next_paths
            .iter()
            .filter(|path| path.exists())
            .map(|path| Track {
                duration: read_duration(path),
                path: path.clone(),
            })
            .collect();
        inner.reset_shuffle_cycle();
        inner.status.clear();
    }
    persist(&inner)?;
    Ok(inner.snapshot())
}

fn validate_playlist_name(name: String) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Playlist name cannot be empty".into());
    }
    if name.chars().count() > 60 {
        return Err("Playlist name must be 60 characters or fewer".into());
    }
    Ok(name.to_owned())
}

fn new_playlist_id() -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("playlist-{timestamp}")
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
    persist(&inner)?;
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
        if player.empty() {
            if let Some(current) = inner.current.clone() {
                inner.play_path(current);
            }
        } else if player.is_paused() {
            player.play();
            inner.playing = true;
            inner.status.clear();
        } else {
            player.pause();
            inner.playing = false;
            inner.status = "Paused".into();
        }
    }
    persist(&inner)?;
    Ok(inner.snapshot())
}

#[tauri::command]
fn next_track(state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    if let Some(next) = inner.next_index(false) {
        inner.play_track(next);
    }
    persist(&inner)?;
    Ok(inner.snapshot())
}

#[tauri::command]
fn previous_track(state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    if !inner.playlist.is_empty() {
        let current_index = inner.current.as_ref().and_then(|current| {
            inner
                .playlist
                .iter()
                .position(|track| &track.path == current)
        });
        let previous = current_index.map_or(inner.playlist.len() - 1, |index| {
            if index == 0 {
                inner.playlist.len() - 1
            } else {
                index - 1
            }
        });
        inner.play_track(previous);
    }
    persist(&inner)?;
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
        persist(&inner)?;
    }
    Ok(inner.snapshot())
}

#[tauri::command]
fn clear_playlist(state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    inner.playlist.clear();
    inner.reset_shuffle_cycle();
    inner.status.clear();
    persist(&inner)?;
    Ok(inner.snapshot())
}

#[tauri::command]
fn toggle_shuffle(state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    let mut inner = state.inner.lock().map_err(|error| error.to_string())?;
    inner.shuffle = !inner.shuffle;
    inner.shuffle_played.clear();
    if inner.shuffle {
        if let Some(path) = inner.current.clone() {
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
    let Some(directory) = app_data_dir() else {
        return SavedState::defaults();
    };
    let settings_path = directory.join("settings.toml");
    let playlists_path = directory.join("playlists.json");
    let mut saved = SavedState::defaults();

    if let Ok(contents) = fs::read_to_string(&settings_path) {
        if let Ok(settings) = toml::from_str::<SettingsFile>(&contents) {
            saved.volume = settings.volume;
            saved.accent_light = settings.accent_light;
            saved.accent_dark = settings.accent_dark;
            saved.dark_theme = settings.dark_theme;
            saved.font_family = settings.font_family;
            saved.font_size = settings.font_size;
            saved.shuffle = settings.shuffle;
            saved.repeat_mode = settings.repeat_mode;
        }
    }
    if let Ok(contents) = fs::read(&playlists_path) {
        if let Ok(playlists) = serde_json::from_slice::<PlaylistFile>(&contents) {
            saved.playlist = playlists.playlist;
            saved.playlists = playlists.playlists;
            saved.active_playlist_id = playlists.active_playlist_id;
            saved.last_played_track = playlists.last_played_track;
        }
    }

    saved.volume = if saved.volume.is_finite() {
        saved.volume.clamp(0.0, 1.0)
    } else {
        0.8
    };
    if !valid_hex_color(&saved.accent_light) {
        saved.accent_light = DEFAULT_ACCENT.to_owned();
    }
    if !valid_hex_color(&saved.accent_dark) {
        saved.accent_dark = DEFAULT_ACCENT.to_owned();
    }
    if !FONT_FAMILIES.contains(&saved.font_family.as_str()) {
        saved.font_family = DEFAULT_FONT_FAMILY.to_owned();
    }
    if !FONT_SIZES.contains(&saved.font_size) {
        saved.font_size = DEFAULT_FONT_SIZE;
    }

    saved
}

fn persist(state: &PlayerState) -> Result<(), String> {
    persist_saved_state(&state.saved_state())
}

fn persist_saved_state(state: &SavedState) -> Result<(), String> {
    let Some(directory) = app_data_dir() else {
        return Err("Could not find the application data directory".into());
    };
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let settings = SettingsFile {
        volume: state.volume,
        accent_light: state.accent_light.clone(),
        accent_dark: state.accent_dark.clone(),
        dark_theme: state.dark_theme,
        font_family: state.font_family.clone(),
        font_size: state.font_size,
        shuffle: state.shuffle,
        repeat_mode: state.repeat_mode,
    };
    let playlists = PlaylistFile {
        playlist: state.playlist.clone(),
        playlists: state.playlists.clone(),
        active_playlist_id: state.active_playlist_id.clone(),
        last_played_track: state.last_played_track.clone(),
    };
    let settings_text = toml::to_string_pretty(&settings).map_err(|error| error.to_string())?;
    let playlist_bytes =
        serde_json::to_vec_pretty(&playlists).map_err(|error| error.to_string())?;
    fs::write(directory.join("settings.toml"), settings_text).map_err(|error| error.to_string())?;
    fs::write(directory.join("playlists.json"), playlist_bytes).map_err(|error| error.to_string())
}

fn app_data_dir() -> Option<PathBuf> {
    BaseDirs::new().map(|dirs| dirs.data_dir().join("Rust Audio Player"))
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

fn collect_audio_files(folder: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries = fs::read_dir(folder)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            collect_audio_files(&path, files)?;
        } else if file_type.is_file() && is_supported(&path) {
            files.push(path);
        }
    }
    Ok(())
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
            open_audio_folder,
            add_dropped_files,
            save_playlist,
            create_playlist,
            switch_playlist,
            delete_playlist,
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
