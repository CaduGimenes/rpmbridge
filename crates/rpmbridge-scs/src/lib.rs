//! Telemetry plugin for Euro Truck Simulator 2 and American Truck Simulator.
//!
//! The game loads it from its `bin/<platform>/plugins` folder and calls
//! [`scs_telemetry_init`]. The plugin then follows the engine RPM, the truck's RPM limit, the
//! gear and the speed, and at the end of each frame sends them to RPM Bridge as a small UDP
//! packet on `127.0.0.1` (format in `rpmbridge_core::telemetry::scs`). The port is read from the
//! app's config file when the game starts.

mod sdk;

use std::ffi::{c_char, c_void, CStr, CString};
use std::net::UdpSocket;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use rpmbridge_core::config::{Config, LOCALHOST};
use rpmbridge_core::telemetry::scs::{encode, ScsGame, TruckState};
use sdk::{
    ChannelCallback, Configuration, Context, Log, ScsResult, TelemetryInitParams, Value,
    CHANNEL_FLAG_NONE, U32_NIL,
};

/// At most one packet per this interval, even when the game renders faster.
const SEND_INTERVAL: Duration = Duration::from_millis(10);

struct Plugin {
    socket: UdpSocket,
    truck: TruckState,
    last_sent: Option<Instant>,
}

impl Plugin {
    fn send(&mut self, now: Instant) {
        // Errors (app not running) are expected and ignored; the socket never blocks the game.
        let _ = self.socket.send(&encode(&self.truck));
        self.last_sent = Some(now);
    }

    fn send_throttled(&mut self, now: Instant) {
        if self
            .last_sent
            .is_none_or(|t| now.duration_since(t) >= SEND_INTERVAL)
        {
            self.send(now);
        }
    }
}

static PLUGIN: Mutex<Option<Plugin>> = Mutex::new(None);

fn plugin() -> MutexGuard<'static, Option<Plugin>> {
    PLUGIN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn with_truck(f: impl FnOnce(&mut TruckState)) {
    if let Some(p) = plugin().as_mut() {
        f(&mut p.truck);
    }
}

/// Runs `f`, returning `fallback` if it panics: a panic must not unwind into the game, which
/// would abort it.
fn guarded<R>(fallback: R, f: impl FnOnce() -> R) -> R {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(fallback)
}

fn log(log: Log, kind: i32, message: &str) {
    if let Ok(message) = CString::new(format!("[rpmbridge] {message}")) {
        // SAFETY: `log` comes from the game and takes a NUL-terminated string valid for the call.
        unsafe { log(kind, message.as_ptr()) };
    }
}

fn open_socket(port: u16) -> std::io::Result<UdpSocket> {
    let socket = UdpSocket::bind((LOCALHOST, 0))?;
    socket.connect((LOCALHOST, port))?;
    socket.set_nonblocking(true)?;
    Ok(socket)
}

/// Called by the game, newest API version first, until a call doesn't return "unsupported".
///
/// # Safety
///
/// `params` must point to the SDK's init params for `version`, valid for the duration of the
/// call, as the game guarantees.
#[no_mangle]
pub unsafe extern "C" fn scs_telemetry_init(
    version: u32,
    params: *const TelemetryInitParams,
) -> ScsResult {
    // SAFETY: the caller's guarantees are passed on unchanged.
    guarded(sdk::RESULT_GENERIC_ERROR, || unsafe {
        init(version, params)
    })
}

/// # Safety
///
/// As for [`scs_telemetry_init`].
unsafe fn init(version: u32, params: *const TelemetryInitParams) -> ScsResult {
    if version != sdk::TELEMETRY_VERSION_1_00 && version != sdk::TELEMETRY_VERSION_1_01 {
        return sdk::RESULT_UNSUPPORTED;
    }
    // SAFETY: guaranteed by the caller (see above); null is rejected.
    let Some(params) = (unsafe { params.as_ref() }) else {
        return sdk::RESULT_UNSUPPORTED;
    };
    // SAFETY: the SDK documents `game_id` as a non-null string valid during init.
    let game_id = unsafe { CStr::from_ptr(params.common.game_id) }.to_string_lossy();
    let Some(game) = ScsGame::from_id(&game_id) else {
        return sdk::RESULT_UNSUPPORTED;
    };
    let port = Config::load_or_default(&Config::default_path())
        .truck_simulator
        .port;
    start(game, port, params)
}

