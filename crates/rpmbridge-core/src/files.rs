//! File helpers for installing into game folders.

use std::fs;
use std::io;
use std::path::Path;

/// Windows `ERROR_SHARING_VIOLATION`: another process (the game) has the file open.
#[cfg(windows)]
const ERROR_SHARING_VIOLATION: i32 = 32;

/// Writes `contents` next to `path` and renames it over `path`, so a game that has the old file
/// loaded never sees it half-written. On Windows a file the game has loaded can't be replaced:
/// that fails with [`io::ErrorKind::ResourceBusy`].
pub fn replace(path: &Path, contents: &[u8]) -> io::Result<()> {
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no file name"))?;
    let temp = path.with_file_name(format!(".{}.tmp", name.to_string_lossy()));
    if let Err(e) = fs::write(&temp, contents).and_then(|()| fs::rename(&temp, path)) {
        let _ = fs::remove_file(&temp);
        return Err(if in_use(path) {
            io::Error::new(io::ErrorKind::ResourceBusy, e)
        } else {
            e
        });
    }
    Ok(())
}

#[cfg(windows)]
fn in_use(path: &Path) -> bool {
    fs::OpenOptions::new()
        .write(true)
        .open(path)
        .is_err_and(|e| e.raw_os_error() == Some(ERROR_SHARING_VIOLATION))
}

#[cfg(not(windows))]
fn in_use(_: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_without_leaving_the_temp_file() {
        let dir = std::env::temp_dir().join(format!("rpmbridge-files-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).expect("create");
        let path = dir.join("plugin.so");
        fs::write(&path, "old").expect("write");
        replace(&path, b"new").expect("replace");
        assert_eq!(fs::read_to_string(&path).expect("read"), "new");
        assert_eq!(fs::read_dir(&dir).expect("list").count(), 1);
        fs::remove_dir_all(dir).ok();
    }
}
