//! RPM LEDs through sysfs.
//!
//! The kernel's `hid-lg4ff` driver creates one LED class device per wheel light (G27, G29),
//! named like `0003:046D:C24F.0005::RPM1` … `::RPM5` under `/sys/class/leds`.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const SYSFS_LEDS: &str = "/sys/class/leds";
pub const LED_COUNT: usize = 5;
/// Mask with every LED on.
pub const ALL_ON: u8 = (1 << LED_COUNT) - 1;

/// Where LED states are written. Abstracted so it can be tested without a wheel.
pub trait LedSink: Send {
    /// Turns on the LEDs whose bits are set in `mask` (bit 0 = RPM1).
    fn set(&mut self, mask: u8) -> io::Result<()>;
    /// Device name, shown in the UI.
    fn name(&self) -> &str;
}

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

/// Converts the current engine speed into an LED mask.
///
/// `rpm_fraction` is RPM / max RPM (0–1); `time_s` drives the flashing.
pub fn led_mask(rpm_fraction: f32, cfg: &crate::config::LedConfig, time_s: f64) -> u8 {
    if rpm_fraction >= cfg.flash_at {
        if cfg.flash_hz <= 0.0 || (time_s * f64::from(cfg.flash_hz)).fract() < 0.5 {
            return ALL_ON;
        }
        return 0;
    }
    let lit = cfg
        .thresholds
        .iter()
        .take_while(|&&t| rpm_fraction >= t)
        .count();
    ((1u16 << lit) - 1) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::LedConfig;

    #[test]
    fn mask_fills_from_first_led() {
        let cfg = LedConfig::default();
        assert_eq!(led_mask(0.0, &cfg, 0.0), 0);
        assert_eq!(led_mask(0.71, &cfg, 0.0), 0b0_0001);
        assert_eq!(led_mask(0.85, &cfg, 0.0), 0b0_0111);
        assert_eq!(led_mask(0.95, &cfg, 0.0), ALL_ON);
    }

    #[test]
    fn mask_flashes_at_redline() {
        let cfg = LedConfig {
            flash_hz: 2.0,
            ..LedConfig::default()
        };
        assert_eq!(led_mask(0.99, &cfg, 0.0), ALL_ON);
        assert_eq!(led_mask(0.99, &cfg, 0.3), 0);
        let steady = LedConfig {
            flash_hz: 0.0,
            ..cfg
        };
        assert_eq!(led_mask(0.99, &steady, 0.3), ALL_ON);
    }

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
