// UI logic: renders engine status and edits the configuration through Tauri commands.

import { LANGUAGES, locale, resolveLanguage, setLanguage, t } from "./i18n.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (id) => document.getElementById(id);

// Status reports games by enum name; the config stores them under these keys.
const CONFIG_KEY = {
  forza_horizon5: "forza",
  dirt_rally2: "dirt_rally2",
  truck_simulator: "truck_simulator",
  automobilista2: "ams2",
  assetto_corsa: "assetto_corsa",
};
const GAME_LABELS = {
  forza_horizon5: "Forza Horizon 5",
  dirt_rally2: "DiRT Rally 2.0",
  truck_simulator: "ETS2 / ATS",
  automobilista2: "Automobilista 2",
  assetto_corsa: "Assetto Corsa",
};
const LED_COLORS = ["green", "green", "amber", "amber", "red"];

let config = null;
let appInfo = null;
let lastStatus = null;
let update = null;
let updateProgress = null;
let saveTimer = null;
/** Counts edits, so a save reply that is already outdated doesn't overwrite newer edits. */
let edits = 0;
/** The slider being dragged, left alone when the config is rendered. */
let dragging = null;
let savedTimer = null;
const gameRows = new Map();

const pct = (fraction) => `${Math.round(fraction * 100)}%`;
const number = (value) => Math.round(value).toLocaleString(locale());
const describeProblem = (problem) => t(`problem.${problem.code}`, { detail: problem.detail });

function formatGear(gear) {
  if (gear === null || gear === undefined) return "–";
  if (gear < 0) return "R";
  if (gear === 0) return "N";
  return String(gear);
}

// ---------- Engine status ----------

function renderStatus(status) {
  lastStatus = status;

  const device = $("device");
  device.textContent = t(status.device ? "device.connected" : "device.missing");
  device.title = status.device ?? "";
  device.classList.toggle("ok", Boolean(status.device));

  const deviceError = $("device-error");
  deviceError.hidden = !status.device_error;
  $("device-error-text").textContent = status.device_error
    ? describeProblem(status.device_error)
    : "";
  $("fix-permissions").hidden = status.device_error?.code !== "led_permission_denied";

  $("testing").hidden = !status.testing;

  const sample = status.active;
  if (sample) {
    const label = GAME_LABELS[sample.game] ?? sample.game;
    $("game").textContent = sample.driving ? label : t("dash.paused", { game: label });
    $("gear").textContent = formatGear(sample.gear);
    $("rpm").textContent = number(sample.rpm);
    $("max-rpm").textContent = number(sample.max_rpm);
    $("speed").textContent = number(sample.speed_kmh ?? 0);
    const fraction = sample.max_rpm > 0 ? Math.min(sample.rpm / sample.max_rpm, 1) : 0;
    $("rpm-fill").style.width = pct(fraction);
    $("rpm-meter").setAttribute("aria-valuenow", String(Math.round(fraction * 100)));
  } else {
    $("game").textContent = t("dash.waiting");
    $("gear").textContent = "–";
    $("rpm").textContent = "0";
    $("max-rpm").textContent = "0";
    $("speed").textContent = "0";
    $("rpm-fill").style.width = "0";
  }

  document.querySelectorAll("#leds .led").forEach((led, i) => {
    led.classList.toggle("on", (status.leds & (1 << i)) !== 0);
  });

  for (const listener of status.listeners) {
    renderListener(listener);
  }
}

function renderListener(listener) {
  const row = gameRow(listener.game);
  const dot = row.querySelector(".dot");
  const state = row.querySelector(".game-state");
  dot.className = "dot";
  state.classList.remove("err");

  if (!listener.enabled) {
    state.textContent = t("games.disabled");
  } else if (listener.error) {
    dot.classList.add("err");
    state.classList.add("err");
    state.textContent = describeProblem(listener.error);
  } else if (listener.receiving) {
    dot.classList.add("receiving");
    state.textContent = t("games.receiving", { address: listener.address });
  } else {
    dot.classList.add("listening");
    state.textContent = t("games.waiting", { address: listener.address ?? "…" });
  }
}

// ---------- Configuration ----------

function gameRow(game) {
  let row = gameRows.get(game);
  if (row) return row;

  row = $("game-row").content.firstElementChild.cloneNode(true);
  row.querySelector(".game-name").textContent = GAME_LABELS[game] ?? game;
  const key = CONFIG_KEY[game];
  const port = row.querySelector('input[type="number"]');
  const enabled = row.querySelector('input[type="checkbox"]');
  port.addEventListener("change", () => {
    const value = Number.parseInt(port.value, 10);
    if (value >= 1 && value <= 65535) {
      config[key].port = value;
      scheduleSave();
    } else {
      port.value = config[key].port;
    }
  });
  enabled.addEventListener("change", () => {
    config[key].enabled = enabled.checked;
    scheduleSave();
  });
  $("games").append(row);
  gameRows.set(game, row);
  return row;
}

