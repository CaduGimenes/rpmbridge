//! RPM Bridge core: receives game telemetry over UDP and drives the RPM LEDs of
//! Logitech wheels through the kernel's sysfs interface.
//!
//! Nothing here depends on the GUI, so everything can be tested without Tauri.

pub mod config;
pub mod engine;
pub mod leds;
pub mod problem;
pub mod telemetry;
pub mod udev;
