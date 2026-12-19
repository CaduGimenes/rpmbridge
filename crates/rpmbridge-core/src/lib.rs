//! RPM Bridge core: receives game telemetry over UDP and drives the RPM LEDs of
//! Logitech wheels (sysfs on Linux, raw HID on Windows).
//!
//! Nothing here depends on the GUI, so everything can be tested without Tauri.

pub mod config;
pub mod engine;
pub mod files;
pub mod leds;
pub mod problem;
pub mod scs_plugin;
pub mod steam;
pub mod telemetry;
pub mod udev;
