//! Automobilista 2, with the in-game UDP protocol set to "Project CARS 2".
//!
//! The game broadcasts several packet types on port 5606; only the car physics packet
//! (`sTelemetryData`, type 0, 556 bytes, packed) carries what's needed here:
//!
//! | Offset | Type  | Field                                                    |
//! | ------ | ----- | -------------------------------------------------------- |
//! | 10     | `u8`  | packet type (0 = car physics)                            |
//! | 36     | `f32` | speed, m/s                                               |
//! | 40     | `u16` | RPM                                                      |
//! | 42     | `u16` | max RPM                                                  |
//! | 45     | `u8`  | gear in the low 4 bits (15 = reverse), gear count above  |

use super::{f32_le, Game, Sample};

pub const PACKET_LEN: usize = 556;
const PACKET_TYPE: usize = 10;
const CAR_PHYSICS: u8 = 0;
const SPEED_MS: usize = 36;
const RPM: usize = 40;
const MAX_RPM: usize = 42;
const GEAR_NUM_GEARS: usize = 45;

fn u16_le(buf: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        buf.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

pub fn parse(packet: &[u8]) -> Option<Sample> {
    if packet.len() < PACKET_LEN || packet[PACKET_TYPE] != CAR_PHYSICS {
        return None;
    }
    let max_rpm = f32::from(u16_le(packet, MAX_RPM)?);
    let gear = match packet[GEAR_NUM_GEARS] & 0x0f {
        15 => -1,
        g => i8::try_from(g).unwrap_or(0),
    };
    Some(Sample {
        game: Game::Automobilista2,
        rpm: f32::from(u16_le(packet, RPM)?),
        max_rpm,
        gear: Some(gear),
        speed_kmh: Some(f32_le(packet, SPEED_MS)?.abs() * 3.6),
        // Menus report no car, so no max RPM.
        driving: max_rpm > 0.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(kind: u8, rpm: u16, max_rpm: u16, gear: u8, speed_ms: f32) -> Vec<u8> {
        let mut p = vec![0u8; PACKET_LEN];
        p[PACKET_TYPE] = kind;
        p[SPEED_MS..SPEED_MS + 4].copy_from_slice(&speed_ms.to_le_bytes());
        p[RPM..RPM + 2].copy_from_slice(&rpm.to_le_bytes());
        p[MAX_RPM..MAX_RPM + 2].copy_from_slice(&max_rpm.to_le_bytes());
        p[GEAR_NUM_GEARS] = gear;
        p
    }

    #[test]
    fn parses_car_physics() {
        // 3rd of 6 gears.
        let s = parse(&packet(0, 6200, 7500, 0x63, 30.0)).expect("car physics");
        assert_eq!(s.game, Game::Automobilista2);
        assert!((s.rpm - 6200.0).abs() < f32::EPSILON);
        assert!((s.max_rpm - 7500.0).abs() < f32::EPSILON);
        assert_eq!(s.gear, Some(3));
        assert!((s.speed_kmh.expect("speed") - 108.0).abs() < 0.01);
        assert!(s.driving);
    }

    #[test]
    fn reverse_neutral_and_menus() {
        assert_eq!(
            parse(&packet(0, 900, 7500, 0x6f, 0.0)).expect("p").gear,
            Some(-1)
        );
        assert_eq!(
            parse(&packet(0, 900, 7500, 0x60, 0.0)).expect("p").gear,
            Some(0)
        );
        assert!(!parse(&packet(0, 0, 0, 0, 0.0)).expect("p").driving);
    }

    #[test]
    fn ignores_other_packets() {
        assert!(parse(&packet(4, 6200, 7500, 0x63, 30.0)).is_none());
        assert!(parse(&[0u8; 24]).is_none());
    }
}
