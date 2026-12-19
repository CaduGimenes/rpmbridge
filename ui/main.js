// UI logic: renders engine status and edits the configuration through Tauri commands.

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (id) => document.getElementById(id);

// Status reports games by enum name; the config stores them under these keys.
const CONFIG_KEY = { forza_horizon5: "forza", dirt_rally2: "dirt_rally2" };
const LED_COLORS = ["green", "green", "amber", "amber", "red"];
const LED_NAMES = ["LED 1", "LED 2", "LED 3", "LED 4", "LED 5"];

let config = null;
let saveTimer = null;
let savedTimer = null;
const gameRows = new Map();

const pct = (fraction) => `${Math.round(fraction * 100)}%`;

function formatGear(gear) {
  if (gear === null || gear === undefined) return "–";
  if (gear < 0) return "R";
  if (gear === 0) return "N";
  return String(gear);
}

// ---------- Engine status ----------

function renderStatus(status) {
  const device = $("device");
  device.textContent = status.device ? "Volante conectado" : "Volante não encontrado";
  device.title = status.device ?? "";
  device.classList.toggle("ok", Boolean(status.device));

  const deviceError = $("device-error");
  deviceError.hidden = !status.device_error;
  deviceError.textContent = status.device_error ?? "";

  $("testing").hidden = !status.testing;

  const sample = status.active;
  if (sample) {
    const label = status.listeners.find((l) => l.game === sample.game)?.label ?? sample.game;
    $("game").textContent = sample.driving ? label : `${label} · pausado`;
    $("gear").textContent = formatGear(sample.gear);
    $("rpm").textContent = Math.round(sample.rpm).toLocaleString("pt-BR");
    $("max-rpm").textContent = Math.round(sample.max_rpm).toLocaleString("pt-BR");
    $("speed").textContent = Math.round(sample.speed_kmh ?? 0);
    const fraction = sample.max_rpm > 0 ? Math.min(sample.rpm / sample.max_rpm, 1) : 0;
    $("rpm-fill").style.width = pct(fraction);
    $("rpm-meter").setAttribute("aria-valuenow", String(Math.round(fraction * 100)));
  } else {
    $("game").textContent = "Aguardando telemetria…";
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
  const row = gameRow(listener.game, listener.label);
  const dot = row.querySelector(".dot");
  const state = row.querySelector(".game-state");
  dot.className = "dot";
  state.classList.remove("err");

  if (!listener.enabled) {
    state.textContent = "Desativado";
  } else if (listener.error) {
    dot.classList.add("err");
    state.classList.add("err");
    state.textContent = listener.error;
  } else if (listener.receiving) {
    dot.classList.add("receiving");
    state.textContent = `Recebendo em ${listener.address}`;
  } else {
    dot.classList.add("listening");
    state.textContent = `Aguardando em ${listener.address ?? "…"}`;
  }
}

// ---------- Configuration ----------

function gameRow(game, label) {
  let row = gameRows.get(game);
  if (row) return row;

  row = $("game-row").content.firstElementChild.cloneNode(true);
  row.querySelector(".game-name").textContent = label;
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
  if (config) {
    port.value = config[key].port;
    enabled.checked = config[key].enabled;
  }
  $("games").append(row);
  gameRows.set(game, row);
  return row;
}

function buildThresholdSliders() {
  const container = $("thresholds");
  LED_NAMES.forEach((name, i) => {
    const label = document.createElement("label");
    label.className = "slider";
    const title = document.createElement("span");
    const swatch = document.createElement("i");
    swatch.className = "swatch";
    swatch.style.background = `var(--${LED_COLORS[i]})`;
    title.append(swatch, `${name} acende em`);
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

function renderMarks() {
  const marks = $("rpm-marks");
  marks.replaceChildren(
    ...config.leds.thresholds.map((t) => {
      const mark = document.createElement("span");
      mark.style.left = pct(t);
      return mark;
    }),
  );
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

  document.querySelectorAll("#thresholds input").forEach((input) => {
    const value = Math.round(config.leds.thresholds[Number(input.dataset.index)] * 100);
    input.value = String(value);
    input.nextElementSibling.textContent = `${value}%`;
  });
  $("flash-at").value = String(Math.round(config.leds.flash_at * 100));
  $("flash-at-value").textContent = pct(config.leds.flash_at);
  $("flash-hz").value = String(config.leds.flash_hz);
  $("flash-hz-value").textContent =
    config.leds.flash_hz > 0 ? `${config.leds.flash_hz} Hz` : "fixo";
  renderMarks();
}

function scheduleSave() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(save, 300);
}

async function save() {
  try {
    config = await invoke("set_config", { config });
    renderConfig();
    showSaved("Salvo");
  } catch (error) {
    showSaved(String(error));
  }
}

function showSaved(message) {
  const saved = $("saved");
  saved.textContent = message;
  clearTimeout(savedTimer);
  savedTimer = setTimeout(() => (saved.textContent = ""), 2000);
}

function bindControls() {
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
    $("flash-hz-value").textContent = config.leds.flash_hz > 0 ? `${e.target.value} Hz` : "fixo";
    scheduleSave();
  });
  $("test").addEventListener("click", () => invoke("test_leds"));
  $("reset").addEventListener("click", async () => {
    config = await invoke("reset_config");
    renderConfig();
    showSaved("Padrão restaurado");
  });
}

async function init() {
  config = await invoke("get_config");
  // Rows are created up front so ports can be edited before any status arrives.
  gameRow("forza_horizon5", "Forza Horizon 5");
  gameRow("dirt_rally2", "DiRT Rally 2.0");
  buildThresholdSliders();
  bindControls();
  renderConfig();
  await listen("status", (event) => renderStatus(event.payload));
}

init();
