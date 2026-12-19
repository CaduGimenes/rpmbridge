//! Telemetry formats of the supported games.

pub mod ams2;
pub mod assetto_corsa;
pub mod dirt_rally2;
pub mod forza;
pub mod scs;

use std::net::{SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;

/// Games with supported telemetry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Game {
    ForzaHorizon5,
    DirtRally2,
    /// Euro Truck Simulator 2 and American Truck Simulator, through the `rpmbridge-scs` plugin.
    TruckSimulator,
    Automobilista2,
    /// The original Assetto Corsa (2014).
    AssettoCorsa,
}

/// How the app gets a game's packets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// Listens on the configured port; the game sends to it.
    Listen,
    /// Like `Listen`, but on every interface: the game broadcasts, and broadcasts never reach a
    /// socket bound to `127.0.0.1`.
    ListenBroadcast,
    /// The game is the server on the configured port of this machine; the app connects to it.
    Connect,
}

/// Turns a game's packets into samples, keeping whatever state the game's protocol needs.
pub trait Session: Send {
    /// Handles one packet and returns a sample if it carried telemetry.
    fn packet(&mut self, packet: &[u8], socket: &UdpSocket, now: Instant) -> Option<Sample>;
    /// Called a few times per second, also when no packet arrives.
    fn tick(&mut self, _socket: &UdpSocket, _now: Instant) {}
    /// Called before the socket is closed.
    fn close(&mut self, _socket: &UdpSocket) {}
}

/// Games whose every packet stands alone.
struct Stateless(Game);

impl Session for Stateless {
    fn packet(&mut self, packet: &[u8], _: &UdpSocket, _: Instant) -> Option<Sample> {
        self.0.parse(packet)
    }
}

impl Game {
    pub const ALL: [Self; 5] = [
        Self::ForzaHorizon5,
        Self::DirtRally2,
        Self::TruckSimulator,
        Self::Automobilista2,
        Self::AssettoCorsa,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::ForzaHorizon5 => "Forza Horizon 5",
            Self::DirtRally2 => "DiRT Rally 2.0",
            Self::TruckSimulator => "Euro Truck Simulator 2 / American Truck Simulator",
            Self::Automobilista2 => "Automobilista 2",
            Self::AssettoCorsa => "Assetto Corsa",
        }
    }

    pub fn transport(self) -> Transport {
        match self {
            Self::Automobilista2 => Transport::ListenBroadcast,
            Self::AssettoCorsa => Transport::Connect,
            _ => Transport::Listen,
        }
    }

    /// A session for one listener. `server` is the game's address for [`Transport::Connect`].
    pub fn session(self, server: SocketAddr) -> Box<dyn Session> {
        match self {
            Self::AssettoCorsa => {
                let games = crate::steam::find_apps(
                    &crate::steam::steam_roots(),
                    &[assetto_corsa::GAME_FOLDER],
                );
                Box::new(assetto_corsa::Session::new(
                    server,
                    Some(learned_rpm_path()),
                    assetto_corsa::car_files(&games),
                ))
            }
            _ => Box::new(Stateless(self)),
        }
    }

    /// Parses a UDP packet in this game's format. Games that need a [`Session`] (Assetto Corsa)
    /// return `None`.
    pub fn parse(self, packet: &[u8]) -> Option<Sample> {
        match self {
            Self::ForzaHorizon5 => forza::parse(packet),
            Self::DirtRally2 => dirt_rally2::parse(packet),
            Self::TruckSimulator => scs::parse(packet),
            Self::Automobilista2 => ams2::parse(packet),
            Self::AssettoCorsa => None,
        }
    }
}

/// A telemetry reading, normalized across games.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Sample {
    pub game: Game,
    /// Current engine speed, in RPM.
    pub rpm: f32,
    /// Maximum engine speed (rev limiter), in RPM.
    pub max_rpm: f32,
    /// Gear: `-1` = reverse, `0` = neutral, `1..` = forward gears.
    pub gear: Option<i8>,
    pub speed_kmh: Option<f32>,
    /// `false` while the game is in a menu/paused and the LEDs should be off.
    pub driving: bool,
}

impl Sample {
    /// Current RPM as a fraction of the maximum, between 0 and 1.
    pub fn rpm_fraction(&self) -> f32 {
        if self.max_rpm > 0.0 && self.rpm.is_finite() {
            (self.rpm / self.max_rpm).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

/// Where the max RPM learned per Assetto Corsa car is kept, next to the config file.
fn learned_rpm_path() -> PathBuf {
    crate::config::Config::default_path().with_file_name("assetto_corsa_rpm.json")
}

pub(crate) fn f32_le(buf: &[u8], offset: usize) -> Option<f32> {
    let bytes = buf.get(offset..offset + 4)?;
    Some(f32::from_le_bytes(bytes.try_into().ok()?))
}

pub(crate) fn i32_le(buf: &[u8], offset: usize) -> Option<i32> {
    let bytes = buf.get(offset..offset + 4)?;
    Some(i32::from_le_bytes(bytes.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(rpm: f32, max_rpm: f32) -> Sample {
        Sample {
            game: Game::ForzaHorizon5,
            rpm,
            max_rpm,
            gear: None,
            speed_kmh: None,
            driving: true,
        }
    }

    #[test]
    fn rpm_fraction_is_clamped() {
        assert!((sample(4000.0, 8000.0).rpm_fraction() - 0.5).abs() < f32::EPSILON);
        assert!((sample(9000.0, 8000.0).rpm_fraction() - 1.0).abs() < f32::EPSILON);
        assert!(sample(1000.0, 0.0).rpm_fraction().abs() < f32::EPSILON);
        assert!(sample(f32::NAN, 8000.0).rpm_fraction().abs() < f32::EPSILON);
    }
}
