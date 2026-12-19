//! The parts of the SCS telemetry SDK (`scssdk_telemetry.h`, API 1.00/1.01) this plugin uses.
//!
//! The SDK marks functions `__stdcall` under MSVC, which is the same as the C convention on
//! x86_64, the only architecture supported here.

use std::ffi::{c_char, c_void};

pub type ScsResult = i32;
pub type Context = *mut c_void;

pub const RESULT_OK: ScsResult = 0;
pub const RESULT_UNSUPPORTED: ScsResult = -1;
pub const RESULT_GENERIC_ERROR: ScsResult = -7;

pub const TELEMETRY_VERSION_1_00: u32 = 0x0001_0000;
pub const TELEMETRY_VERSION_1_01: u32 = 0x0001_0001;

pub const EVENT_FRAME_END: u32 = 2;
pub const EVENT_PAUSED: u32 = 3;
pub const EVENT_STARTED: u32 = 4;
pub const EVENT_CONFIGURATION: u32 = 5;

pub const VALUE_TYPE_S32: u32 = 2;
pub const VALUE_TYPE_FLOAT: u32 = 5;

pub const U32_NIL: u32 = u32::MAX;
pub const CHANNEL_FLAG_NONE: u32 = 0;

pub const LOG_MESSAGE: i32 = 0;
pub const LOG_ERROR: i32 = 2;

pub const CHANNEL_ENGINE_RPM: &[u8] = b"truck.engine.rpm\0";
pub const CHANNEL_DISPLAYED_GEAR: &[u8] = b"truck.displayed.gear\0";
pub const CHANNEL_ENGINE_GEAR: &[u8] = b"truck.engine.gear\0";
pub const CHANNEL_SPEED: &[u8] = b"truck.speed\0";
pub const CONFIG_TRUCK: &str = "truck";
pub const ATTRIBUTE_RPM_LIMIT: &str = "rpm.limit";

pub type Log = unsafe extern "C" fn(kind: i32, message: *const c_char);
pub type EventCallback = unsafe extern "C" fn(event: u32, info: *const c_void, context: Context);
pub type ChannelCallback =
    unsafe extern "C" fn(name: *const c_char, index: u32, value: *const Value, context: Context);
pub type RegisterForEvent =
    unsafe extern "C" fn(event: u32, callback: EventCallback, context: Context) -> ScsResult;
pub type UnregisterFromEvent = unsafe extern "C" fn(event: u32) -> ScsResult;
pub type RegisterForChannel = unsafe extern "C" fn(
    name: *const c_char,
    index: u32,
    kind: u32,
    flags: u32,
    callback: ChannelCallback,
    context: Context,
) -> ScsResult;
pub type UnregisterFromChannel =
    unsafe extern "C" fn(name: *const c_char, index: u32, kind: u32) -> ScsResult;

/// `scs_sdk_init_params_v100_t`. `repr(C)` adds the same padding after `game_version` on x64.
#[repr(C)]
pub struct SdkInitParams {
    pub game_name: *const c_char,
    pub game_id: *const c_char,
    pub game_version: u32,
    pub log: Log,
}

/// `scs_telemetry_init_params_v100_t` (1.01 uses the same layout).
#[repr(C)]
pub struct TelemetryInitParams {
    pub common: SdkInitParams,
    pub register_for_event: RegisterForEvent,
    pub unregister_from_event: UnregisterFromEvent,
    pub register_for_channel: RegisterForChannel,
    pub unregister_from_channel: UnregisterFromChannel,
}

/// The payload of `scs_value_t`; only the variants read here, padded to the full 40 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub union ValueData {
    pub float: f32,
    pub s32: i32,
    _size: [u64; 5],
}

/// `scs_value_t`.
#[repr(C)]
pub struct Value {
    pub kind: u32,
    _padding: u32,
    pub data: ValueData,
}

/// `scs_named_value_t`.
#[repr(C)]
pub struct NamedValue {
    pub name: *const c_char,
    pub index: u32,
    pub value: Value,
}

/// `scs_telemetry_configuration_t`: `attributes` ends with an entry whose name is null.
#[repr(C)]
pub struct Configuration {
    pub id: *const c_char,
    pub attributes: *const NamedValue,
}

impl Value {
    pub fn float(&self) -> Option<f32> {
        if self.kind != VALUE_TYPE_FLOAT {
            return None;
        }
        // SAFETY: the SDK sets `kind` to the variant the union holds.
        Some(unsafe { self.data.float })
    }

    pub fn s32(&self) -> Option<i32> {
        if self.kind != VALUE_TYPE_S32 {
            return None;
        }
        // SAFETY: as above.
        Some(unsafe { self.data.s32 })
    }

    #[cfg(test)]
    pub fn new_float(value: f32) -> Self {
        Self {
            kind: VALUE_TYPE_FLOAT,
            _padding: 0,
            data: ValueData { float: value },
        }
    }

    #[cfg(test)]
    pub fn new_s32(value: i32) -> Self {
        Self {
            kind: VALUE_TYPE_S32,
            _padding: 0,
            data: ValueData { s32: value },
        }
    }
}

#[cfg(all(test, target_pointer_width = "64"))]
mod tests {
    use super::*;
    use std::mem::size_of;

    /// Sizes checked by `scs_check_size` in the SDK headers for x64.
    #[test]
    fn layouts_match_the_sdk() {
        assert_eq!(size_of::<SdkInitParams>(), 32);
        assert_eq!(size_of::<TelemetryInitParams>(), 64);
        assert_eq!(size_of::<Value>(), 48);
        assert_eq!(size_of::<NamedValue>(), 64);
        assert_eq!(size_of::<Configuration>(), 16);
    }
}
