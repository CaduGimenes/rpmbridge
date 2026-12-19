//! DiRT Rally 2.0 UDP telemetry (legacy Codemasters format, `extradata="3"`).
//!
//! The packet is a sequence of 66 little-endian `f32` values (264 bytes). Engine speeds are
//! divided by 10.

use super::{f32_le, Game, Sample};

/// Minimum size: 66 fields with `extradata="3"`.
pub const PACKET_LEN: usize = 66 * 4;

const SPEED_MS: usize = 7;
const GEAR: usize = 33;
const ENGINE_RATE: usize = 37;
const MAX_RPM: usize = 63;

fn field(packet: &[u8], index: usize) -> Option<f32> {
    f32_le(packet, index * 4)
}

pub fn parse(packet: &[u8]) -> Option<Sample> {
    if packet.len() < PACKET_LEN {
        return None;
    }

    let rpm = field(packet, ENGINE_RATE)? * 10.0;
    let max_rpm = field(packet, MAX_RPM)? * 10.0;
    let speed_kmh = field(packet, SPEED_MS)? * 3.6;
    let gear = gear_from_raw(field(packet, GEAR)?);

    Some(Sample {
        game: Game::DirtRally2,
        rpm,
        max_rpm,
        gear: Some(gear),
        speed_kmh: Some(speed_kmh),
        // The game only sends packets while driving; no max RPM means no car is loaded.
        driving: max_rpm > 0.0,
    })
}

/// 0 is neutral; reverse shows up as 10 (or -1 in some versions).
fn gear_from_raw(raw: f32) -> i8 {
    let g = raw.round();
    if g < 0.0 || (g - 10.0).abs() < f32::EPSILON {
        -1
    } else {
        g.clamp(0.0, 9.0) as i8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(fields: &[(usize, f32)]) -> Vec<u8> {
        let mut p = vec![0u8; PACKET_LEN];
        for &(i, v) in fields {
            p[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        p
    }

    #[test]
    fn parses_packet() {
        let p = packet(&[
            (ENGINE_RATE, 650.0),
            (MAX_RPM, 800.0),
            (SPEED_MS, 20.0),
            (GEAR, 4.0),
        ]);
        let s = parse(&p).expect("valid packet");
        assert_eq!(s.game, Game::DirtRally2);
        assert!((s.rpm - 6500.0).abs() < f32::EPSILON);
        assert!((s.max_rpm - 8000.0).abs() < f32::EPSILON);
        assert!((s.speed_kmh.expect("speed") - 72.0).abs() < 0.01);
        assert_eq!(s.gear, Some(4));
        assert!(s.driving);
    }

    #[test]
    fn reverse_and_neutral() {
        assert_eq!(gear_from_raw(10.0), -1);
        assert_eq!(gear_from_raw(-1.0), -1);
        assert_eq!(gear_from_raw(0.0), 0);
    }

    #[test]
    fn rejects_short_packets() {
        assert!(parse(&[0u8; 256]).is_none());
    }

    #[test]
    fn no_car_is_not_driving() {
        assert!(!parse(&packet(&[])).expect("valid packet").driving);
    }
}
