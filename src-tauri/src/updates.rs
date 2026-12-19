//! In-app updates through `tauri-plugin-updater`.
//!
//! Releases publish a signed `latest.json`; the app checks it, downloads the new AppImage or
//! Windows installer, verifies its signature against the public key in `tauri.conf.json`,
//! installs it and restarts. The Linux tarball can't replace itself, so it only opens the
//! release page.

use std::sync::{Mutex, PoisonError};

use rpmbridge_core::problem::Problem;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_updater::{Update, UpdaterExt};

const RELEASES_URL: &str = "https://github.com/CaduGimenes/rpmbridge/releases";
/// Event with `[downloaded_bytes, total_bytes | null]` while an update downloads.
const PROGRESS_EVENT: &str = "update-progress";

/// Update found by the last check, kept until the user installs it.
#[derive(Default)]
pub struct PendingUpdate(Mutex<Option<Update>>);

#[derive(Serialize)]
pub struct AppInfo {
    version: String,
    /// Whether the app can replace itself (Windows installer or AppImage).
    self_update: bool,
}

#[derive(Serialize)]
pub struct UpdateInfo {
    version: String,
}

/// Windows installs come from the installer, which the updater can rerun. On Linux only the
/// AppImage can be replaced; its runtime sets `APPIMAGE` to the path of the running file.
fn can_self_update() -> bool {
    cfg!(windows) || std::env::var_os("APPIMAGE").is_some()
}

#[tauri::command]
pub fn app_info(app: AppHandle) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        self_update: can_self_update(),
    }
}

/// Returns the newer version, if any, and remembers it for [`install_update`].
#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    pending: State<'_, PendingUpdate>,
) -> Result<Option<UpdateInfo>, Problem> {
    // On Windows the updater runs the installer and exits the process right away, so the LEDs
    // are turned off here (the plugin's own hook, `cleanup_before_exit`, is kept).
    let handle = app.clone();
    let update = app
        .updater_builder()
        .on_before_exit(move || {
            handle.state::<crate::AppState>().engine.shutdown();
            handle.cleanup_before_exit();
        })
        .build()
        .map_err(|e| Problem::UpdateCheckFailed(e.to_string()))?
        .check()
        .await
        .map_err(|e| Problem::UpdateCheckFailed(e.to_string()))?;
    let info = update.as_ref().map(|u| UpdateInfo {
        version: u.version.clone(),
    });
    *pending.0.lock().unwrap_or_else(PoisonError::into_inner) = update;
    Ok(info)
}

/// Downloads, verifies and installs the pending update, then restarts the app.
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    pending: State<'_, PendingUpdate>,
) -> Result<(), Problem> {
    if !can_self_update() {
        return Err(Problem::UpdateUnsupported);
    }
    let update = pending
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .ok_or_else(|| Problem::UpdateInstallFailed("no update to install".into()))?;

    let mut downloaded: u64 = 0;
    update
        .download_and_install(
            |chunk, total| {
                downloaded += chunk as u64;
                let _ = app.emit(PROGRESS_EVENT, (downloaded, total));
            },
            || {},
        )
        .await
        .map_err(|e| Problem::UpdateInstallFailed(e.to_string()))?;

    // Turn the LEDs off before the process is replaced.
    app.state::<crate::AppState>().engine.shutdown();
    app.restart();
}

/// Opens the page of a release (or the release list) in the browser. Only builds URLs itself,
/// so the UI can't make the app open arbitrary links.
#[tauri::command]
pub fn open_release_page(app: AppHandle, version: Option<String>) -> Result<(), Problem> {
    let url = match version {
        Some(v) if is_version(&v) => format!("{RELEASES_URL}/tag/v{v}"),
        _ => RELEASES_URL.to_owned(),
    };
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| Problem::UpdateCheckFailed(e.to_string()))
}

fn is_version(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 32
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-+".contains(c))
}

#[cfg(test)]
mod tests {
    use super::is_version;

    #[test]
    fn accepts_only_version_strings() {
        assert!(is_version("0.2.0"));
        assert!(is_version("1.0.0-rc.1"));
        assert!(!is_version(""));
        assert!(!is_version("0.2.0/../../evil"));
        assert!(!is_version("x?y=1"));
    }
}
