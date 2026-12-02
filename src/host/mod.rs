//! Link-time host services: sleep, clock, secure randomness, and local timezone offset.

use core::time::Duration;
use rsqlite_vfs::{OsCallback, VfsError, VfsErrorCode, VfsResult};

#[cfg(feature = "wasm-bindgen")]
mod wasm_bindgen;
#[cfg(all(feature = "threadsafe", target_feature = "atomics"))]
pub(crate) use wasm_bindgen::can_block;
#[cfg(all(feature = "threadsafe", not(target_feature = "atomics")))]
pub(crate) use wasm_bindgen::memory_is_shared;
#[cfg(feature = "wasm-bindgen")]
pub use wasm_bindgen::{memvfs_util, MemVfsUtilError};

#[cfg(not(feature = "wasm-bindgen"))]
mod ffi {
    extern "C" {
        pub fn sqlite_wasm_sleep(us: u32);
        pub fn sqlite_wasm_now_ms(out: *mut i64) -> i32;
        pub fn sqlite_wasm_random(buf: *mut u8, len: usize) -> i32;
        pub fn sqlite_wasm_tz_offset(unix_s: i64, out_s: *mut i32) -> i32;
    }
}

pub(crate) fn sleep(duration: Duration) {
    if duration.is_zero() {
        return;
    }

    #[cfg(feature = "wasm-bindgen")]
    wasm_bindgen::sleep(duration);

    #[cfg(not(feature = "wasm-bindgen"))]
    {
        let us = duration.as_micros().clamp(1, u32::MAX as u128) as u32;
        unsafe { ffi::sqlite_wasm_sleep(us) };
    }
}

pub(crate) fn now_ms() -> Option<i64> {
    #[cfg(feature = "wasm-bindgen")]
    {
        wasm_bindgen::now_ms()
    }

    #[cfg(not(feature = "wasm-bindgen"))]
    {
        let mut out = 0;
        (unsafe { ffi::sqlite_wasm_now_ms(&mut out) } == 0).then_some(out)
    }
}

pub(crate) fn fill_entropy(buf: &mut [u8]) -> bool {
    if buf.is_empty() {
        return true;
    }

    #[cfg(feature = "wasm-bindgen")]
    {
        wasm_bindgen::fill_entropy(buf)
    }

    #[cfg(not(feature = "wasm-bindgen"))]
    {
        unsafe { ffi::sqlite_wasm_random(buf.as_mut_ptr(), buf.len()) == 0 }
    }
}

pub(crate) fn random(buf: &mut [u8]) -> usize {
    if buf.is_empty() {
        return 0;
    }

    #[cfg(feature = "wasm-bindgen")]
    {
        wasm_bindgen::random(buf)
    }

    #[cfg(not(feature = "wasm-bindgen"))]
    {
        if fill_entropy(buf) {
            buf.len()
        } else {
            0
        }
    }
}

pub(crate) fn tz_offset(unix_s: i64) -> Option<i32> {
    #[cfg(feature = "wasm-bindgen")]
    {
        wasm_bindgen::tz_offset(unix_s)
    }

    #[cfg(not(feature = "wasm-bindgen"))]
    {
        let mut out = 0;
        (unsafe { ffi::sqlite_wasm_tz_offset(unix_s, &mut out) } == 0).then_some(out)
    }
}

/// VFS platform services supplied by the host.
///
/// With the `wasm-bindgen` feature enabled, these are implemented using
/// JavaScript APIs. Otherwise, supply the four C ABI hooks at link time (or as
/// Wasm imports from module `"env"`):
///
/// - `void sqlite_wasm_sleep(uint32_t us)`
/// - `int32_t sqlite_wasm_now_ms(int64_t *out)`
/// - `int32_t sqlite_wasm_random(uint8_t *buf, size_t len)`
/// - `int32_t sqlite_wasm_tz_offset(int64_t unix_s, int32_t *out_s)`
#[derive(Default)]
pub struct WasmOsCallback;

impl OsCallback for WasmOsCallback {
    fn sleep(&self, duration: Duration) {
        sleep(duration);
    }

    fn random(&self, buf: &mut [u8]) -> usize {
        random(buf)
    }

    fn epoch_timestamp_in_ms(&self) -> VfsResult<i64> {
        now_ms()
            .ok_or_else(|| VfsError::new(VfsErrorCode::Error, "host clock is unavailable".into()))
    }
}
