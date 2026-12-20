//! Configuration persisted at `~/.config/rpmbridge/config.json`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::telemetry::Game;

/// Default listen address: only accepts telemetry from this machine.
pub const LOCALHOST: &str = "127.0.0.1";
/// Address used to accept telemetry from other devices on the network (Xbox, another PC).
pub const ANY_ADDRESS: &str = "0.0.0.0";
/// Follow the system language.
pub const AUTO_LANGUAGE: &str = "auto";
/// Languages the UI ships with.
pub const LANGUAGES: [&str; 2] = ["en", "pt-BR"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub forza: ListenerConfig,
    pub dirt_rally2: ListenerConfig,
    /// ETS2 and ATS. The plugin reads this port from this file when the game starts.
    pub truck_simulator: ListenerConfig,
    /// Port the game broadcasts to (Project CARS 2 protocol).
    pub ams2: ListenerConfig,
    /// Port of the game's telemetry server, which the app connects to.
    pub assetto_corsa: ListenerConfig,
    /// Accept packets from the local network, not only from `127.0.0.1`.
    pub accept_from_network: bool,
    pub leds: LedConfig,
    /// UI language: `"auto"` follows the system, otherwise one of [`LANGUAGES`].
    pub language: String,
    /// Look for a new release when the app starts.
    pub check_updates: bool,
}

/// Missing fields in the file get their defaults: enabled, and port `0`, which
/// [`Config::sanitized`] replaces with the game's default port.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListenerConfig {
    pub enabled: bool,
    pub port: u16,
}

impl Default for ListenerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            port: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LedConfig {
    pub enabled: bool,
    /// Fraction of the max RPM at which each of the 5 LEDs lights up (ascending).
    pub thresholds: [f32; 5],
    /// Fraction of the max RPM from which all LEDs flash (time to shift up).
    pub flash_at: f32,
    /// Flash frequency in Hz. `0` keeps them all steadily on.
    pub flash_hz: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            forza: ListenerConfig {
                enabled: true,
                port: 5300,
            },
            dirt_rally2: ListenerConfig {
                enabled: true,
                port: 20777,
            },
            truck_simulator: ListenerConfig {
                enabled: true,
                port: 20900,
            },
            ams2: ListenerConfig {
                enabled: true,
                port: 5606,
            },
            assetto_corsa: ListenerConfig {
                enabled: true,
                port: 9996,
            },
            accept_from_network: false,
            leds: LedConfig::default(),
            language: AUTO_LANGUAGE.into(),
            check_updates: true,
        }
    }
}

impl Default for LedConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            thresholds: [0.45, 0.57, 0.70, 0.82, 0.94],
            flash_at: 0.97,
            flash_hz: 8.0,
        }
    }
}

impl Config {
    /// Default path of the configuration file.
    pub fn default_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("rpmbridge")
            .join("config.json")
    }

    /// Reads the configuration, falling back to defaults if the file is missing or invalid.
    pub fn load_or_default(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .unwrap_or_default()
            .sanitized()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        // Write to a temp file and rename it, so a crash can't leave a corrupted file.
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(tmp, path)
    }

    pub fn listener(&self, game: Game) -> &ListenerConfig {
        match game {
            Game::ForzaHorizon5 => &self.forza,
            Game::DirtRally2 => &self.dirt_rally2,
            Game::TruckSimulator => &self.truck_simulator,
            Game::Automobilista2 => &self.ams2,
            Game::AssettoCorsa => &self.assetto_corsa,
        }
    }

    pub fn bind_address(&self) -> &'static str {
        if self.accept_from_network {
            ANY_ADDRESS
        } else {
            LOCALHOST
        }
    }

    /// Fixes out-of-range values (coming from the UI or a hand-edited file).
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        let defaults = Self::default();
        if self.forza.port == 0 {
            self.forza.port = defaults.forza.port;
        }
        if self.dirt_rally2.port == 0 {
            self.dirt_rally2.port = defaults.dirt_rally2.port;
        }
        if self.truck_simulator.port == 0 {
            self.truck_simulator.port = defaults.truck_simulator.port;
        }
        if self.ams2.port == 0 {
            self.ams2.port = defaults.ams2.port;
        }
        if self.assetto_corsa.port == 0 {
            self.assetto_corsa.port = defaults.assetto_corsa.port;
        }

        if !LANGUAGES.contains(&self.language.as_str()) {
            self.language = AUTO_LANGUAGE.into();
        }

        let leds = &mut self.leds;
        for t in &mut leds.thresholds {
            *t = if t.is_finite() {
                t.clamp(0.0, 1.0)
            } else {
                1.0
            };
        }
        leds.thresholds.sort_by(f32::total_cmp);
        leds.flash_at = if leds.flash_at.is_finite() {
            leds.flash_at.clamp(0.0, 1.0)
        } else {
            LedConfig::default().flash_at
        };
        leds.flash_hz = if leds.flash_hz.is_finite() {
            leds.flash_hz.clamp(0.0, 30.0)
        } else {
            LedConfig::default().flash_hz
        };
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_in_missing_listener_fields() {
        let dir = std::env::temp_dir().join(format!("rpmbridge-config-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("create");
        let path = dir.join("config.json");
        fs::write(
            &path,
            r#"{"forza": {"enabled": false}, "ams2": {"port": 6000}, "language": "pt-BR"}"#,
        )
        .expect("write");
        let c = Config::load_or_default(&path);
        assert_eq!(
            c.forza,
            ListenerConfig {
                enabled: false,
                port: 5300
            }
        );
        assert_eq!(
            c.ams2,
            ListenerConfig {
                enabled: true,
                port: 6000
            }
        );
        assert_eq!(c.language, "pt-BR");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sanitize_sorts_and_clamps() {
        let mut c = Config::default();
        c.leds.thresholds = [0.9, 0.5, 2.0, f32::NAN, -1.0];
        c.leds.flash_hz = 100.0;
        c.forza.port = 0;
        c.language = "klingon".into();
        let c = c.sanitized();
        assert_eq!(c.language, AUTO_LANGUAGE);
        assert_eq!(c.leds.thresholds, [0.0, 0.5, 0.9, 1.0, 1.0]);
        assert!((c.leds.flash_hz - 30.0).abs() < f32::EPSILON);
        assert_eq!(c.forza.port, 5300);
    }

    #[test]
    fn partial_file_uses_defaults_for_missing_fields() {
        let c: Config = serde_json::from_str(r#"{"accept_from_network": true}"#).expect("json");
        assert!(c.accept_from_network);
        assert_eq!(c.dirt_rally2.port, 20777);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!("rpmbridge-cfg-{}", std::process::id()));
        let path = dir.join("config.json");
        let mut c = Config::default();
        c.forza.port = 9999;
        c.save(&path).expect("save");
        assert_eq!(Config::load_or_default(&path), c);
        fs::remove_dir_all(dir).ok();
    }
}
