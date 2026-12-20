//! RPM LEDs of Logitech wheels.
//!
//! On Linux they're driven through the kernel driver's sysfs files ([`SysfsLeds`]); on Windows
//! through raw HID reports ([`hid`]), using the same command the kernel driver sends.

pub mod hid;
// sysfs only exists on Linux (and its LED names, with `::`, aren't valid Windows paths).
#[cfg(not(windows))]
mod sysfs;

use std::io;

#[cfg(not(windows))]
pub use sysfs::{SysfsLeds, SYSFS_LEDS};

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

/// Finds a wheel with RPM LEDs using this platform's backend.
pub fn discover() -> io::Result<Option<Box<dyn LedSink>>> {
    #[cfg(windows)]
    let found = hid::HidLeds::discover()?.map(|l| Box::new(l) as Box<dyn LedSink>);
    #[cfg(not(windows))]
    let found = SysfsLeds::discover()?.map(|l| Box::new(l) as Box<dyn LedSink>);
    Ok(found)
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
        assert_eq!(led_mask(0.44, &cfg, 0.0), 0);
        assert_eq!(led_mask(0.46, &cfg, 0.0), 0b0_0001);
        assert_eq!(led_mask(0.75, &cfg, 0.0), 0b0_0111);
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
}
