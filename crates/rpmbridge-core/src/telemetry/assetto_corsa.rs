//! Assetto Corsa (the original) Remote Telemetry, a UDP server inside the game on port 9996.
//!
//! The client has to ask for data: it sends a handshake, gets back the car and track names, then
//! subscribes to updates and receives an `RTCarInfo` packet (328 bytes) every physics step.
//!
//! | Offset | Type  | `RTCarInfo` field                     |
//! | ------ | ----- | ------------------------------------- |
//! | 8      | `f32` | speed, km/h                           |
//! | 68     | `f32` | engine RPM                            |
//! | 76     | `i32` | gear: 0 = reverse, 1 = neutral, 2 = 1st |
//!
//! The protocol has no max RPM, so it's learned per car (the highest RPM seen) and kept in a
//! file, so each car only needs to reach its rev limiter once.

use std::collections::BTreeMap;
use std::fs;
use std::net::{SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::{f32_le, i32_le, Game, Sample};

pub const CAR_INFO_LEN: usize = 328;
/// Handshake responses: the car and track names are UTF-16 (408 bytes); older docs show
/// 1-byte strings (208 bytes), so both are accepted.
const RESPONSE_UTF16_LEN: usize = 408;
const RESPONSE_CHAR_LEN: usize = 208;

const SPEED_KMH: usize = 8;
const ENGINE_RPM: usize = 68;
const GEAR: usize = 76;

const OP_HANDSHAKE: i32 = 0;
const OP_SUBSCRIBE_UPDATE: i32 = 1;
const OP_DISMISS: i32 = 3;

/// How often to retry the handshake while the game isn't answering.
const RETRY_INTERVAL: Duration = Duration::from_secs(2);
/// No data for this long means the session ended (game closed, back to the menu).
const DATA_TIMEOUT: Duration = Duration::from_secs(3);
const SAVE_INTERVAL: Duration = Duration::from_secs(5);

fn request(operation: i32) -> [u8; 12] {
    let mut p = [0u8; 12];
    p[..4].copy_from_slice(&1i32.to_le_bytes()); // identifier, unused by the game
    p[4..8].copy_from_slice(&1i32.to_le_bytes()); // version
    p[8..].copy_from_slice(&operation.to_le_bytes());
    p
}

/// Car name from a handshake response.
pub fn car_name(response: &[u8]) -> Option<String> {
    let name = if response.len() >= RESPONSE_UTF16_LEN {
        let units: Vec<u16> = response[..100]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&u| u != 0)
            .collect();
        String::from_utf16_lossy(&units)
    } else if response.len() >= RESPONSE_CHAR_LEN {
        let bytes: Vec<u8> = response[..50]
            .iter()
            .copied()
            .take_while(|&b| b != 0)
            .collect();
        String::from_utf8_lossy(&bytes).into_owned()
    } else {
        return None;
    };
    Some(name.trim().to_owned())
}

/// Reads an `RTCarInfo` packet: (RPM, gear, km/h).
pub fn car_info(packet: &[u8]) -> Option<(f32, i8, f32)> {
    if packet.len() != CAR_INFO_LEN {
        return None;
    }
    let gear = match i32_le(packet, GEAR)? {
        0 => -1,
        g => i8::try_from(g - 1).unwrap_or(0),
    };
    Some((
        f32_le(packet, ENGINE_RPM)?,
        gear,
        f32_le(packet, SPEED_KMH)?,
    ))
}

/// The highest RPM seen per car, saved as JSON.
struct LearnedRpm {
    path: Option<PathBuf>,
    cars: BTreeMap<String, f32>,
    dirty: bool,
    last_save: Option<Instant>,
}

impl LearnedRpm {
    fn load(path: Option<PathBuf>) -> Self {
        let cars = path
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self {
            path,
            cars,
            dirty: false,
            last_save: None,
        }
    }

    fn max(&self, car: &str) -> f32 {
        self.cars.get(car).copied().unwrap_or(0.0)
    }

    /// Records `rpm` for `car` and returns the max RPM to use.
    fn observe(&mut self, car: &str, rpm: f32) -> f32 {
        let known = self.max(car);
        if rpm.is_finite() && rpm > known {
            self.cars.insert(car.to_owned(), rpm);
            self.dirty = true;
            return rpm;
        }
        known
    }

