//! Tauri shell: wires the core engine to the HTML UI.
//!
//! The UI calls the commands below and listens to the `status` event, emitted by the engine
//! thread whenever the state changes.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use rpmbridge_core::config::Config;
use rpmbridge_core::engine::{Engine, Status};
use rpmbridge_core::problem::Problem;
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
}

#[tauri::command]
fn get_config(state: State<'_, AppState>) -> Config {
    state
        .config
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Saves and applies a new configuration, returning it after sanitization.
#[tauri::command]
fn set_config(state: State<'_, AppState>, config: Config) -> Result<Config, Problem> {
    state.apply(config)
}

#[tauri::command]
fn reset_config(state: State<'_, AppState>) -> Result<Config, Problem> {
    // Keep the chosen language when resetting the LED and game settings.
    let language = get_config(state.clone()).language;
    state.apply(Config {
        language,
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

#[tauri::command]
fn test_leds(state: State<'_, AppState>) {
    state.engine.test_leds();
}

fn main() {
    let app = tauri::Builder::default()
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
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            set_config,
            reset_config,
            test_leds,
            install_udev_rule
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
