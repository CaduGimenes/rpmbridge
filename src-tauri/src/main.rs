// Release builds on Windows run without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Tauri shell: wires the core engine to the HTML UI.
//!
//! The UI calls the commands below and listens to the `status` event, emitted by the engine
//! thread whenever the state changes.

mod updates;

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use rpmbridge_core::config::Config;
use rpmbridge_core::engine::{Engine, Status};
use rpmbridge_core::problem::Problem;
use rpmbridge_core::scs_plugin::{self, Installed};
use rpmbridge_core::steam;
use rpmbridge_core::telemetry::assetto_corsa;
use tauri::{Emitter, Manager, RunEvent, State};

/// Event name used to push engine state to the UI.
const STATUS_EVENT: &str = "status";

struct AppState {
    engine: Engine,
    config: Mutex<Config>,
    config_path: PathBuf,
}

impl AppState {
    fn apply(&self, config: Config) -> Result<Config, Problem> {
        let config = config.sanitized();
        config
            .save(&self.config_path)
            .map_err(|e| Problem::ConfigSaveFailed(e.to_string()))?;
        self.engine.set_config(config.clone());
        *self.config.lock().unwrap_or_else(PoisonError::into_inner) = config.clone();
        Ok(config)
    }

    fn config(&self) -> Config {
        self.config
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[tauri::command]
fn get_config(state: State<'_, AppState>) -> Config {
    state.config()
}

/// Saves and applies a new configuration, returning it after sanitization.
#[tauri::command]
fn set_config(state: State<'_, AppState>, config: Config) -> Result<Config, Problem> {
    state.apply(config)
}

/// Restores the default game and LED settings, keeping the UI preferences.
#[tauri::command]
fn reset_config(state: State<'_, AppState>) -> Result<Config, Problem> {
    let current = state.config();
    state.apply(Config {
        language: current.language,
        check_updates: current.check_updates,
        ..Config::default()
    })
}

/// Installs the udev rule through the system password prompt (see `rpmbridge_core::udev`).
#[tauri::command]
async fn install_udev_rule() -> Result<(), Problem> {
    tauri::async_runtime::spawn_blocking(rpmbridge_core::udev::install_rule)
        .await
        .map_err(|e| Problem::UdevInstallFailed(e.to_string()))?
}

/// Copies the ETS2/ATS telemetry plugin shipped with the app into every install of the games.
#[tauri::command]
async fn install_scs_plugin(app: tauri::AppHandle) -> Result<Vec<Installed>, Problem> {
    let bundled = app
        .path()
        .resource_dir()
        .map_err(|e| Problem::ScsPluginInstallFailed(e.to_string()))?
        .join("plugins");
    tauri::async_runtime::spawn_blocking(move || {
        let games = scs_plugin::find_games(&steam::steam_roots());
        if games.is_empty() {
            return Err(Problem::TruckGameNotFound);
        }
        let installed = scs_plugin::install(&bundled, &games).map_err(|e| {
            if e.kind() == std::io::ErrorKind::ResourceBusy {
                Problem::ScsPluginInUse
            } else {
                Problem::ScsPluginInstallFailed(e.to_string())
            }
        })?;
        if installed.is_empty() {
            return Err(Problem::TruckGameNotFound);
        }
        Ok(installed)
    })
    .await
    .map_err(|e| Problem::ScsPluginInstallFailed(e.to_string()))?
}

/// Installs the RPM Bridge app into every Assetto Corsa install found in Steam.
#[tauri::command]
async fn install_ac_app() -> Result<Vec<String>, Problem> {
    tauri::async_runtime::spawn_blocking(|| {
        let games = steam::find_apps(&steam::steam_roots(), &[assetto_corsa::GAME_FOLDER]);
        if games.is_empty() {
            return Err(Problem::AssettoCorsaNotFound);
        }
        assetto_corsa::install_app(&games)
            .map(|files| files.iter().map(|f| f.display().to_string()).collect())
            .map_err(|e| Problem::AcAppInstallFailed(e.to_string()))
    })
    .await
    .map_err(|e| Problem::AcAppInstallFailed(e.to_string()))?
}

#[tauri::command]
fn test_leds(state: State<'_, AppState>) {
    state.engine.test_leds();
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let config_path = Config::default_path();
            let config = Config::load_or_default(&config_path);
            let handle = app.handle().clone();
            let engine = Engine::start(config.clone(), move |status: &Status| {
                // Errors only happen while the app is shutting down.
                let _ = handle.emit(STATUS_EVENT, status);
            });
            app.manage(AppState {
                engine,
                config: Mutex::new(config),
                config_path,
            });
            app.manage(updates::PendingUpdate::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            set_config,
            reset_config,
            test_leds,
            install_udev_rule,
            install_scs_plugin,
            install_ac_app,
            updates::app_info,
            updates::check_update,
            updates::install_update,
            updates::open_release_page
        ])
        .build(tauri::generate_context!())
        .expect("failed to build the Tauri application");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            // Make sure the wheel LEDs don't stay lit after closing the app.
            app.state::<AppState>().engine.shutdown();
        }
    });
}
