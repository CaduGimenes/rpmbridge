//! Background engine: listens to the games, picks the active one and updates the LEDs.
//!
//! Runs on its own thread at ~60 Hz. The UI talks to it through [`Engine`] and receives its
//! state through a callback (at most ~30 times per second).

use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::config::{Config, ANY_ADDRESS, LOCALHOST};
use crate::leds::{self, led_mask, LedSink, ALL_ON};
use crate::problem::Problem;
use crate::telemetry::{Game, Sample, Transport};

const TICK: Duration = Duration::from_millis(16);
/// A game is considered closed after this long without packets.
const STALE_AFTER: Duration = Duration::from_secs(1);
const STATUS_INTERVAL: Duration = Duration::from_millis(33);
/// Re-send the state even if unchanged, so the UI knows the engine is alive.
const STATUS_HEARTBEAT: Duration = Duration::from_secs(1);
const REDISCOVER_INTERVAL: Duration = Duration::from_secs(2);
const REBIND_INTERVAL: Duration = Duration::from_secs(5);
const SOCKET_TIMEOUT: Duration = Duration::from_millis(200);
const TEST_STEP: Duration = Duration::from_millis(150);
const TEST_STEPS: u32 = 16;

/// Looks for the wheel. Replaced by fake LEDs in tests.
pub type SinkFactory = Box<dyn FnMut() -> io::Result<Option<Box<dyn LedSink>>> + Send>;

/// State sent to the UI.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Status {
    /// Latest reading of the active game, if any game is sending data.
    pub active: Option<Sample>,
    /// LEDs currently on (bit 0 = RPM1).
    pub leds: u8,
    /// Wheel that was found.
    pub device: Option<String>,
    /// Why the LEDs aren't being driven.
    pub device_error: Option<Problem>,
    pub listeners: Vec<ListenerStatus>,
    pub testing: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListenerStatus {
    pub game: Game,
    pub label: &'static str,
    pub enabled: bool,
    /// Address being listened on, e.g. `127.0.0.1:5300`.
    pub address: Option<String>,
    pub error: Option<Problem>,
    /// Received packets within the last second.
    pub receiving: bool,
}

enum Command {
    SetConfig(Box<Config>),
    TestLeds,
    Shutdown,
}

