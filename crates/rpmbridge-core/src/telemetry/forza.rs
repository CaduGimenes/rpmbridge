//! "Data Out" format of the Forza games.
//!
//! Every packet starts with the "Sled" section (232 bytes). The "Dash" formats append
//! position, speed, gear, etc. Forza Horizon (4 and 5) inserts 12 extra bytes between the
//! two sections, which shifts the Dash fields.
//!
//! | Size | Game | Dash offset |
//! |---|---|---|
//! | 232 | Sled (any Forza) | no Dash |
//! | 311 | Forza Motorsport 7 (Dash) | 0 |
//! | 324 | Forza Horizon 4/5 | 12 |
//! | 331 | Forza Motorsport (2023) | 0 |

use super::{f32_le, i32_le, Game, Sample};

const IS_RACE_ON: usize = 0;
const ENGINE_MAX_RPM: usize = 8;
const CURRENT_ENGINE_RPM: usize = 16;
/// Speed in m/s, in the Motorsport 7 Dash layout.
const DASH_SPEED: usize = 244;
/// Gear (u8), in the Motorsport 7 Dash layout.
const DASH_GEAR: usize = 307;

pub fn parse(packet: &[u8]) -> Option<Sample> {
    let dash_shift = match packet.len() {
        232 => None,
        311 | 331 => Some(0),
        324 => Some(12),
        _ => return None,
    };

    let race_on = i32_le(packet, IS_RACE_ON)? != 0;
    let max_rpm = f32_le(packet, ENGINE_MAX_RPM)?;
    let rpm = f32_le(packet, CURRENT_ENGINE_RPM)?;

    let (speed_kmh, gear) = match dash_shift {
        Some(shift) => (
            f32_le(packet, DASH_SPEED + shift).map(|ms| ms * 3.6),
            packet.get(DASH_GEAR + shift).map(|&g| gear_from_raw(g)),
        ),
        None => (None, None),
    };

    Some(Sample {
        game: Game::ForzaHorizon5,
        rpm,
        max_rpm,
        gear,
        speed_kmh,
        driving: race_on,
    })
}

/// In Forza, 0 is reverse and values above 10 mean neutral.
fn gear_from_raw(raw: u8) -> i8 {
    match raw {
        0 => -1,
        1..=10 => i8::try_from(raw).unwrap_or(0),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn horizon_packet(race_on: bool, rpm: f32, max_rpm: f32, speed_ms: f32, gear: u8) -> Vec<u8> {
        let mut p = vec![0u8; 324];
        p[IS_RACE_ON..4].copy_from_slice(&i32::from(race_on).to_le_bytes());
        p[ENGINE_MAX_RPM..12].copy_from_slice(&max_rpm.to_le_bytes());
        p[CURRENT_ENGINE_RPM..20].copy_from_slice(&rpm.to_le_bytes());
        p[DASH_SPEED + 12..DASH_SPEED + 16].copy_from_slice(&speed_ms.to_le_bytes());
        p[DASH_GEAR + 12] = gear;
        p
    }

    #[test]
    fn parses_horizon_dash_packet() {
        let s = parse(&horizon_packet(true, 6500.0, 8000.0, 25.0, 3)).expect("valid packet");
        assert_eq!(s.game, Game::ForzaHorizon5);
        assert!((s.rpm - 6500.0).abs() < f32::EPSILON);
        assert!((s.max_rpm - 8000.0).abs() < f32::EPSILON);
        assert!((s.speed_kmh.expect("speed") - 90.0).abs() < 0.01);
        assert_eq!(s.gear, Some(3));
        assert!(s.driving);
    }

    #[test]
    fn paused_game_is_not_driving() {
        let s = parse(&horizon_packet(false, 900.0, 8000.0, 0.0, 11)).expect("valid packet");
        assert!(!s.driving);
        assert_eq!(s.gear, Some(0));
    }

    #[test]
    fn reverse_gear() {
        let s = parse(&horizon_packet(true, 2000.0, 8000.0, 2.0, 0)).expect("valid packet");
        assert_eq!(s.gear, Some(-1));
    }

    #[test]
    fn sled_packet_has_no_dash_fields() {
        let mut p = vec![0u8; 232];
        p[CURRENT_ENGINE_RPM..20].copy_from_slice(&3000.0f32.to_le_bytes());
        let s = parse(&p).expect("valid packet");
        assert!((s.rpm - 3000.0).abs() < f32::EPSILON);
        assert_eq!(s.gear, None);
        assert_eq!(s.speed_kmh, None);
    }

    #[test]
    fn rejects_unknown_sizes() {
        assert!(parse(&[0u8; 100]).is_none());
        assert!(parse(&[]).is_none());
    }
}
