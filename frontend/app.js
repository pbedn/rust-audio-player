const { invoke } = window.__TAURI__.core;
const root = document.getElementById("audio-player-directions");
const playerElement = root.querySelector("[data-player]");
const trackList = root.querySelector("[data-track-list]");
const playlistsList = root.querySelector("[data-playlists]");
const shuffleButton = root.querySelector('[data-action="shuffle"]');
const repeatButton = root.querySelector('[data-action="repeat"]');
const repeatOneIndicator = root.querySelector("[data-repeat-one]");
const emptyState = root.querySelector("[data-empty]");
const noSearchResults = root.querySelector("[data-no-search-results]");
const playlistSearch = root.querySelector("[data-playlist-search]");
const statusText = root.querySelector("[data-playlist-status]");
const themeChoice = document.getElementById("theme-choice");
const accentChoice = document.getElementById("accent-choice");
const fontChoice = document.getElementById("font-choice");
const fontSizeChoice = document.getElementById("font-size-choice");
const typographyToggle = root.querySelector("[data-typography-toggle]");
const typographyPanel = root.querySelector("[data-typography-panel]");
const playlistDialog = document.querySelector("[data-playlist-dialog]");
const playlistForm = document.querySelector("[data-playlist-form]");
const playlistNameInput = document.getElementById("playlist-name-input");
const addDialog = document.querySelector("[data-add-dialog]");
const confirmDialog = document.querySelector("[data-confirm-dialog]");
const fontStacks = {
  "Segoe UI": '"Segoe UI", Inter, system-ui, sans-serif',
  Arial: "Arial, sans-serif",
  Verdana: "Verdana, sans-serif",
  Tahoma: "Tahoma, sans-serif",
  Georgia: "Georgia, serif",
  Consolas: 'Consolas, "Courier New", monospace',
  "DM Sans": '"DM Sans", sans-serif',
  Inter: '"Inter", sans-serif',
};
let state = null;
let trackSignature = "";
let playlistsSignature = "";
let playlistDialogMode = "create";
let pendingConfirmation = null;

function formatTime(seconds) {
  if (!Number.isFinite(seconds)) return "--:--";
  const total = Math.max(0, Math.floor(seconds));
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
}

function trackCount(count) {
  return `${count} ${count === 1 ? "track" : "tracks"}`;
}

function searchMatches(playlist) {
  const query = playlistSearch.value.trim().toLocaleLowerCase();
  return playlist
    .map((track, index) => ({ track, index }))
    .filter(({ track }) => !query || track.title.toLocaleLowerCase().includes(query));
}

function makeTrackRow(track, index) {
  const row = document.createElement("li");
  row.className = "track-row";
  row.dataset.trackIndex = String(index);

  const select = document.createElement("button");
  select.className = "track-button";
  select.type = "button";
  select.dataset.trackSelect = "";
  select.setAttribute("aria-label", `Play ${track.title}`);

  const number = document.createElement("span");
  number.className = "track-index";
  number.textContent = String(index + 1).padStart(2, "0");

  const copy = document.createElement("span");
  copy.className = "track-copy";
  const title = document.createElement("span");
  title.className = "track-title";
  title.textContent = track.title;
  copy.append(title);

  const duration = document.createElement("span");
  duration.className = "track-time";
  duration.textContent = track.durationSecs == null ? "--:--" : formatTime(track.durationSecs);
  select.append(number, copy, duration);

  const remove = document.createElement("button");
  remove.className = "remove-track";
  remove.type = "button";
  remove.dataset.removeTrack = "";
  remove.setAttribute("aria-label", `Remove ${track.title}`);
  remove.title = "Remove from playlist";
  remove.textContent = "×";
  row.append(select, remove);
  return row;
}

function makePlaylistButton(playlist) {
  const item = document.createElement("div");
  item.className = "rail-playlist-item";
  const button = document.createElement("button");
  button.className = "rail-playlist";
  button.type = "button";
  button.dataset.playlistSelect = playlist.id;
  const name = document.createElement("span");
  name.className = "rail-playlist-name";
  name.textContent = playlist.name;
  const count = document.createElement("span");
  count.className = "rail-count";
  count.textContent = trackCount(playlist.trackCount);
  button.append(name, count);
  const remove = document.createElement("button");
  remove.className = "rail-playlist-delete";
  remove.type = "button";
  remove.dataset.playlistDelete = playlist.id;
  remove.setAttribute("aria-label", `Remove ${playlist.name}`);
  remove.title = "Remove playlist";
  remove.textContent = "×";
  item.append(button, remove);
  return item;
}

function openPlaylistDialog(mode) {
  playlistDialogMode = mode;
  playlistForm.reset();
  document.querySelector("[data-playlist-dialog-title]").textContent = mode === "save" ? "Save playlist" : "New playlist";
  document.querySelector("[data-playlist-submit]").textContent = mode === "save" ? "Save" : "Create";
  playlistDialog.showModal();
  playlistNameInput.focus();
}