function buildThresholdSliders() {
  const container = $("thresholds");
  LED_COLORS.forEach((color, i) => {
    const label = document.createElement("label");
    label.className = "slider";
    const title = document.createElement("span");
    const swatch = document.createElement("i");
    swatch.className = "swatch";
    swatch.style.background = `var(--${color})`;
    const text = document.createElement("span");
    text.className = "threshold-label";
    text.dataset.index = String(i);
    title.append(swatch, text);
    const input = document.createElement("input");
    input.type = "range";
    input.min = "30";
    input.max = "100";
    input.step = "1";
    input.dataset.index = String(i);
    const output = document.createElement("output");
    input.addEventListener("input", () => {
      config.leds.thresholds[i] = Number(input.value) / 100;
      output.textContent = `${input.value}%`;
      renderMarks();
      scheduleSave();
    });
    label.append(title, input, output);
    container.append(label);
  });
}

function buildLanguageSelect() {
  const select = $("language");
  select.addEventListener("change", () => {
    config.language = select.value;
    applyLanguage();
    scheduleSave();
  });
}

/** Re-renders everything that depends on the language. */
function applyLanguage() {
  setLanguage(resolveLanguage(config.language));
  const select = $("language");
  select.replaceChildren(
    new Option(t("language.auto"), "auto"),
    ...LANGUAGES.map(({ code, name }) => new Option(name, code)),
  );
  select.value = config.language;
  document.querySelectorAll(".threshold-label").forEach((el) => {
    el.textContent = t("leds.threshold", { n: Number(el.dataset.index) + 1 });
  });
  renderFlashHz();
  if (appInfo) $("version").textContent = t("about.version", { version: appInfo.version });
  renderUpdate();
  if (lastStatus) renderStatus(lastStatus);
}

function renderMarks() {
  $("rpm-marks").replaceChildren(
    ...config.leds.thresholds.map((threshold) => {
      const mark = document.createElement("span");
      mark.style.left = pct(threshold);
      return mark;
    }),
  );
}

function renderFlashHz() {
  const hz = config.leds.flash_hz;
  $("flash-hz-value").textContent = hz > 0 ? `${hz} Hz` : t("leds.steady");
}

function renderConfig() {
  for (const [game, key] of Object.entries(CONFIG_KEY)) {
    const row = gameRows.get(game);
    if (!row) continue;
    row.querySelector('input[type="number"]').value = config[key].port;
    row.querySelector('input[type="checkbox"]').checked = config[key].enabled;
  }
  $("network").checked = config.accept_from_network;
  $("leds-enabled").checked = config.leds.enabled;
  $("check-updates").checked = config.check_updates;

  document.querySelectorAll("#thresholds input").forEach((input) => {
    if (input === dragging) return;
    const value = Math.round(config.leds.thresholds[Number(input.dataset.index)] * 100);
    input.value = String(value);
    input.nextElementSibling.textContent = `${value}%`;
  });
  if ($("flash-at") !== dragging) {
    $("flash-at").value = String(Math.round(config.leds.flash_at * 100));
    $("flash-at-value").textContent = pct(config.leds.flash_at);
  }
  if ($("flash-hz") !== dragging) $("flash-hz").value = String(config.leds.flash_hz);
  renderFlashHz();
  renderMarks();
}

function scheduleSave() {
  edits += 1;
  clearTimeout(saveTimer);
  saveTimer = setTimeout(save, 300);
}

async function save() {
  try {
    const sent = edits;
    const saved = await invoke("set_config", { config });
    // Edited again while saving: keep the newer edits, their own save is already scheduled.
    if (sent === edits) {
      config = saved;
      renderConfig();
    }
    showMessage(t("saved"));
  } catch (problem) {
    showMessage(describeProblem(problem));
  }
}

function showMessage(message) {
  const saved = $("saved");
  saved.textContent = message;
  clearTimeout(savedTimer);
  savedTimer = setTimeout(() => (saved.textContent = ""), 2500);
}

