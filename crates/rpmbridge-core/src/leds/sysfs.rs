//! RPM LEDs through sysfs (Linux).
//!
//! The kernel's `hid-lg4ff` driver creates one LED class device per wheel light (G27, G29),
//! named like `0003:046D:C24F.0005::RPM1` … `::RPM5` under `/sys/class/leds`.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{LedSink, LED_COUNT};

pub const SYSFS_LEDS: &str = "/sys/class/leds";

/// The LEDs of one wheel found in sysfs.
#[derive(Debug)]
pub struct SysfsLeds {
    device: String,
    brightness: [PathBuf; LED_COUNT],
    current: Option<u8>,
}

impl SysfsLeds {
    /// Finds the first wheel exposing all 5 RPM LEDs under `/sys/class/leds`.
    pub fn discover() -> io::Result<Option<Self>> {
        Self::discover_in(Path::new(SYSFS_LEDS))
    }

    pub fn discover_in(root: &Path) -> io::Result<Option<Self>> {
        // device prefix -> paths of RPM1..RPM5
        let mut found: BTreeMap<String, [Option<PathBuf>; LED_COUNT]> = BTreeMap::new();

        for entry in fs::read_dir(root)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            let Some((device, led)) = name.rsplit_once("::RPM") else {
                continue;
            };
            let Ok(index) = led.parse::<usize>() else {
                continue;
            };
            if !(1..=LED_COUNT).contains(&index) {
                continue;
            }
            found.entry(device.to_owned()).or_default()[index - 1] =
                Some(entry.path().join("brightness"));
        }

        Ok(found.into_iter().find_map(|(device, paths)| {
            let [Some(rpm1), Some(rpm2), Some(rpm3), Some(rpm4), Some(rpm5)] = paths else {
                return None;
            };
            Some(Self {
                device,
                brightness: [rpm1, rpm2, rpm3, rpm4, rpm5],
                current: None,
            })
        }))
    }
}

impl LedSink for SysfsLeds {
    fn set(&mut self, mask: u8) -> io::Result<()> {
        // Every write sends a USB report, so only touch LEDs that changed.
        for (i, path) in self.brightness.iter().enumerate() {
            let on = mask & (1 << i) != 0;
            let was_on = self.current.map(|m| m & (1 << i) != 0);
            if was_on != Some(on) {
                fs::write(path, if on { "1" } else { "0" }).inspect_err(|_| self.current = None)?;
            }
        }
        self.current = Some(mask);
        Ok(())
    }

    fn name(&self) -> &str {
        &self.device
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_sysfs(tag: &str, device: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("rpmbridge-leds-{tag}-{}", std::process::id()));
        for i in 1..=LED_COUNT {
            let dir = root.join(format!("{device}::RPM{i}"));
            fs::create_dir_all(&dir).expect("create dir");
            fs::write(dir.join("brightness"), "0").expect("create brightness");
        }
        fs::create_dir_all(root.join("input3::capslock")).expect("create dir");
        root
    }

    fn read(root: &Path, device: &str, i: usize) -> String {
        fs::read_to_string(root.join(format!("{device}::RPM{i}/brightness"))).expect("read")
    }

    #[test]
    fn discovers_and_writes_only_changes() {
        let device = "0003:046D:C24F.0005";
        let root = fake_sysfs("write", device);
        let mut leds = SysfsLeds::discover_in(&root)
            .expect("read sysfs")
            .expect("wheel found");
        assert_eq!(leds.name(), device);

        leds.set(0b0_0101).expect("write");
        assert_eq!(read(&root, device, 1), "1");
        assert_eq!(read(&root, device, 2), "0");
        assert_eq!(read(&root, device, 3), "1");

        // Change the file behind its back: RPM1 didn't change in the mask, so it must not be rewritten.
        fs::write(root.join(format!("{device}::RPM1/brightness")), "x").expect("write");
        leds.set(0b0_0111).expect("write");
        assert_eq!(read(&root, device, 1), "x");
        assert_eq!(read(&root, device, 2), "1");

        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn ignores_incomplete_devices() {
        let root = fake_sysfs("incomplete", "dev");
        fs::remove_dir_all(root.join("dev::RPM5")).expect("remove");
        assert!(SysfsLeds::discover_in(&root).expect("read sysfs").is_none());
        fs::remove_dir_all(root).ok();
    }
}