function askConfirmation(title, message, confirmLabel, action) {
  document.querySelector("[data-confirm-title]").textContent = title;
  document.querySelector("[data-confirm-message]").textContent = message;
  document.querySelector("[data-confirm-accept]").textContent = confirmLabel;
  pendingConfirmation = action;
  confirmDialog.showModal();
}

function applyAppearance(snapshot) {
  root.dataset.theme = snapshot.darkTheme ? "dark" : "light";
  playerElement.style.setProperty("--player-accent", snapshot.accent);
  root.style.setProperty("--player-font-family", fontStacks[snapshot.fontFamily] ?? fontStacks["Segoe UI"]);
  root.style.setProperty("--player-font-scale", String(snapshot.fontSize / 13));
  playerElement.style.colorScheme = snapshot.darkTheme ? "dark" : "light";
  themeChoice.value = snapshot.darkTheme ? "dark" : "light";
  accentChoice.value = snapshot.accent;
  fontChoice.value = snapshot.fontFamily;
  fontSizeChoice.value = String(snapshot.fontSize);
}

function render(snapshot, updateAppearance = true) {
  state = snapshot;
  const count = trackCount(snapshot.playlist.length);
  root.querySelectorAll("[data-playlist-count]").forEach((node) => {
    node.textContent = count;
  });
  root.querySelector("[data-playlist-name]").textContent = snapshot.playlistName;
  const playlistsKey = JSON.stringify(snapshot.playlists.map(({ id, name, trackCount }) => [id, name, trackCount]));
  if (playlistsKey !== playlistsSignature) {
    playlistsList.replaceChildren(...snapshot.playlists.map(makePlaylistButton));
    playlistsSignature = playlistsKey;
  }
  playlistsList.querySelectorAll("[data-playlist-select]").forEach((button) => {
    button.setAttribute("aria-current", String(button.dataset.playlistSelect === snapshot.activePlaylistId));
  });
  emptyState.hidden = snapshot.playlist.length > 0;
  const matches = searchMatches(snapshot.playlist);
  noSearchResults.hidden = snapshot.playlist.length === 0 || matches.length > 0;
  root.querySelector("[data-clear-playlist]").disabled = snapshot.playlist.length === 0;
  statusText.textContent = snapshot.status;
  playerElement.dataset.playing = String(snapshot.playing);
  shuffleButton.classList.toggle("is-active", snapshot.shuffle);
  shuffleButton.setAttribute("aria-pressed", String(snapshot.shuffle));
  shuffleButton.setAttribute("aria-label", snapshot.shuffle ? "Shuffle on" : "Shuffle off");
  shuffleButton.title = snapshot.shuffle ? "Shuffle on" : "Shuffle off";
  const repeatLabels = { off: "Repeat off", all: "Repeat all", one: "Repeat one" };
  repeatButton.dataset.repeatMode = snapshot.repeatMode;
  repeatButton.classList.toggle("is-active", snapshot.repeatMode !== "off");
  repeatButton.setAttribute("aria-pressed", String(snapshot.repeatMode !== "off"));
  repeatButton.setAttribute("aria-label", repeatLabels[snapshot.repeatMode] ?? repeatLabels.off);
  repeatButton.title = repeatLabels[snapshot.repeatMode] ?? repeatLabels.off;
  repeatOneIndicator.hidden = snapshot.repeatMode !== "one";
  if (updateAppearance) applyAppearance(snapshot);

  const signature = JSON.stringify([
    matches.map(({ track }) => [track.path, track.title, track.durationSecs]),
    playlistSearch.value.trim().toLocaleLowerCase(),
  ]);
  if (signature !== trackSignature) {
    trackList.replaceChildren(...matches.map(({ track, index }) => makeTrackRow(track, index)));
    trackSignature = signature;
  }

  trackList.querySelectorAll(".track-row").forEach((row) => {
    const active = Number(row.dataset.trackIndex) === snapshot.currentIndex;
    row.classList.toggle("is-current", active);
    const select = row.querySelector("[data-track-select]");
    if (active) select.setAttribute("aria-current", "true");
    else select.removeAttribute("aria-current");
  });

  root.querySelector("[data-current-title]").textContent = snapshot.currentTitle ?? "Nothing playing";
  root.querySelector("[data-play-label]").textContent = snapshot.playing ? "Pause" : "Play";

  const seek = root.querySelector("[data-seek]");
  seek.max = String(snapshot.durationSecs ?? 1);
  seek.disabled = snapshot.durationSecs == null;
  if (document.activeElement !== seek) seek.value = String(snapshot.positionSecs ?? 0);
  root.querySelector("[data-elapsed]").textContent = formatTime(snapshot.positionSecs);
  root.querySelector("[data-duration]").textContent = snapshot.durationSecs == null ? "--:--" : formatTime(snapshot.durationSecs);
  const volume = root.querySelector("[data-volume]");
  if (document.activeElement !== volume) volume.value = String(Math.round(snapshot.volume * 100));
}

async function command(name, args) {
  try {
    const result = await invoke(name, args);
    if (result) render(result, name !== "get_snapshot");
  } catch (error) {
    statusText.textContent = String(error);
  }
}