fn start(game: ScsGame, port: u16, params: &TelemetryInitParams) -> ScsResult {
    let log_fn = params.common.log;
    let socket = match open_socket(port) {
        Ok(socket) => socket,
        Err(e) => {
            log(
                log_fn,
                sdk::LOG_ERROR,
                &format!("can't open the UDP socket: {e}"),
            );
            return sdk::RESULT_GENERIC_ERROR;
        }
    };
    // Stored before registering: the first configuration event arrives right after init.
    *plugin() = Some(Plugin {
        socket,
        truck: TruckState {
            game,
            driving: false,
            gear: 0,
            rpm: 0.0,
            max_rpm: 0.0,
            speed_ms: 0.0,
        },
        last_sent: None,
    });

    let context = std::ptr::null_mut();
    for event in [
        sdk::EVENT_FRAME_END,
        sdk::EVENT_PAUSED,
        sdk::EVENT_STARTED,
        sdk::EVENT_CONFIGURATION,
    ] {
        // SAFETY: function pointer provided by the game for use during init.
        if unsafe { (params.register_for_event)(event, on_event, context) } != sdk::RESULT_OK {
            log(log_fn, sdk::LOG_ERROR, "can't register for game events");
            *plugin() = None;
            return sdk::RESULT_GENERIC_ERROR;
        }
    }

    let register = |name: &[u8], kind: u32, callback: ChannelCallback| {
        // SAFETY: `name` is a NUL-terminated constant; the function pointer comes from the game.
        unsafe {
            (params.register_for_channel)(
                name.as_ptr().cast(),
                U32_NIL,
                kind,
                CHANNEL_FLAG_NONE,
                callback,
                context,
            )
        }
    };
    register(sdk::CHANNEL_ENGINE_RPM, sdk::VALUE_TYPE_FLOAT, on_rpm);
    register(sdk::CHANNEL_SPEED, sdk::VALUE_TYPE_FLOAT, on_speed);
    // The displayed gear matches the dashboard; older game versions only have the engine gear.
    if register(sdk::CHANNEL_DISPLAYED_GEAR, sdk::VALUE_TYPE_S32, on_gear) != sdk::RESULT_OK {
        register(sdk::CHANNEL_ENGINE_GEAR, sdk::VALUE_TYPE_S32, on_gear);
    }

    log(
        log_fn,
        sdk::LOG_MESSAGE,
        &format!("sending telemetry to {LOCALHOST}:{port}"),
    );
    sdk::RESULT_OK
}

/// Called by the game when it unloads the plugin. Turns the LEDs off.
#[no_mangle]
pub extern "C" fn scs_telemetry_shutdown() {
    guarded((), || {
        if let Some(mut p) = plugin().take() {
            p.truck.driving = false;
            p.send(Instant::now());
        }
    });
}

unsafe extern "C" fn on_event(event: u32, info: *const c_void, _context: Context) {
    // SAFETY: the game's guarantees for `info` are passed on unchanged.
    guarded((), || unsafe { handle_event(event, info) });
}

/// # Safety
///
/// For configuration events, `info` must point to a configuration valid for the call.
unsafe fn handle_event(event: u32, info: *const c_void) {
    match event {
        sdk::EVENT_FRAME_END => {
            if let Some(p) = plugin().as_mut() {
                p.send_throttled(Instant::now());
            }
        }
        sdk::EVENT_PAUSED | sdk::EVENT_STARTED => {
            if let Some(p) = plugin().as_mut() {
                p.truck.driving = event == sdk::EVENT_STARTED;
                p.send(Instant::now());
            }
        }
        sdk::EVENT_CONFIGURATION => {
            // SAFETY: for configuration events, `info` points to a configuration valid for the call.
            if let Some(config) = unsafe { info.cast::<Configuration>().as_ref() } {
                // SAFETY: same lifetime as `config`.
                if let Some(max_rpm) = unsafe { truck_rpm_limit(config) } {
                    with_truck(|t| t.max_rpm = max_rpm);
                }
            }
        }
        _ => {}
    }
}