    fn save(&mut self, now: Instant, force: bool) {
        let due = self
            .last_save
            .is_none_or(|t| now.duration_since(t) >= SAVE_INTERVAL);
        let Some(path) = &self.path else { return };
        if !self.dirty || !(force || due) {
            return;
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.cars) {
            if let Some(dir) = path.parent() {
                let _ = fs::create_dir_all(dir);
            }
            let _ = fs::write(path, json);
        }
        self.dirty = false;
        self.last_save = Some(now);
    }
}

enum State {
    /// Sending handshakes until the game answers.
    Connecting {
        last_try: Option<Instant>,
    },
    Subscribed {
        car: String,
        last_data: Instant,
    },
}

/// Talks to the game's telemetry server and turns its updates into samples.
pub struct Session {
    server: SocketAddr,
    state: State,
    learned: LearnedRpm,
}

impl Session {
    /// `learned_path` keeps the max RPM learned per car (`None` keeps it only in memory).
    pub fn new(server: SocketAddr, learned_path: Option<PathBuf>) -> Self {
        Self {
            server,
            state: State::Connecting { last_try: None },
            learned: LearnedRpm::load(learned_path),
        }
    }

    fn send(&self, socket: &UdpSocket, operation: i32) {
        // The game may not be running yet: errors just mean "try again later".
        let _ = socket.send_to(&request(operation), self.server);
    }
}

impl super::Session for Session {
    fn packet(&mut self, packet: &[u8], socket: &UdpSocket, now: Instant) -> Option<Sample> {
        if let Some((rpm, gear, speed_kmh)) = car_info(packet) {
            let State::Subscribed { car, last_data } = &mut self.state else {
                return None;
            };
            *last_data = now;
            let max_rpm = self.learned.observe(car, rpm);
            self.learned.save(now, false);
            return Some(Sample {
                game: Game::AssettoCorsa,
                rpm,
                max_rpm,
                gear: Some(gear),
                speed_kmh: Some(speed_kmh.abs()),
                driving: max_rpm > 0.0,
            });
        }
        if let Some(car) = car_name(packet) {
            self.send(socket, OP_SUBSCRIBE_UPDATE);
            self.state = State::Subscribed {
                car,
                last_data: now,
            };
        }
        None
    }

    fn tick(&mut self, socket: &UdpSocket, now: Instant) {
        match &mut self.state {
            State::Connecting { last_try } => {
                if last_try.is_none_or(|t| now.duration_since(t) >= RETRY_INTERVAL) {
                    *last_try = Some(now);
                    self.send(socket, OP_HANDSHAKE);
                }
            }
            State::Subscribed { last_data, .. } => {
                if now.duration_since(*last_data) >= DATA_TIMEOUT {
                    self.learned.save(now, true);
                    self.state = State::Connecting { last_try: None };
                }
            }
        }
    }

    fn close(&mut self, socket: &UdpSocket) {
        if matches!(self.state, State::Subscribed { .. }) {
            self.send(socket, OP_DISMISS);
        }
        self.learned.save(Instant::now(), true);
    }
}

#[cfg(test)]
mod tests {
    use super::super::Session as _;
    use super::*;

    fn car_info_packet(rpm: f32, gear: i32, kmh: f32) -> Vec<u8> {
        let mut p = vec![0u8; CAR_INFO_LEN];
        p[0] = b'a';
        p[SPEED_KMH..SPEED_KMH + 4].copy_from_slice(&kmh.to_le_bytes());
        p[ENGINE_RPM..ENGINE_RPM + 4].copy_from_slice(&rpm.to_le_bytes());
        p[GEAR..GEAR + 4].copy_from_slice(&gear.to_le_bytes());
        p
    }

    fn response(car: &str) -> Vec<u8> {
        let mut p = vec![0u8; RESPONSE_UTF16_LEN];
        for (i, unit) in car.encode_utf16().enumerate() {
            p[i * 2..i * 2 + 2].copy_from_slice(&unit.to_le_bytes());
        }
        p
    }

