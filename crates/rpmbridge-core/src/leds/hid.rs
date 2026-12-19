//! RPM LEDs through raw HID reports, used on Windows where there's no `hid-lg4ff` driver.
//!
//! The wheel takes the same 7-byte output report the Linux driver sends
//! (`lg4ff_set_leds`): `F8 12 <mask> 00 00 00 00`, with bit 0 of the mask being RPM1.

use super::LED_COUNT;

/// Logitech's USB vendor ID.
pub const LOGITECH_VID: u16 = 0x046d;

/// Wheels with RPM LEDs, by USB product ID.
pub const WHEELS: [(u16, &str); 2] = [(0xc24f, "Logitech G29"), (0xc29b, "Logitech G27")];

/// Output report that sets the LEDs, prefixed with report ID 0 as HID write APIs expect.
pub fn led_report(mask: u8) -> [u8; 8] {
    [0x00, 0xf8, 0x12, mask & ((1 << LED_COUNT) - 1), 0, 0, 0, 0]
}

/// Name of a supported wheel, or `None` if the device has no RPM LEDs.
pub fn wheel_name(vendor_id: u16, product_id: u16) -> Option<&'static str> {
    if vendor_id != LOGITECH_VID {
        return None;
    }
    WHEELS
        .iter()
        .find(|(pid, _)| *pid == product_id)
        .map(|(_, name)| *name)
}

#[cfg(windows)]
pub use windows::HidLeds;

#[cfg(windows)]
mod windows {
    use std::io;

    use hidapi::{HidApi, HidDevice};

    use super::{led_report, wheel_name};
    use crate::leds::LedSink;

    /// The LEDs of one wheel, opened as a HID device.
    pub struct HidLeds {
        device: HidDevice,
        name: &'static str,
        current: Option<u8>,
    }

    impl HidLeds {
        /// Opens the first connected wheel that has RPM LEDs. A wheel shows up as several HID
        /// interfaces and some can't be opened, so failures only count if nothing opens.
        pub fn discover() -> io::Result<Option<Self>> {
            let api = HidApi::new().map_err(io::Error::other)?;
            let mut error = None;
            for info in api.device_list() {
                let Some(name) = wheel_name(info.vendor_id(), info.product_id()) else {
                    continue;
                };
                match info.open_device(&api) {
                    Ok(device) => {
                        return Ok(Some(Self {
                            device,
                            name,
                            current: None,
                        }))
                    }
                    Err(e) => error = Some(io::Error::other(e)),
                }
            }
            error.map_or(Ok(None), Err)
        }
    }

    impl LedSink for HidLeds {
        fn set(&mut self, mask: u8) -> io::Result<()> {
            // One report sets all LEDs; skip it when nothing changed.
            if self.current == Some(mask) {
                return Ok(());
            }
            self.current = None;
            self.device
                .write(&led_report(mask))
                .map_err(io::Error::other)?;
            self.current = Some(mask);
            Ok(())
        }

        fn name(&self) -> &str {
            self.name
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_matches_the_kernel_driver() {
        assert_eq!(led_report(0b0_0101), [0, 0xf8, 0x12, 0b0_0101, 0, 0, 0, 0]);
        // Bits above the 5 LEDs are dropped.
        assert_eq!(led_report(0xff)[3], 0b1_1111);
    }

    #[test]
    fn recognizes_only_wheels_with_leds() {
        assert_eq!(wheel_name(0x046d, 0xc24f), Some("Logitech G29"));
        assert_eq!(wheel_name(0x046d, 0xc29b), Some("Logitech G27"));
        assert_eq!(wheel_name(0x046d, 0xc262), None); // G920
        assert_eq!(wheel_name(0x1234, 0xc24f), None);
    }
}