/// The truck's RPM limit, if this is the truck configuration (0 when no truck is loaded).
///
/// # Safety
///
/// `config` must be a configuration from the game, valid for the call.
unsafe fn truck_rpm_limit(config: &Configuration) -> Option<f32> {
    // SAFETY: the id is a non-null string, valid during the callback.
    if unsafe { CStr::from_ptr(config.id) }.to_bytes() != sdk::CONFIG_TRUCK.as_bytes() {
        return None;
    }
    let mut attribute = config.attributes;
    // SAFETY: the list ends with an entry whose name is null, and every entry is valid during
    // the callback.
    while let Some(named) = unsafe { attribute.as_ref() } {
        if named.name.is_null() {
            break;
        }
        // SAFETY: non-null names are valid strings.
        if unsafe { CStr::from_ptr(named.name) }.to_bytes() == sdk::ATTRIBUTE_RPM_LIMIT.as_bytes() {
            return Some(named.value.float().unwrap_or(0.0));
        }
        // SAFETY: still inside the list (its terminator hasn't been reached).
        attribute = unsafe { attribute.add(1) };
    }
    // An empty truck configuration means the truck went away.
    Some(0.0)
}

unsafe extern "C" fn on_rpm(_: *const c_char, _: u32, value: *const Value, _: Context) {
    guarded((), || {
        // SAFETY: the value is valid during the callback (null only with the no_value flag).
        if let Some(rpm) = unsafe { value.as_ref() }.and_then(Value::float) {
            with_truck(|t| t.rpm = rpm);
        }
    });
}

unsafe extern "C" fn on_speed(_: *const c_char, _: u32, value: *const Value, _: Context) {
    guarded((), || {
        // SAFETY: as in `on_rpm`.
        if let Some(speed) = unsafe { value.as_ref() }.and_then(Value::float) {
            with_truck(|t| t.speed_ms = speed);
        }
    });
}