function bindControls() {
  document.addEventListener("pointerdown", (e) => {
    if (e.target instanceof HTMLInputElement && e.target.type === "range") dragging = e.target;
  });
  const stopDragging = () => {
    if (!dragging) return;
    dragging = null;
    renderConfig();
  };
  document.addEventListener("pointerup", stopDragging);
  document.addEventListener("pointercancel", stopDragging);
  $("network").addEventListener("change", (e) => {
    config.accept_from_network = e.target.checked;
    scheduleSave();
  });
  $("leds-enabled").addEventListener("change", (e) => {
    config.leds.enabled = e.target.checked;
    scheduleSave();
  });
  $("flash-at").addEventListener("input", (e) => {
    config.leds.flash_at = Number(e.target.value) / 100;
    $("flash-at-value").textContent = `${e.target.value}%`;
    scheduleSave();
  });
  $("flash-hz").addEventListener("input", (e) => {
    config.leds.flash_hz = Number(e.target.value);
    renderFlashHz();
    scheduleSave();
  });
  $("test").addEventListener("click", () => invoke("test_leds"));
  $("fix-permissions").addEventListener("click", async (e) => {
    const button = e.currentTarget;
    button.disabled = true;
    try {
      await invoke("install_udev_rule");
      showMessage(t("leds.permissions_fixed"));
    } catch (problem) {
      showMessage(describeProblem(problem));
    } finally {
      button.disabled = false;
    }
  });
  $("install-ac").addEventListener("click", async (e) => {
    const button = e.currentTarget;
    const result = $("install-ac-result");
    button.disabled = true;
    result.textContent = "";
    try {
      await invoke("install_ac_app");
      result.textContent = t("help.ac_installed");
    } catch (problem) {
      result.textContent = describeProblem(problem);
    } finally {
      button.disabled = false;
    }
  });
  $("install-scs").addEventListener("click", async (e) => {
    const button = e.currentTarget;
    const result = $("install-scs-result");
    button.disabled = true;
    result.textContent = "";
    try {
      const installed = await invoke("install_scs_plugin");
      const games = [...new Set(installed.map((i) => i.game))].join(", ");
      result.textContent = t("help.scs_installed", { games });
    } catch (problem) {
      result.textContent = describeProblem(problem);
    } finally {
      button.disabled = false;
    }
  });
  $("reset").addEventListener("click", async () => {
    try {
      config = await invoke("reset_config");
      renderConfig();
      showMessage(t("reset_done"));
    } catch (problem) {
      showMessage(describeProblem(problem));
    }
  });
}

// ---------- Updates ----------

function renderUpdate() {
  $("update").hidden = !update;
  if (!update) return;
  const selfUpdate = appInfo?.self_update ?? false;
  $("update-install").hidden = !selfUpdate;
  $("update-download").hidden = selfUpdate;
  $("update-text").textContent = updateProgress
    ? t("update.downloading", { percent: updateProgress })
    : t("update.available", { version: update.version });
}

function updateMessage(message) {
  $("update-message").textContent = message;
}

/** Looks for a new release. `manual` reports "up to date" and errors; background checks stay quiet. */
async function checkForUpdate(manual) {
  const button = $("update-check");
  button.disabled = true;
  if (manual) updateMessage(t("update.checking"));
  try {
    update = await invoke("check_update");
    if (manual) updateMessage(update ? "" : t("update.up_to_date"));
  } catch (problem) {
    if (manual) updateMessage(describeProblem(problem));
  } finally {
    button.disabled = false;
    renderUpdate();
  }
}

async function installUpdate() {
  const buttons = [$("update-install"), $("update-dismiss")];
  buttons.forEach((b) => (b.disabled = true));
  updateProgress = "0%";
  renderUpdate();
  try {
    // On success the app restarts and this never returns.
    await invoke("install_update");
  } catch (problem) {
    updateProgress = null;
    update = null;
    renderUpdate();
    updateMessage(describeProblem(problem));
  } finally {
    buttons.forEach((b) => (b.disabled = false));
  }
}

function bindUpdates() {
  $("update-check").addEventListener("click", () => checkForUpdate(true));
  $("update-install").addEventListener("click", installUpdate);
  $("update-download").addEventListener(
    "click",
    () => invoke("open_release_page", { version: update?.version ?? null }),
  );
  $("update-dismiss").addEventListener("click", () => {
    update = null;
    renderUpdate();
  });
  $("check-updates").addEventListener("change", (e) => {
    config.check_updates = e.target.checked;
    scheduleSave();
  });
}

async function init() {
  [config, appInfo] = await Promise.all([invoke("get_config"), invoke("app_info")]);
  // Rows are created up front so ports can be edited before any status arrives.
  Object.keys(CONFIG_KEY).forEach(gameRow);
  buildThresholdSliders();
  buildLanguageSelect();
  bindControls();
  bindUpdates();
  renderConfig();
  applyLanguage();
  await listen("status", (event) => renderStatus(event.payload));
  await listen("update-progress", (event) => {
    const [downloaded, total] = event.payload;
    updateProgress = total
      ? pct(Math.min(downloaded / total, 1))
      : `${Math.round(downloaded / 1e6)} MB`;
    renderUpdate();
  });
  if (config.check_updates) checkForUpdate(false);
}

init();
