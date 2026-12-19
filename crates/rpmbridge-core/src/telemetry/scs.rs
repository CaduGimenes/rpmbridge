//! Euro Truck Simulator 2 and American Truck Simulator.
//!
//! These games have no UDP telemetry of their own: they expose it to plugins through the SCS
//! telemetry SDK. The `rpmbridge-scs` plugin reads it inside the game and sends this packet to
//! the app (20 bytes, little-endian):
//!
//! | Offset | Type    | Field                                  |
//! | ------ | ------- | -------------------------------------- |
//! | 0      | `[u8;4]`| magic `RPMB`                           |
//! | 4      | `u8`    | format version (1)                     |
//! | 5      | `u8`    | game: 1 = ETS2, 2 = ATS                |
//! | 6      | `u8`    | flags: bit 0 = driving (not paused)    |
//! | 7      | `i8`    | gear: < 0 reverse, 0 neutral           |
//! | 8      | `f32`   | engine RPM                             |
//! | 12     | `f32`   | RPM limit of the truck                 |
//! | 16     | `f32`   | speed in m/s (negative when reversing) |

use super::{f32_le, Game, Sample};

pub const PACKET_LEN: usize = 20;
const MAGIC: &[u8; 4] = b"RPMB";
const VERSION: u8 = 1;
const FLAG_DRIVING: u8 = 1;

/// Which SCS game sent the packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScsGame {
    Ets2 = 1,
    Ats = 2,
}

impl ScsGame {
    /// From the `game_id` the SDK reports.
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "eut2" => Some(Self::Ets2),
            "ats" => Some(Self::Ats),
            _ => None,
        }
    }
}

/// What the plugin knows at the end of a game frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TruckState {
    pub game: ScsGame,
    pub driving: bool,
    pub gear: i32,
    pub rpm: f32,
    pub max_rpm: f32,
    pub speed_ms: f32,
}

pub fn encode(state: &TruckState) -> [u8; PACKET_LEN] {
    let mut p = [0u8; PACKET_LEN];
    p[..4].copy_from_slice(MAGIC);
    p[4] = VERSION;
    p[5] = state.game as u8;
    p[6] = if state.driving { FLAG_DRIVING } else { 0 };
    let gear = i8::try_from(state.gear.clamp(i8::MIN.into(), i8::MAX.into())).unwrap_or_default();
    p[7] = gear.to_le_bytes()[0];
    p[8..12].copy_from_slice(&state.rpm.to_le_bytes());
    p[12..16].copy_from_slice(&state.max_rpm.to_le_bytes());
    p[16..20].copy_from_slice(&state.speed_ms.to_le_bytes());
    p
}

pub fn parse(packet: &[u8]) -> Option<Sample> {
    if packet.len() < PACKET_LEN || &packet[..4] != MAGIC || packet[4] != VERSION {
        return None;
    }
    let max_rpm = f32_le(packet, 12)?;
    Some(Sample {
        game: Game::TruckSimulator,
        rpm: f32_le(packet, 8)?,
        max_rpm,
        gear: Some(i8::from_le_bytes([packet[7]])),
        speed_kmh: Some(f32_le(packet, 16)?.abs() * 3.6),
        // No RPM limit means no truck is configured yet.
        driving: packet[6] & FLAG_DRIVING != 0 && max_rpm > 0.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> TruckState {
        TruckState {
            game: ScsGame::Ets2,
            driving: true,
            gear: 7,
            rpm: 1650.0,
            max_rpm: 2500.0,
            speed_ms: 20.0,
        }
    }

    #[test]
    fn round_trips() {
        let s = parse(&encode(&state())).expect("valid packet");
        assert_eq!(s.game, Game::TruckSimulator);
        assert!((s.rpm - 1650.0).abs() < f32::EPSILON);
        assert!((s.max_rpm - 2500.0).abs() < f32::EPSILON);
        assert_eq!(s.gear, Some(7));
        assert!((s.speed_kmh.expect("speed") - 72.0).abs() < 0.01);
        assert!(s.driving);
    }

    #[test]
    fn reverse_and_pause() {
        let s = parse(&encode(&TruckState {
            gear: -2,
            speed_ms: -3.0,
            driving: false,
            ..state()
        }))
        .expect("valid packet");
        assert_eq!(s.gear, Some(-2));
        assert!(s.speed_kmh.expect("speed") > 0.0);
        assert!(!s.driving);
    }

    #[test]
    fn rejects_other_packets() {
        let mut p = encode(&state());
        assert!(parse(&p[..10]).is_none());
        p[0] = b'X';
        assert!(parse(&p).is_none());
        assert!(parse(&[0u8; 324]).is_none());
    }

    #[test]
    fn no_truck_means_not_driving() {
        let s = parse(&encode(&TruckState {
            max_rpm: 0.0,
            ..state()
        }))
        .expect("valid packet");
        assert!(!s.driving);
    }

    #[test]
    fn game_ids() {
        assert_eq!(ScsGame::from_id("eut2"), Some(ScsGame::Ets2));
        assert_eq!(ScsGame::from_id("ats"), Some(ScsGame::Ats));
        assert_eq!(ScsGame::from_id("other"), None);
    }
}