unsafe extern "C" fn on_gear(_: *const c_char, _: u32, value: *const Value, _: Context) {
    guarded((), || {
        // SAFETY: as in `on_rpm`.
        if let Some(gear) = unsafe { value.as_ref() }.and_then(Value::s32) {
            with_truck(|t| t.gear = gear);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rpmbridge_core::telemetry::Game;
    use sdk::{EventCallback, NamedValue, SdkInitParams};

    static CHANNELS: Mutex<Vec<(String, ChannelCallback)>> = Mutex::new(Vec::new());

    #[test]
    fn a_panic_returns_the_fallback() {
        assert_eq!(
            guarded(sdk::RESULT_GENERIC_ERROR, || panic!("boom")),
            sdk::RESULT_GENERIC_ERROR
        );
        assert_eq!(guarded(0, || 7), 7);
    }

    unsafe extern "C" fn fake_log(_: i32, _: *const c_char) {}
    unsafe extern "C" fn fake_register_event(_: u32, _: EventCallback, _: Context) -> ScsResult {
        sdk::RESULT_OK
    }
    unsafe extern "C" fn fake_unregister_event(_: u32) -> ScsResult {
        sdk::RESULT_OK
    }
    unsafe extern "C" fn fake_register_channel(
        name: *const c_char,
        _: u32,
        _: u32,
        _: u32,
        callback: ChannelCallback,
        _: Context,
    ) -> ScsResult {
        // SAFETY: the plugin passes NUL-terminated constants.
        let name = unsafe { CStr::from_ptr(name) }
            .to_string_lossy()
            .into_owned();
        CHANNELS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((name, callback));
        sdk::RESULT_OK
    }
    unsafe extern "C" fn fake_unregister_channel(_: *const c_char, _: u32, _: u32) -> ScsResult {
        sdk::RESULT_OK
    }

    fn channel(name: &str, value: &Value) {
        let callback = CHANNELS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, c)| *c)
            .expect("channel registered");
        // SAFETY: calling the plugin like the game does.
        unsafe { callback(std::ptr::null(), U32_NIL, value, std::ptr::null_mut()) };
    }

    fn event(event: u32, info: *const c_void) {
        // SAFETY: as above.
        unsafe { on_event(event, info, std::ptr::null_mut()) };
    }

    #[test]
    fn rejects_other_versions_games_and_null_params() {
        let params = TelemetryInitParams {
            common: SdkInitParams {
                game_name: c"Some other game".as_ptr(),
                game_id: c"other".as_ptr(),
                game_version: 0,
                log: fake_log,
            },
            register_for_event: fake_register_event,
            unregister_from_event: fake_unregister_event,
            register_for_channel: fake_register_channel,
            unregister_from_channel: fake_unregister_channel,
        };
        // SAFETY: `params` is valid for each call; null is part of what's being tested.
        unsafe {
            assert_eq!(
                scs_telemetry_init(0x0002_0000, &raw const params),
                sdk::RESULT_UNSUPPORTED
            );
            assert_eq!(
                scs_telemetry_init(sdk::TELEMETRY_VERSION_1_01, std::ptr::null()),
                sdk::RESULT_UNSUPPORTED
            );
            assert_eq!(
                scs_telemetry_init(sdk::TELEMETRY_VERSION_1_01, &raw const params),
                sdk::RESULT_UNSUPPORTED
            );
        }
    }

    /// The only test that starts the plugin: `PLUGIN` is global, so a second one running in
    /// parallel would see this one's state.
    #[test]
    fn sends_what_the_game_reports() {
        let app = UdpSocket::bind((LOCALHOST, 0)).expect("bind");
        app.set_read_timeout(Some(Duration::from_secs(2)))
            .expect("timeout");
        let port = app.local_addr().expect("address").port();
        let params = TelemetryInitParams {
            common: SdkInitParams {
                game_name: c"Euro Truck Simulator 2".as_ptr(),
                game_id: c"eut2".as_ptr(),
                game_version: 0,
                log: fake_log,
            },
            register_for_event: fake_register_event,
            unregister_from_event: fake_unregister_event,
            register_for_channel: fake_register_channel,
            unregister_from_channel: fake_unregister_channel,
        };
        assert_eq!(start(ScsGame::Ets2, port, &params), sdk::RESULT_OK);

        let attributes = [
            NamedValue {
                name: c"rpm.limit".as_ptr(),
                index: U32_NIL,
                value: Value::new_float(2500.0),
            },
            NamedValue {
                name: std::ptr::null(),
                index: U32_NIL,
                value: Value::new_float(0.0),
            },
        ];
        let truck = Configuration {
            id: c"truck".as_ptr(),
            attributes: attributes.as_ptr(),
        };
        event(sdk::EVENT_CONFIGURATION, (&raw const truck).cast());
        event(sdk::EVENT_STARTED, std::ptr::null());
        channel("truck.engine.rpm", &Value::new_float(1800.0));
        channel("truck.displayed.gear", &Value::new_s32(9));
        channel("truck.speed", &Value::new_float(-2.0));
        std::thread::sleep(SEND_INTERVAL);
        event(sdk::EVENT_FRAME_END, std::ptr::null());

        let mut buf = [0u8; 64];
        let sample = loop {
            let n = app.recv(&mut buf).expect("packet");
            let sample = Game::TruckSimulator.parse(&buf[..n]).expect("valid packet");
            if sample.rpm > 0.0 {
                break sample;
            }
        };
        assert!((sample.max_rpm - 2500.0).abs() < f32::EPSILON);
        assert_eq!(sample.gear, Some(9));
        assert!((sample.speed_kmh.expect("speed") - 7.2).abs() < 0.01);
        assert!(sample.driving);

        scs_telemetry_shutdown();
        let sample = loop {
            let n = app.recv(&mut buf).expect("packet");
            let sample = Game::TruckSimulator.parse(&buf[..n]).expect("valid packet");
            if !sample.driving {
                break sample;
            }
        };
        assert!(!sample.driving);
        assert!(plugin().is_none());
    }
}