document.addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (!button) return;
  if (button.matches("[data-typography-toggle]")) {
    const open = typographyPanel.hidden;
    typographyPanel.hidden = !open;
    button.setAttribute("aria-expanded", String(open));
  } else if (button.matches('[data-action="shuffle"]')) command("toggle_shuffle");
  else if (button.matches('[data-action="repeat"]')) command("cycle_repeat_mode");
  else if (button.matches("[data-create-playlist]")) {
    openPlaylistDialog("create");
  } else if (button.matches("[data-save-playlist]")) {
    openPlaylistDialog("save");
  } else if (button.matches("[data-playlist-select]")) {
    command("switch_playlist", { playlistId: button.dataset.playlistSelect });
  } else if (button.matches("[data-playlist-delete]")) {
    const playlist = (state?.playlists ?? []).find(({ id }) => id === button.dataset.playlistDelete);
    if (playlist) {
      askConfirmation("Remove playlist?", `“${playlist.name}” and its saved track list will be removed.`, "Remove", () => {
        command("delete_playlist", { playlistId: playlist.id });
      });
    }
  } else if (button.matches("[data-add-open]")) addDialog.showModal();
  else if (button.matches("[data-add-folder]")) {
    addDialog.close();
    command("open_audio_folder");
  }
  else if (button.matches("[data-cancel-playlist]")) playlistDialog.close();
  else if (button.matches("[data-add-files]")) {
    addDialog.close();
    command("open_audio_files");
  } else if (button.matches("[data-clear-playlist]")) {
    askConfirmation("Clear playlist?", `Remove all tracks from “${state?.playlistName ?? "this playlist"}”?`, "Clear playlist", () => {
      command("clear_playlist");
    });
  } else if (button.matches("[data-confirm-cancel]")) {
    pendingConfirmation = null;
    confirmDialog.close();
  } else if (button.matches("[data-confirm-accept]")) {
    const action = pendingConfirmation;
    pendingConfirmation = null;
    confirmDialog.close();
    action?.();
  }
  else if (button.matches("[data-remove-track]")) {
    const row = button.closest(".track-row");
    command("remove_track", { index: Number(row.dataset.trackIndex) });
  } else if (button.matches("[data-track-select]")) {
    const row = button.closest(".track-row");
    command("play_track", { index: Number(row.dataset.trackIndex) });
  } else if (button.matches('[data-action="toggle"]')) command("toggle_playback");
  else if (button.matches('[data-action="next"]')) command("next_track");
  else if (button.matches('[data-action="previous"]')) command("previous_track");
});

playlistForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const name = playlistNameInput.value.trim();
  if (!name) {
    playlistNameInput.focus();
    return;
  }
  playlistDialog.close();
  command(playlistDialogMode === "save" ? "save_playlist" : "create_playlist", { name });
});

root.querySelector("[data-seek]").addEventListener("change", (event) => {
  command("seek_to", { positionSecs: Number(event.currentTarget.value) });
});

root.querySelector("[data-volume]").addEventListener("change", (event) => {
  command("set_volume", { volume: Number(event.currentTarget.value) / 100 });
});

themeChoice.addEventListener("change", () => {
  command("set_theme", { darkTheme: themeChoice.value === "dark" });
});

accentChoice.addEventListener("change", () => {
  command("set_accent", { accent: accentChoice.value });
});

playlistSearch.addEventListener("input", () => {
  if (state) render(state, false);
});

playlistSearch.addEventListener("keydown", (event) => {
  if (event.key === "Enter") {
    const firstMatch = searchMatches(state?.playlist ?? [])[0];
    if (firstMatch) command("play_track", { index: firstMatch.index });
  }
});

fontChoice.addEventListener("change", () => {
  command("set_font_family", { fontFamily: fontChoice.value });
});

fontSizeChoice.addEventListener("change", () => {
  command("set_font_size", { fontSize: Number(fontSizeChoice.value) });
});

document.addEventListener("click", (event) => {
  if (event.target instanceof Element && !event.target.closest("[data-typography-panel], [data-typography-toggle]")) {
    typographyPanel.hidden = true;
    typographyToggle.setAttribute("aria-expanded", "false");
  }
});

document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && !typographyPanel.hidden) {
    typographyPanel.hidden = true;
    typographyToggle.setAttribute("aria-expanded", "false");
    typographyToggle.focus();
  }
});

async function initialize() {
  try {
    render(await invoke("get_snapshot"));
    const webview = window.__TAURI__.webview.getCurrentWebview();
    await webview.onDragDropEvent((event) => {
      if (event.payload.type === "enter" || event.payload.type === "over") {
        playerElement.classList.add("drop-active");
      } else if (event.payload.type === "leave") {
        playerElement.classList.remove("drop-active");
      } else if (event.payload.type === "drop") {
        playerElement.classList.remove("drop-active");
        command("add_dropped_files", { paths: event.payload.paths });
      }
    });
    window.setInterval(() => command("get_snapshot"), 350);
  } catch (error) {
    statusText.textContent = `Could not start the player: ${error}`;
  }
}

initialize();

