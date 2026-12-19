//! Installs the `rpmbridge-scs` telemetry plugin into Euro Truck Simulator 2 and American Truck
//! Simulator.
//!
//! The games load every library in the `plugins` folder next to their executable, so the plugin
//! goes to `bin/linux_x64/plugins` (native Linux build) or `bin/win_x64/plugins` (Windows, also
//! when run through Proton). Games are looked up in every Steam library.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::steam;

/// Game folders under `steamapps/common`.
pub const GAME_FOLDERS: [&str; 2] = ["Euro Truck Simulator 2", "American Truck Simulator"];
/// File names of the plugin, as bundled with the app and as installed.
pub const LINUX_PLUGIN: &str = "rpmbridge_scs.so";
pub const WINDOWS_PLUGIN: &str = "rpmbridge_scs.dll";

/// One plugin file copied into a game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Installed {
    pub game: String,
    pub path: PathBuf,
}

/// Installed ETS2/ATS folders found in the given Steam roots.
pub fn find_games(roots: &[PathBuf]) -> Vec<PathBuf> {
    steam::find_apps(roots, &GAME_FOLDERS)
}

/// Copies the plugin into every build of every game found. `bundled` holds the plugin files
/// shipped with the app. Returns what was installed; empty if no game was found. Fails with
/// [`io::ErrorKind::ResourceBusy`] if a running game has the plugin loaded (Windows).
pub fn install(bundled: &Path, games: &[PathBuf]) -> io::Result<Vec<Installed>> {
    let mut installed = Vec::new();
    for game in games {
        let name = game
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        for (platform, file) in [("linux_x64", LINUX_PLUGIN), ("win_x64", WINDOWS_PLUGIN)] {
            let bin = game.join("bin").join(platform);
            if !bin.is_dir() {
                continue;
            }
            let source = bundled.join(file);
            if !source.is_file() {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("{file} isn't bundled with this build"),
                ));
            }
            let plugins = bin.join("plugins");
            fs::create_dir_all(&plugins)?;
            let path = plugins.join(file);
            crate::files::replace(&path, &fs::read(&source)?)?;
            installed.push(Installed {
                game: name.clone(),
                path,
            });
        }
    }
    Ok(installed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rpmbridge-scs-{tag}-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn finds_games_in_extra_libraries_and_installs_per_platform() {
        let root = temp("install");
        let steam = root.join("Steam");
        let library = root.join("Library");
        fs::create_dir_all(steam.join("steamapps")).expect("create");
        fs::write(
            steam.join("steamapps/libraryfolders.vdf"),
            format!(
                "\"path\" \"{}\"\n\"path\" \"{}\"",
                steam.display(),
                library.display()
            ),
        )
        .expect("write vdf");
        let ets2 = steam.join("steamapps/common/Euro Truck Simulator 2");
        let ats = library.join("steamapps/common/American Truck Simulator");
        fs::create_dir_all(ets2.join("bin/linux_x64")).expect("create");
        fs::create_dir_all(ats.join("bin/win_x64")).expect("create");

        let games = find_games(&[steam]);
        assert_eq!(games.len(), 2);

        let bundled = root.join("bundled");
        fs::create_dir_all(&bundled).expect("create");
        fs::write(bundled.join(LINUX_PLUGIN), "so").expect("write");
        fs::write(bundled.join(WINDOWS_PLUGIN), "dll").expect("write");

        let installed = install(&bundled, &games).expect("install");
        assert_eq!(installed.len(), 2);
        let so = ets2.join("bin/linux_x64/plugins").join(LINUX_PLUGIN);
        let dll = ats.join("bin/win_x64/plugins").join(WINDOWS_PLUGIN);
        assert_eq!(fs::read_to_string(so).expect("read"), "so");
        assert_eq!(fs::read_to_string(dll).expect("read"), "dll");

        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn reports_a_missing_bundled_plugin() {
        let root = temp("missing");
        let game = root.join("Euro Truck Simulator 2");
        fs::create_dir_all(game.join("bin/win_x64")).expect("create");
        let err = install(&root.join("nothing"), &[game]).expect_err("must fail");
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
        fs::remove_dir_all(root).ok();
    }
}
