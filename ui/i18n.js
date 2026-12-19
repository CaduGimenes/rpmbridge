// Minimal i18n. English is the source language; other locales only override keys.
// Static markup uses data-i18n (text), data-i18n-html (trusted markup from this file),
// data-i18n-title and data-i18n-aria-label.

const messages = {
  en: {
    "device.searching": "Looking for the wheel…",
    "device.connected": "Wheel connected",
    "device.missing": "Wheel not found",
    "language.label": "Language",
    "language.auto": "System",
    "dash.waiting": "Waiting for telemetry…",
    "dash.paused": "{game} · paused",
    "dash.testing": "LED test",
    "dash.max": "max",
    "dash.rpm": "Engine speed",
    "dash.leds": "Wheel LEDs",
    "games.title": "Games",
    "games.port": "Port",
    "games.enable": "Enable",
    "games.disabled": "Disabled",
    "games.receiving": "Receiving on {address}",
    "games.waiting": "Waiting on {address}",
    "games.network": "Accept telemetry from other devices on the network (Xbox, another PC)",
    "help.summary": "How to enable telemetry in the games",
    "help.forza_html":
      "Settings → HUD and Gameplay → <b>Data Out</b>: on, IP <code>127.0.0.1</code> and the same port set above.",
    "help.dirt_html":
      "In <code>hardware_settings_config.xml</code> (folder <code>Documents/My Games/DiRT Rally 2.0/hardwaresettings</code>; on Linux, inside the Proton prefix), use:",
    "leds.title": "LEDs",
    "leds.enabled": "Enabled",
    "leds.threshold": "LED {n} lights at",
    "leds.flash_at": "Flash from",
    "leds.flash_hz": "Flash speed",
    "leds.steady": "steady",
    "leds.test": "Test LEDs",
    "leds.reset": "Reset to defaults",
    saved: "Saved",
    reset_done: "Defaults restored",
    "problem.wheel_not_found":
      "No wheel with RPM LEDs found. Check the G29 mode switch: PS3/PC on Linux, PC/PS4 on Windows.",
    "problem.led_permission_denied":
      "No permission to control the LEDs. Fix it with the button or install the udev rule (see the README).",
    "leds.fix_permissions": "Fix permissions",
    "leds.permissions_fixed": "Permissions fixed",
    "problem.pkexec_missing": "pkexec not found. Install the udev rule by hand (see the README).",
    "problem.udev_install_cancelled": "Cancelled",
    "problem.udev_install_failed": "Couldn't install the udev rule: {detail}",
    "problem.wheel_disconnected": "The wheel was disconnected.",
    "problem.led_io": "Couldn't write to the LEDs: {detail}",
    "problem.port_in_use": "Port already in use by another program",
    "problem.port_permission_denied": "No permission to use this port",
    "problem.bind_failed": "Couldn't listen: {detail}",
    "problem.config_save_failed": "Couldn't save the settings: {detail}",
    "help.ams2_html":
      "Options → System: <b>UDP Frequency</b> above 0 and <b>UDP Protocol Version</b> set to <b>Project CARS 2</b>. The game broadcasts on port <code>5606</code> to the local network.",
    "help.ac_html":
      "RPM Bridge connects to the game's telemetry on port <code>9996</code> by itself. The game doesn't send the rev limit, so install the small RPM Bridge app into the game and enable it once in <b>Options → General → UI Modules</b> (or in Content Manager).",
    "help.ac_install": "Install the Assetto Corsa app",
    "help.ac_installed": "Installed. Enable RPM Bridge in the game's UI Modules.",
    "problem.assetto_corsa_not_found":
      "Assetto Corsa wasn't found in your Steam libraries. Install the app by hand (see GAMES.md).",
    "problem.ac_app_install_failed": "Couldn't install the Assetto Corsa app: {detail}",
    "problem.ac_rev_limit_missing":
      "Assetto Corsa is sending data, but not the rev limit. Install the RPM Bridge app for Assetto Corsa and enable it in the game (Options → General → UI Modules).",
    "help.scs_html":
      "These games need a telemetry plugin. Close the game, click the button to copy it into every ETS2/ATS install found in Steam, then start the game and accept the SDK message. To change the port, restart the game afterwards.",
    "help.scs_install": "Install the plugin",
    "help.scs_installed": "Plugin installed in {games}",
    "problem.truck_game_not_found":
      "ETS2 or ATS wasn't found in your Steam libraries. Install the plugin by hand (see GAMES.md).",
    "problem.scs_plugin_install_failed": "Couldn't install the plugin: {detail}",
    "problem.scs_plugin_in_use":
      "A running game has the plugin loaded. Close ETS2/ATS and try again.",
    "about.title": "About",
    "about.version": "Version {version}",
    "update.available": "RPM Bridge {version} is available.",
    "update.install": "Update and restart",
    "update.download": "Download",
    "update.dismiss": "Later",
    "update.downloading": "Downloading… {percent}",
    "update.check": "Check for updates",
    "update.checking": "Checking…",
    "update.up_to_date": "You're on the latest version",
    "update.auto": "Check for updates when the app starts",
    "problem.update_check_failed": "Couldn't check for updates: {detail}",
    "problem.update_install_failed": "Couldn't install the update: {detail}",
    "problem.update_unsupported":
      "Automatic updates only work in the AppImage. Download the new version instead.",
  },
  "pt-BR": {
    "device.searching": "Procurando volante…",
    "device.connected": "Volante conectado",
    "device.missing": "Volante não encontrado",
    "language.label": "Idioma",
    "language.auto": "Sistema",
    "dash.waiting": "Aguardando telemetria…",
    "dash.paused": "{game} · pausado",
    "dash.testing": "Teste dos LEDs",
    "dash.max": "máx.",
    "dash.rpm": "Rotação",
    "dash.leds": "LEDs do volante",
    "games.title": "Jogos",
    "games.port": "Porta",
    "games.enable": "Ativar",
    "games.disabled": "Desativado",
    "games.receiving": "Recebendo em {address}",
    "games.waiting": "Aguardando em {address}",
    "games.network": "Aceitar telemetria de outros aparelhos da rede (Xbox, outro PC)",
    "help.summary": "Como ligar a telemetria nos jogos",
    "help.forza_html":
      "Configurações → HUD e jogabilidade → <b>Data Out</b>: ativado, IP <code>127.0.0.1</code> e a mesma porta configurada acima.",
    "help.dirt_html":
      "Em <code>hardware_settings_config.xml</code> (pasta <code>Documents/My Games/DiRT Rally 2.0/hardwaresettings</code>; no Linux, dentro do prefixo do Proton), use:",
    "leds.title": "LEDs",
    "leds.enabled": "Ativados",
    "leds.threshold": "LED {n} acende em",
    "leds.flash_at": "Piscar a partir de",
    "leds.flash_hz": "Velocidade da piscada",
    "leds.steady": "fixo",
    "leds.test": "Testar LEDs",
    "leds.reset": "Restaurar padrão",
    saved: "Salvo",
    reset_done: "Padrão restaurado",
    "problem.wheel_not_found":
      "Nenhum volante com LEDs de RPM encontrado. Confira a chave de modo do G29: PS3/PC no Linux, PC/PS4 no Windows.",
    "problem.led_permission_denied":
      "Sem permissão para controlar os LEDs. Corrija pelo botão ou instale a regra udev (veja o README).",
    "leds.fix_permissions": "Corrigir permissões",
    "leds.permissions_fixed": "Permissões corrigidas",
    "problem.pkexec_missing":
      "pkexec não encontrado. Instale a regra udev manualmente (veja o README).",
    "problem.udev_install_cancelled": "Cancelado",
    "problem.udev_install_failed": "Não foi possível instalar a regra udev: {detail}",
    "problem.wheel_disconnected": "O volante foi desconectado.",
    "problem.led_io": "Erro ao acessar os LEDs: {detail}",
    "problem.port_in_use": "Porta já está em uso por outro programa",
    "problem.port_permission_denied": "Sem permissão para usar esta porta",
    "problem.bind_failed": "Não foi possível escutar: {detail}",
    "problem.config_save_failed": "Não foi possível salvar a configuração: {detail}",
    "help.ams2_html":
      "Options → System (Opções → Sistema): <b>UDP Frequency</b> acima de 0 e <b>UDP Protocol Version</b> em <b>Project CARS 2</b>. O jogo transmite na porta <code>5606</code> para a rede local.",
    "help.ac_html":
      "O RPM Bridge se conecta sozinho à telemetria do jogo na porta <code>9996</code>. O jogo não envia o limite de giro, então instale o pequeno app do RPM Bridge no jogo e ative-o uma vez em <b>Options → General → UI Modules</b> (ou no Content Manager).",
    "help.ac_install": "Instalar o app do Assetto Corsa",
    "help.ac_installed": "Instalado. Ative o RPM Bridge nos UI Modules do jogo.",
    "problem.assetto_corsa_not_found":
      "Assetto Corsa não encontrado nas bibliotecas da Steam. Instale o app manualmente (veja o GAMES.md).",
    "problem.ac_app_install_failed": "Não foi possível instalar o app do Assetto Corsa: {detail}",
    "problem.ac_rev_limit_missing":
      "O Assetto Corsa está enviando dados, mas não o limite de giro. Instale o app do RPM Bridge para o Assetto Corsa e ative-o no jogo (Options → General → UI Modules).",
    "help.scs_html":
      "Esses jogos precisam de um plugin de telemetria. Feche o jogo, clique no botão para copiá-lo para todas as instalações do ETS2/ATS encontradas na Steam, depois abra o jogo e aceite a mensagem do SDK. Se mudar a porta, reinicie o jogo.",
    "help.scs_install": "Instalar o plugin",
    "help.scs_installed": "Plugin instalado em {games}",
    "problem.truck_game_not_found":
      "ETS2 ou ATS não encontrado nas bibliotecas da Steam. Instale o plugin manualmente (veja o GAMES.md).",
    "problem.scs_plugin_install_failed": "Não foi possível instalar o plugin: {detail}",
    "problem.scs_plugin_in_use":
      "Um jogo aberto está usando o plugin. Feche o ETS2/ATS e tente de novo.",
    "about.title": "Sobre",
    "about.version": "Versão {version}",
    "update.available": "O RPM Bridge {version} está disponível.",
    "update.install": "Atualizar e reiniciar",
    "update.download": "Baixar",
    "update.dismiss": "Depois",
    "update.downloading": "Baixando… {percent}",
    "update.check": "Procurar atualizações",
    "update.checking": "Procurando…",
    "update.up_to_date": "Você está na versão mais recente",
    "update.auto": "Procurar atualizações ao abrir o app",
    "problem.update_check_failed": "Não foi possível procurar atualizações: {detail}",
    "problem.update_install_failed": "Não foi possível instalar a atualização: {detail}",
    "problem.update_unsupported":
      "A atualização automática só funciona no AppImage. Baixe a nova versão.",
  },
};

