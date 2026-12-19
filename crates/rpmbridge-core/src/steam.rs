//! Finding games installed through Steam, in every Steam library.

use std::fs;
use std::path::PathBuf;

/// Steam folders to look for, in order.
pub fn steam_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if cfg!(windows) {
        for var in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Some(dir) = std::env::var_os(var) {
                roots.push(PathBuf::from(dir).join("Steam"));
            }
        }
    } else if let Some(home) = dirs::home_dir() {
        roots.push(home.join(".local/share/Steam"));
        roots.push(home.join(".steam/steam"));
        roots.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
    }
    roots
}

/// Library paths listed in `steamapps/libraryfolders.vdf`.
pub fn parse_library_folders(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|line| {
            // Lines look like: "path"		"/home/me/.local/share/Steam"
            let mut parts = line.trim().split('"').filter(|p| !p.trim().is_empty());
            (parts.next()? == "path").then_some(())?;
            Some(PathBuf::from(parts.next()?.replace("\\\\", "\\")))
        })
        .collect()
}

/// Folders of the given games (names under `steamapps/common`) in every Steam library found
/// from `roots`, without duplicates.
pub fn find_apps(roots: &[PathBuf], folders: &[&str]) -> Vec<PathBuf> {
    let mut libraries = Vec::new();
    for root in roots {
        libraries.push(root.clone());
        if let Ok(vdf) = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
            libraries.extend(parse_library_folders(&vdf));
        }
    }
    let mut games: Vec<PathBuf> = Vec::new();
    for library in libraries {
        for folder in folders {
            let game = library.join("steamapps/common").join(folder);
            let Ok(game) = game.canonicalize() else {
                continue;
            };
            if !games.contains(&game) {
                games.push(game);
            }
        }
    }
    games
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_library_folders() {
        let vdf = r#""libraryfolders"
{
	"0"
	{
		"path"		"/home/me/.local/share/Steam"
		"label"		""
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
	}
}"#;
        assert_eq!(
            parse_library_folders(vdf),
            [
                PathBuf::from("/home/me/.local/share/Steam"),
                PathBuf::from("D:\\SteamLibrary")
            ]
        );
    }
}