    #[test]
    fn reads_car_names_in_both_layouts() {
        assert_eq!(
            car_name(&response("ks_mazda_mx5_cup")).as_deref(),
            Some("ks_mazda_mx5_cup")
        );
        let mut old = vec![0u8; RESPONSE_CHAR_LEN];
        old[..4].copy_from_slice(b"abc\0");
        assert_eq!(car_name(&old).as_deref(), Some("abc"));
        assert!(car_name(&[0u8; 12]).is_none());
    }

    #[test]
    fn decodes_gears() {
        assert_eq!(car_info(&car_info_packet(0.0, 0, 0.0)).expect("p").1, -1);
        assert_eq!(car_info(&car_info_packet(0.0, 1, 0.0)).expect("p").1, 0);
        assert_eq!(car_info(&car_info_packet(0.0, 4, 0.0)).expect("p").1, 3);
    }

    #[test]
    fn handshakes_subscribes_and_learns_the_rev_limit() {
        let game = UdpSocket::bind("127.0.0.1:0").expect("bind");
        game.set_read_timeout(Some(Duration::from_secs(2)))
            .expect("timeout");
        let app = UdpSocket::bind("127.0.0.1:0").expect("bind");
        let store = std::env::temp_dir().join(format!("rpmbridge-ac-{}.json", std::process::id()));
        fs::remove_file(&store).ok();
        let mut session = Session::new(game.local_addr().expect("address"), Some(store.clone()));
        let now = Instant::now();
        let mut buf = [0u8; 64];

        session.tick(&app, now);
        let (n, _) = game.recv_from(&mut buf).expect("handshake");
        assert_eq!(&buf[..n], &request(OP_HANDSHAKE));

        // Updates before the handshake answer are ignored.
        assert!(session
            .packet(&car_info_packet(5000.0, 3, 80.0), &app, now)
            .is_none());

        assert!(session
            .packet(&response("ks_mazda_mx5_cup"), &app, now)
            .is_none());
        let (n, _) = game.recv_from(&mut buf).expect("subscribe");
        assert_eq!(&buf[..n], &request(OP_SUBSCRIBE_UPDATE));

        let s = session
            .packet(&car_info_packet(5000.0, 3, 80.0), &app, now)
            .expect("sample");
        assert_eq!(s.gear, Some(2));
        assert!((s.max_rpm - 5000.0).abs() < f32::EPSILON);
        let s = session
            .packet(&car_info_packet(7200.0, 3, 90.0), &app, now)
            .expect("sample");
        assert!((s.max_rpm - 7200.0).abs() < f32::EPSILON);
        let s = session
            .packet(&car_info_packet(6000.0, 3, 95.0), &app, now)
            .expect("sample");
        assert!((s.max_rpm - 7200.0).abs() < f32::EPSILON);

        session.close(&app);
        let (n, _) = game.recv_from(&mut buf).expect("dismiss");
        assert_eq!(&buf[..n], &request(OP_DISMISS));

        // The learned limit survives a restart.
        let mut session = Session::new(game.local_addr().expect("address"), Some(store.clone()));
        session.packet(&response("ks_mazda_mx5_cup"), &app, now);
        let s = session
            .packet(&car_info_packet(3000.0, 2, 40.0), &app, now)
            .expect("sample");
        assert!((s.max_rpm - 7200.0).abs() < f32::EPSILON);
        fs::remove_file(store).ok();
    }

    #[test]
    fn reconnects_when_data_stops() {
        let game = UdpSocket::bind("127.0.0.1:0").expect("bind");
        game.set_read_timeout(Some(Duration::from_secs(2)))
            .expect("timeout");
        let app = UdpSocket::bind("127.0.0.1:0").expect("bind");
        let mut session = Session::new(game.local_addr().expect("address"), None);
        let start = Instant::now();
        let mut buf = [0u8; 64];
        session.packet(&response("car"), &app, start);
        game.recv_from(&mut buf).expect("subscribe");

        session.tick(&app, start + DATA_TIMEOUT);
        session.tick(&app, start + DATA_TIMEOUT);
        let (n, _) = game.recv_from(&mut buf).expect("new handshake");
        assert_eq!(&buf[..n], &request(OP_HANDSHAKE));
    }
}