/** Languages offered in the selector, each labeled in its own language. */
export const LANGUAGES = [
  { code: "en", name: "English" },
  { code: "pt-BR", name: "Português (Brasil)" },
];

let current = "en";

/** Picks the UI language from the saved preference ("auto" follows the system). */
export function resolveLanguage(preference) {
  if (preference && preference !== "auto" && messages[preference]) return preference;
  for (const lang of navigator.languages ?? [navigator.language]) {
    if (!lang) continue;
    if (messages[lang]) return lang;
    if (lang.toLowerCase().startsWith("pt")) return "pt-BR";
  }
  return "en";
}

export function setLanguage(lang) {
  current = messages[lang] ? lang : "en";
  document.documentElement.lang = current;
  translateStatic();
}

export const locale = () => current;

/** Translates a key, filling `{name}` placeholders from `params`. */
export function t(key, params = {}) {
  const text = messages[current][key] ?? messages.en[key] ?? key;
  return text.replace(/\{(\w+)\}/g, (_, name) => String(params[name] ?? ""));
}

export function translateStatic(root = document) {
  root.querySelectorAll("[data-i18n]").forEach((el) => (el.textContent = t(el.dataset.i18n)));
  root
    .querySelectorAll("[data-i18n-html]")
    .forEach((el) => (el.innerHTML = t(el.dataset.i18nHtml)));
  root.querySelectorAll("[data-i18n-title]").forEach((el) => (el.title = t(el.dataset.i18nTitle)));
  root
    .querySelectorAll("[data-i18n-aria-label]")
    .forEach((el) => el.setAttribute("aria-label", t(el.dataset.i18nAriaLabel)));
}
