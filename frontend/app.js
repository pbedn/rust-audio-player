const { invoke } = window.__TAURI__.core;
const root = document.getElementById("audio-player-directions");
const playerElement = root.querySelector("[data-player]");
const trackList = root.querySelector("[data-track-list]");
const emptyState = root.querySelector("[data-empty]");
const statusText = root.querySelector("[data-playlist-status]");
const themeChoice = document.getElementById("theme-choice");
const accentChoice = document.getElementById("accent-choice");
let state = null;
let trackSignature = "";

function formatTime(seconds) {
  if (!Number.isFinite(seconds)) return "--:--";
  const total = Math.max(0, Math.floor(seconds));
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
}

function trackCount(count) {
  return `${count} ${count === 1 ? "track" : "tracks"}`;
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
  const artist = document.createElement("span");
  artist.className = "track-artist";
  artist.textContent = track.artist;
  copy.append(title, artist);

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

function applyAppearance(snapshot) {
  playerElement.style.setProperty("--player-accent", snapshot.accent);
  playerElement.style.colorScheme = snapshot.darkTheme ? "dark" : "light";
  themeChoice.value = snapshot.darkTheme ? "dark" : "light";
  accentChoice.value = snapshot.accent;
}

function render(snapshot, updateAppearance = true) {
  state = snapshot;
  const count = trackCount(snapshot.playlist.length);
  root.querySelectorAll("[data-playlist-count]").forEach((node) => {
    node.textContent = count;
  });
  emptyState.hidden = snapshot.playlist.length > 0;
  root.querySelector("[data-clear-playlist]").disabled = snapshot.playlist.length === 0;
  statusText.textContent = snapshot.status;
  playerElement.dataset.playing = String(snapshot.playing);
  if (updateAppearance) applyAppearance(snapshot);

  const signature = JSON.stringify(snapshot.playlist.map((track) => [track.path, track.title, track.durationSecs]));
  if (signature !== trackSignature) {
    trackList.replaceChildren(...snapshot.playlist.map(makeTrackRow));
    trackSignature = signature;
  }

  trackList.querySelectorAll(".track-row").forEach((row) => {
    const active = Number(row.dataset.trackIndex) === snapshot.currentIndex;
    row.classList.toggle("is-current", active);
    const select = row.querySelector("[data-track-select]");
    if (active) select.setAttribute("aria-current", "true");
    else select.removeAttribute("aria-current");
  });

  const current = snapshot.currentIndex == null ? null : snapshot.playlist[snapshot.currentIndex];
  root.querySelector("[data-current-title]").textContent = current?.title ?? "Nothing playing";
  root.querySelector("[data-current-artist]").textContent = current?.artist ?? "Choose a track";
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
  if (button.matches("[data-add-files]")) command("open_audio_files");
  else if (button.matches("[data-clear-playlist]")) command("clear_playlist");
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

