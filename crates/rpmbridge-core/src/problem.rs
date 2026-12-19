//! Problems reported to the UI as codes, so the UI can show them in the user's language.

use std::io;

use serde::Serialize;

/// Serialized as `{"code": "...", "detail": "..."}`; `detail` only exists for the
/// variants that carry the underlying OS error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "code", content = "detail", rename_all = "snake_case")]
pub enum Problem {
    /// No wheel exposing RPM LEDs was found.
    WheelNotFound,
    /// The LED files exist but aren't writable (udev rule missing).
    LedPermissionDenied,
    /// The wheel went away while writing to it.
    WheelDisconnected,
    LedIo(String),
    PortInUse,
    PortPermissionDenied,
    BindFailed(String),
    ConfigSaveFailed(String),
    /// `pkexec` isn't installed, so the udev rule must be installed by hand.
    PkexecMissing,
    /// The user closed the password prompt.
    UdevInstallCancelled,
    UdevInstallFailed(String),
    UpdateCheckFailed(String),
    UpdateInstallFailed(String),
    /// Only the AppImage and the Windows install can replace themselves; the Linux tarball must
    /// be updated by hand.
    UpdateUnsupported,
    /// No ETS2/ATS install was found in the Steam libraries.
    TruckGameNotFound,
    ScsPluginInstallFailed(String),
    /// A running game has the plugin loaded, so it can't be replaced (Windows).
    ScsPluginInUse,
    /// No Assetto Corsa install was found in the Steam libraries.
    AssettoCorsaNotFound,
    AcAppInstallFailed(String),
    /// Assetto Corsa is sending data, but the in-game app isn't reporting the rev limit.
    AcRevLimitMissing,
}

impl Problem {
    pub fn from_led_error(e: &io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::PermissionDenied => Self::LedPermissionDenied,
            io::ErrorKind::NotFound => Self::WheelDisconnected,
            _ => Self::LedIo(e.to_string()),
        }
    }

    pub fn from_bind_error(e: &io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::AddrInUse => Self::PortInUse,
            io::ErrorKind::PermissionDenied => Self::PortPermissionDenied,
            _ => Self::BindFailed(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_as_code_and_detail() {
        let json = |p: &Problem| serde_json::to_string(p).expect("serialize");
        assert_eq!(
            json(&Problem::WheelNotFound),
            r#"{"code":"wheel_not_found"}"#
        );
        assert_eq!(
            json(&Problem::BindFailed("boom".into())),
            r#"{"code":"bind_failed","detail":"boom"}"#
        );
    }

    #[test]
    fn maps_io_errors() {
        let err = |k| io::Error::from(k);
        assert_eq!(
            Problem::from_bind_error(&err(io::ErrorKind::AddrInUse)),
            Problem::PortInUse
        );
        assert_eq!(
            Problem::from_led_error(&err(io::ErrorKind::PermissionDenied)),
            Problem::LedPermissionDenied
        );
    }
}