/// Engine handle. When dropped, it turns the LEDs off and stops the thread.
pub struct Engine {
    commands: Sender<Command>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Engine {
    /// Starts the engine using the wheel's LEDs (sysfs on Linux, HID on Windows).
    pub fn start<F>(config: Config, on_status: F) -> Self
    where
        F: FnMut(&Status) + Send + 'static,
    {
        Self::start_with(config, Box::new(leds::discover), on_status)
    }

    pub fn start_with<F>(config: Config, sinks: SinkFactory, on_status: F) -> Self
    where
        F: FnMut(&Status) + Send + 'static,
    {
        let (commands, rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("rpmbridge-engine".into())
            .spawn(move || Worker::new(config, sinks, Box::new(on_status)).run(&rx))
            .expect("failed to spawn the engine thread");
        Self {
            commands,
            thread: Mutex::new(Some(thread)),
        }
    }

    pub fn set_config(&self, config: Config) {
        let _ = self.commands.send(Command::SetConfig(Box::new(config)));
    }

    /// Plays a test animation on the LEDs for a couple of seconds.
    pub fn test_leds(&self) {
        let _ = self.commands.send(Command::TestLeds);
    }

    /// Turns the LEDs off and waits for the thread to finish. Safe to call more than once.
    pub fn shutdown(&self) {
        let _ = self.commands.send(Command::Shutdown);
        let handle = self
            .thread
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Thread that reads a UDP socket and forwards the readings.
struct Listener {
    stop: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}

impl Listener {
    fn spawn(game: Game, address: &str, samples: Sender<Sample>) -> io::Result<Self> {
        let socket = match game.transport() {
            // Any free local port; the session talks to the game's server at `address`.
            Transport::Connect => UdpSocket::bind((LOCALHOST, 0))?,
            Transport::Listen | Transport::ListenBroadcast => UdpSocket::bind(address)?,
        };
        let server: SocketAddr = address
            .parse()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let mut session = game.session(server);
        socket.set_read_timeout(Some(SOCKET_TIMEOUT))?;
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let handle = thread::Builder::new()
            .name(format!("rpmbridge-{game:?}"))
            .spawn(move || {
                let mut buf = [0u8; 2048];
                while !stop_flag.load(Ordering::Relaxed) {
                    let now = Instant::now();
                    session.tick(&socket, now);
                    match socket.recv(&mut buf) {
                        Ok(n) => {
                            if let Some(sample) = session.packet(&buf[..n], &socket, Instant::now())
                            {
                                if samples.send(sample).is_err() {
                                    break;
                                }
                            }
                        }
                        Err(e)
                            if matches!(
                                e.kind(),
                                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                            ) => {}
                        // Includes "connection refused" on Windows when the game isn't running
                        // yet and the handshake bounced.
                        Err(_) => thread::sleep(SOCKET_TIMEOUT),
                    }
                }
                session.close(&socket);
            })?;
        Ok(Self { stop, handle })
    }

    /// Stops the thread and frees the port (waits at most the socket timeout).
    fn stop(self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.handle.join();
    }
}

struct Slot {
    game: Game,
    /// Address requested by the configuration (`None` = disabled).
    wanted: Option<String>,
    listener: Option<Listener>,
    error: Option<Problem>,
    last_bind_attempt: Option<Instant>,
    last_sample: Option<(Sample, Instant)>,
}

impl Slot {
    /// A problem seen in the data itself: Assetto Corsa without the in-game app has no max RPM.
    fn notice(&self, now: Instant) -> Option<Problem> {
        let (sample, at) = self.last_sample?;
        (self.game == Game::AssettoCorsa
            && now.duration_since(at) < STALE_AFTER
            && sample.max_rpm <= 0.0)
            .then_some(Problem::AcRevLimitMissing)
    }
}

struct Worker {
    config: Config,
    slots: Vec<Slot>,
    samples_tx: Sender<Sample>,
    samples_rx: Receiver<Sample>,
    sinks: SinkFactory,
    sink: Option<Box<dyn LedSink>>,
    device_error: Option<Problem>,
    last_discover: Option<Instant>,
    on_status: Box<dyn FnMut(&Status) + Send>,
    last_status: Option<(Status, Instant)>,
    test_started: Option<Instant>,
    started: Instant,
    mask: u8,
}

impl Worker {
    fn new(config: Config, sinks: SinkFactory, on_status: Box<dyn FnMut(&Status) + Send>) -> Self {
        let (samples_tx, samples_rx) = mpsc::channel();
        let slots = Game::ALL
            .iter()
            .map(|&game| Slot {
                game,
                wanted: None,
                listener: None,
                error: None,
                last_bind_attempt: None,
                last_sample: None,
            })
            .collect();
        let mut worker = Self {
            config: Config::default(),
            slots,
            samples_tx,
            samples_rx,
            sinks,
            sink: None,
            device_error: None,
            last_discover: None,
            on_status,
            last_status: None,
            test_started: None,
            started: Instant::now(),
            mask: 0,
        };
        worker.apply_config(config);
        worker
    }

    fn run(mut self, commands: &Receiver<Command>) {
        loop {
            match commands.recv_timeout(TICK) {
                Ok(Command::SetConfig(config)) => self.apply_config(*config),
                Ok(Command::TestLeds) => self.test_started = Some(Instant::now()),
                Ok(Command::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            let now = Instant::now();
            self.receive_samples(now);
            self.retry_failed_binds(now);
            self.update_leds(now);
            self.publish_status(now);
        }
        self.finish();
    }

    fn apply_config(&mut self, config: Config) {
        let config = config.sanitized();
        for slot in &mut self.slots {
            let listener = config.listener(slot.game);
            let host = match slot.game.transport() {
                Transport::Listen => config.bind_address(),
                Transport::ListenBroadcast => ANY_ADDRESS,
                Transport::Connect => LOCALHOST,
            };
            let wanted = listener
                .enabled
                .then(|| format!("{host}:{}", listener.port));
            if wanted != slot.wanted {
                if let Some(old) = slot.listener.take() {
                    old.stop();
                }
                slot.wanted = wanted;
                slot.error = None;
                slot.last_sample = None;
                slot.last_bind_attempt = None;
            }
        }
        self.config = config;
        self.retry_failed_binds(Instant::now());
    }

    fn retry_failed_binds(&mut self, now: Instant) {
        for slot in &mut self.slots {
            let Some(address) = &slot.wanted else {
                continue;
            };
            let due = slot
                .last_bind_attempt
                .is_none_or(|t| now.duration_since(t) >= REBIND_INTERVAL);
            if slot.listener.is_some() || !due {
                continue;
            }
            slot.last_bind_attempt = Some(now);
            match Listener::spawn(slot.game, address, self.samples_tx.clone()) {
                Ok(listener) => {
                    slot.listener = Some(listener);
                    slot.error = None;
                }
                Err(e) => slot.error = Some(Problem::from_bind_error(&e)),
            }
        }
    }

    fn receive_samples(&mut self, now: Instant) {
        while let Ok(sample) = self.samples_rx.try_recv() {
            if let Some(slot) = self.slots.iter_mut().find(|s| s.game == sample.game) {
                // Drop packets that arrived after the game was disabled.
                if slot.listener.is_some() {
                    slot.last_sample = Some((sample, now));
                }
            }
        }
    }

    fn active_sample(&self, now: Instant) -> Option<Sample> {
        self.slots
            .iter()
            .filter_map(|s| s.last_sample)
            .filter(|(_, at)| now.duration_since(*at) < STALE_AFTER)
            .max_by_key(|(_, at)| *at)
            .map(|(sample, _)| sample)
    }

    fn testing(&self, now: Instant) -> bool {
        self.test_started
            .is_some_and(|t| now.duration_since(t) < TEST_STEP * TEST_STEPS)
    }

    fn update_leds(&mut self, now: Instant) {
        let mask = if let Some(started) = self.test_started.filter(|_| self.testing(now)) {
            test_pattern(now.duration_since(started))
        } else if !self.config.leds.enabled {
            0
        } else {
            match self.active_sample(now) {
                Some(s) if s.driving => led_mask(
                    s.rpm_fraction(),
                    &self.config.leds,
                    now.duration_since(self.started).as_secs_f64(),
                ),
                _ => 0,
            }
        };
        self.mask = mask;

        if self.sink.is_none()
            && self
                .last_discover
                .is_none_or(|t| now.duration_since(t) >= REDISCOVER_INTERVAL)
        {
            self.last_discover = Some(now);
            match (self.sinks)() {
                Ok(Some(sink)) => {
                    self.sink = Some(sink);
                    self.device_error = None;
                }
                Ok(None) => self.device_error = Some(Problem::WheelNotFound),
                Err(e) => self.device_error = Some(Problem::from_led_error(&e)),
            }
        }

        if let Some(sink) = &mut self.sink {
            if let Err(e) = sink.set(mask) {
                self.device_error = Some(Problem::from_led_error(&e));
                self.sink = None;
            }
        }
    }

    fn status(&self, now: Instant) -> Status {
        Status {
            active: self.active_sample(now),
            leds: self.mask,
            device: self.sink.as_ref().map(|s| s.name().to_owned()),
            device_error: self.device_error.clone(),
            listeners: self
                .slots
                .iter()
                .map(|s| ListenerStatus {
                    game: s.game,
                    label: s.game.label(),
                    enabled: s.wanted.is_some(),
                    address: s.listener.as_ref().and(s.wanted.clone()),
                    error: s.error.clone().or_else(|| s.notice(now)),
                    receiving: s
                        .last_sample
                        .is_some_and(|(_, at)| now.duration_since(at) < STALE_AFTER),
                })
                .collect(),
            testing: self.testing(now),
        }
    }

    fn publish_status(&mut self, now: Instant) {
        if let Some((_, at)) = &self.last_status {
            if now.duration_since(*at) < STATUS_INTERVAL {
                return;
            }
        }
        let status = self.status(now);
        let unchanged = self.last_status.as_ref().is_some_and(|(last, at)| {
            *last == status && now.duration_since(*at) < STATUS_HEARTBEAT
        });
        if !unchanged {
            (self.on_status)(&status);
            self.last_status = Some((status, now));
        }
    }

    fn finish(mut self) {
        if let Some(sink) = &mut self.sink {
            let _ = sink.set(0);
        }
        for slot in &mut self.slots {
            if let Some(listener) = slot.listener.take() {
                listener.stop();
            }
        }
    }
}

/// Test animation: fill up, empty out, then flash.
fn test_pattern(elapsed: Duration) -> u8 {
    let step = (elapsed.as_millis() / TEST_STEP.as_millis()) as u32;
    match step {
        0..=5 => ((1u16 << step) - 1) as u8,
        6..=10 => ((1u16 << (10 - step)) - 1) as u8,
        _ if step % 2 == 1 => ALL_ON,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct FakeLeds(Arc<Mutex<Vec<u8>>>);

    impl LedSink for FakeLeds {
        fn set(&mut self, mask: u8) -> io::Result<()> {
            self.0.lock().expect("lock").push(mask);
            Ok(())
        }
        #[allow(clippy::unnecessary_literal_bound)]
        fn name(&self) -> &str {
            "fake"
        }
    }

    #[test]
    fn notices_assetto_corsa_without_the_rev_limit() {
        let now = Instant::now();
        let slot = |game, max_rpm, at| Slot {
            game,
            wanted: None,
            listener: None,
            error: None,
            last_bind_attempt: None,
            last_sample: Some((
                Sample {
                    game,
                    rpm: 3000.0,
                    max_rpm,
                    gear: Some(2),
                    speed_kmh: Some(40.0),
                    driving: max_rpm > 0.0,
                },
                at,
            )),
        };
        assert_eq!(
            slot(Game::AssettoCorsa, 0.0, now).notice(now),
            Some(Problem::AcRevLimitMissing)
        );
        assert_eq!(slot(Game::AssettoCorsa, 7500.0, now).notice(now), None);
        assert_eq!(
            slot(Game::AssettoCorsa, 0.0, now).notice(now + STALE_AFTER),
            None
        );
        assert_eq!(slot(Game::ForzaHorizon5, 0.0, now).notice(now), None);
    }

    fn free_port() -> u16 {
        UdpSocket::bind("127.0.0.1:0")
            .and_then(|s| s.local_addr())
            .expect("free port")
            .port()
    }

    fn forza_packet(rpm: f32, max_rpm: f32) -> Vec<u8> {
        let mut p = vec![0u8; 324];
        p[0..4].copy_from_slice(&1i32.to_le_bytes());
        p[8..12].copy_from_slice(&max_rpm.to_le_bytes());
        p[16..20].copy_from_slice(&rpm.to_le_bytes());
        p
    }

    fn wait_for(mut cond: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if cond() {
                return true;
            }
            thread::sleep(Duration::from_millis(10));
        }
        false
    }

    #[test]
    fn lights_leds_from_forza_packets_and_turns_off_on_shutdown() {
        let leds = FakeLeds::default();
        let written = Arc::clone(&leds.0);
        let statuses: Arc<Mutex<Vec<Status>>> = Arc::default();
        let statuses_cb = Arc::clone(&statuses);

        let mut config = Config::default();
        config.forza.port = free_port();
        config.dirt_rally2.enabled = false;
        config.truck_simulator.enabled = false;
        config.ams2.enabled = false;
        config.assetto_corsa.enabled = false;
        let port = config.forza.port;

        let engine = Engine::start_with(
            config,
            Box::new(move || Ok(Some(Box::new(leds.clone()) as Box<dyn LedSink>))),
            move |s| statuses_cb.lock().expect("lock").push(s.clone()),
        );

        let sender = UdpSocket::bind("127.0.0.1:0").expect("socket");
        let packet = forza_packet(5800.0, 8000.0); // 72.5% -> 3 LEDs
        assert!(
            wait_for(|| {
                sender.send_to(&packet, ("127.0.0.1", port)).expect("send");
                written.lock().expect("lock").last() == Some(&0b0_0111)
            }),
            "LEDs should light up from Forza RPM"
        );

        assert!(wait_for(|| {
            statuses.lock().expect("lock").iter().any(|s| {
                s.device.as_deref() == Some("fake")
                    && s.active.is_some_and(|a| a.game == Game::ForzaHorizon5)
                    && s.listeners.iter().any(|l| l.receiving)
            })
        }));

        engine.shutdown();
        assert_eq!(written.lock().expect("lock").last(), Some(&0));
    }

    #[test]
    fn reports_port_in_use() {
        let busy = UdpSocket::bind("127.0.0.1:0").expect("socket");
        let mut config = Config::default();
        config.forza.port = busy.local_addr().expect("address").port();
        config.dirt_rally2.enabled = false;
        config.truck_simulator.enabled = false;
        config.ams2.enabled = false;
        config.assetto_corsa.enabled = false;

        let statuses: Arc<Mutex<Vec<Status>>> = Arc::default();
        let statuses_cb = Arc::clone(&statuses);
        let engine = Engine::start_with(config, Box::new(|| Ok(None)), move |s| {
            statuses_cb.lock().expect("lock").push(s.clone());
        });

        assert!(wait_for(|| {
            statuses.lock().expect("lock").iter().any(|s| {
                s.listeners[0].error == Some(Problem::PortInUse) && s.device_error.is_some()
            })
        }));
        engine.shutdown();
    }

    fn forza_only(port: u16) -> Config {
        let mut config = Config::default();
        config.forza.port = port;
        config.dirt_rally2.enabled = false;
        config.truck_simulator.enabled = false;
        config.ams2.enabled = false;
        config.assetto_corsa.enabled = false;
        config
    }

    type Recorded = (Arc<Mutex<Vec<u8>>>, Arc<Mutex<Vec<Status>>>);

    fn start_recording(config: Config) -> (Engine, Recorded) {
        let leds = FakeLeds::default();
        let written = Arc::clone(&leds.0);
        let statuses: Arc<Mutex<Vec<Status>>> = Arc::default();
        let statuses_cb = Arc::clone(&statuses);
        let engine = Engine::start_with(
            config,
            Box::new(move || Ok(Some(Box::new(leds.clone()) as Box<dyn LedSink>))),
            move |s| statuses_cb.lock().expect("lock").push(s.clone()),
        );
        (engine, (written, statuses))
    }

    fn last_status(statuses: &Mutex<Vec<Status>>) -> Option<Status> {
        statuses.lock().expect("lock").last().cloned()
    }

    #[test]
    fn moves_and_stops_listeners_when_the_config_changes() {
        let (first, second) = (free_port(), free_port());
        let (engine, (written, statuses)) = start_recording(forza_only(first));
        let sender = UdpSocket::bind("127.0.0.1:0").expect("socket");
        let packet = forza_packet(5800.0, 8000.0);
        assert!(wait_for(|| {
            sender.send_to(&packet, ("127.0.0.1", first)).expect("send");
            written.lock().expect("lock").last() == Some(&0b0_0111)
        }));

        // New port: the old one is released and the new one is used.
        engine.set_config(forza_only(second));
        assert!(wait_for(|| UdpSocket::bind(("127.0.0.1", first)).is_ok()));
        assert!(wait_for(|| {
            sender
                .send_to(&packet, ("127.0.0.1", second))
                .expect("send");
            last_status(&statuses).is_some_and(|s| {
                s.listeners[0].address.as_deref() == Some(&format!("127.0.0.1:{second}"))
                    && s.listeners[0].receiving
            })
        }));

        // Disabled: the port is released and the game shows as off.
        let mut off = forza_only(second);
        off.forza.enabled = false;
        engine.set_config(off);
        assert!(wait_for(|| UdpSocket::bind(("127.0.0.1", second)).is_ok()));
        assert!(wait_for(|| {
            last_status(&statuses).is_some_and(|s| !s.listeners[0].enabled)
        }));
        engine.shutdown();
    }

    #[test]
    fn turns_the_leds_off_when_data_stops() {
        let port = free_port();
        let (engine, (written, statuses)) = start_recording(forza_only(port));
        let sender = UdpSocket::bind("127.0.0.1:0").expect("socket");
        let packet = forza_packet(5800.0, 8000.0);
        assert!(wait_for(|| {
            sender.send_to(&packet, ("127.0.0.1", port)).expect("send");
            written.lock().expect("lock").last() == Some(&0b0_0111)
        }));
        // No more packets: after STALE_AFTER the sample is dropped and the LEDs go off.
        assert!(wait_for(|| {
            written.lock().expect("lock").last() == Some(&0)
                && last_status(&statuses)
                    .is_some_and(|s| s.active.is_none() && !s.listeners[0].receiving)
        }));
        engine.shutdown();
    }

    #[test]
    fn test_mode_runs_the_pattern_and_ends() {
        let (engine, (written, statuses)) = start_recording(forza_only(free_port()));
        engine.test_leds();
        assert!(wait_for(|| {
            last_status(&statuses).is_some_and(|s| s.testing)
                && written.lock().expect("lock").contains(&ALL_ON)
        }));
        assert!(wait_for(|| {
            last_status(&statuses).is_some_and(|s| !s.testing)
        }));
        assert_eq!(written.lock().expect("lock").last(), Some(&0));
        engine.shutdown();
    }

    #[test]
    fn test_pattern_fills_empties_and_flashes() {
        let at = |step: u32| test_pattern(TEST_STEP * step);
        assert_eq!(at(0), 0);
        assert_eq!(at(5), ALL_ON);
        assert_eq!(at(10), 0);
        assert_eq!(at(11), ALL_ON);
        assert_eq!(at(12), 0);
    }
}
