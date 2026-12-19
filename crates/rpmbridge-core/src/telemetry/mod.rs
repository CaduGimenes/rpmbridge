//! Telemetry formats of the supported games.

pub mod dirt_rally2;
pub mod forza;
pub mod scs;

use serde::Serialize;

/// Games with supported telemetry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Game {
    ForzaHorizon5,
    DirtRally2,
    /// Euro Truck Simulator 2 and American Truck Simulator, through the `rpmbridge-scs` plugin.
    TruckSimulator,
}

impl Game {
    pub const ALL: [Self; 3] = [Self::ForzaHorizon5, Self::DirtRally2, Self::TruckSimulator];

    pub fn label(self) -> &'static str {
        match self {
            Self::ForzaHorizon5 => "Forza Horizon 5",
            Self::DirtRally2 => "DiRT Rally 2.0",
            Self::TruckSimulator => "Euro Truck Simulator 2 / American Truck Simulator",
        }
    }

    /// Parses a UDP packet in this game's format.
    pub fn parse(self, packet: &[u8]) -> Option<Sample> {
        match self {
            Self::ForzaHorizon5 => forza::parse(packet),
            Self::DirtRally2 => dirt_rally2::parse(packet),
            Self::TruckSimulator => scs::parse(packet),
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
