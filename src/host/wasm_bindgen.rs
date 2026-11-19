//! `wasm-bindgen` implementation of the host services, and safe memvfs access.

use core::fmt;
use core::time::Duration;
use js_sys::{Array, ArrayBuffer, Atomics, Date, Function, Int32Array, Math, Reflect, WebAssembly};
use rsqlite_vfs::memvfs::{MemVfsError, MemVfsUtil};
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsCast, JsValue};

/// Errors from [`memvfs_util`].
#[derive(Debug)]
pub enum MemVfsUtilError {
    /// The module's memory is shared, and SQLite here has no mutexes that serialize threads.
    SharedMemory,
    /// memvfs is not installed, or another VFS is registered under its name.
    MemVfs(MemVfsError),
}

impl fmt::Display for MemVfsUtilError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SharedMemory => {
                f.write_str("module memory is shared between threads without SQLite mutexes")
            }
            Self::MemVfs(error) => error.fmt(f),
        }
    }
}

impl core::error::Error for MemVfsUtilError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::SharedMemory => None,
            Self::MemVfs(error) => Some(error),
        }
    }
}

/// Returns a handle to the installed memvfs without `unsafe`.
///
/// Refuses when the module's memory is a `SharedArrayBuffer`, the only case in
/// which another thread can reach this module's SQLite, unless `threadsafe` with
/// `cfg(target_feature = "atomics")` provides SQLite mutexes that SQLite still uses.
///
/// # Errors
///
/// Returns [`MemVfsUtilError::SharedMemory`] for a shared memory without those
/// mutexes, and [`MemVfsUtilError::MemVfs`] when memvfs is not installed.
pub fn memvfs_util() -> Result<MemVfsUtil, MemVfsUtilError> {
    if memory_is_shared() && !sqlite_mutexes_serialize_threads() {
        return Err(MemVfsUtilError::SharedMemory);
    }
    // SAFETY: Unshared memory keeps this module and its SQLite on this one thread,
    // and shared memory passes only with SQLite mutexes that exclude across threads.
    unsafe { MemVfsUtil::get() }.map_err(MemVfsUtilError::MemVfs)
}

/// `threadsafe` builds SQLite with `SQLITE_THREADSAFE=1`, so only `SQLITE_CONFIG_SINGLETHREAD`
/// can still turn its mutexes off.
#[cfg(all(feature = "threadsafe", target_feature = "atomics"))]
fn sqlite_mutexes_serialize_threads() -> bool {
    use rsqlite_vfs::ffi::{
        sqlite3_mutex_alloc, SQLITE_MUTEX_STATIC_APP1, SQLITE_MUTEX_STATIC_APP2,
    };
    // SAFETY: static allocation runs only `sqlite3MutexInit`, the first step of
    // `sqlite3_initialize`, which SQLite documents as threadsafe.
    let (first, second) = unsafe {
        (
            sqlite3_mutex_alloc(SQLITE_MUTEX_STATIC_APP1),
            sqlite3_mutex_alloc(SQLITE_MUTEX_STATIC_APP2),
        )
    };
    // The no-op mutexes of `SQLITE_CONFIG_SINGLETHREAD` share one dummy pointer.
    !first.is_null() && !second.is_null() && first != second
}

#[cfg(not(all(feature = "threadsafe", target_feature = "atomics")))]
fn sqlite_mutexes_serialize_threads() -> bool {
    false
}
/// Sleeps synchronously using JavaScript `Atomics.wait` on a private shared buffer.
///
/// Falls back to a no-op if a shared buffer cannot be obtained or the current
/// thread cannot block, including browser main threads. Does not require the
/// Wasm `atomics` target feature.
pub(super) fn sleep(duration: Duration) {
    // Fall back to a no-op if lookup, construction, or waiting fails.
    let wait = || -> Result<(), JsValue> {
        // Prefer the global SharedArrayBuffer constructor.
        let constructor = Reflect::get(&js_sys::global(), &JsValue::from_str("SharedArrayBuffer"))
            .and_then(|value| value.dyn_into::<Function>())
            .or_else(|_| {
                // If unavailable, obtain the constructor from the module's buffer.
                // <https://html.spec.whatwg.org/multipage/webappapis.html#creating-a-new-javascript-realm>
                //
                // Unshared memory yields an ArrayBuffer constructor; Atomics.wait
                // will then return Err, leaving sleep as a no-op.
                let memory = wasm_bindgen::memory().unchecked_into::<WebAssembly::Memory>();

                Reflect::get(&memory.buffer(), &JsValue::from_str("constructor"))?
                    .dyn_into::<Function>()
            })?;

        let buffer = Reflect::construct(&constructor, &Array::of1(&JsValue::from_f64(4.0)))?;
        let word = Int32Array::new(&buffer);

        Atomics::wait_with_timeout(&word, 0, 0, duration.as_secs_f64() * 1000.0)?;

        Ok(())
    };

    let _ = wait();
}

/// Reports whether this thread may wait on the module's memory, for the mutexes of the `threadsafe` feature.
#[cfg(all(feature = "threadsafe", target_feature = "atomics"))]
pub(crate) fn can_block() -> bool {
    // `Atomics.wait` throws on unshared memory and where the thread may not block, and a zero timeout returns at once.
    let memory = wasm_bindgen::memory().unchecked_into::<WebAssembly::Memory>();
    let words = Int32Array::new(&memory.buffer());
    Atomics::wait_with_timeout(&words, 0, 0, 0.0).is_ok()
}

/// Reports whether the module's memory is shared.
pub(crate) fn memory_is_shared() -> bool {
    let memory = wasm_bindgen::memory().unchecked_into::<WebAssembly::Memory>();
    // A `SharedArrayBuffer` is no `ArrayBuffer` instance. Testing for `ArrayBuffer` needs no
    // `SharedArrayBuffer` global, which browsers omit without cross-origin isolation.
    !memory.buffer().is_instance_of::<ArrayBuffer>()
}

/// Returns UTC Unix milliseconds from JavaScript's clock.
pub(super) fn now_ms() -> Option<i64> {
    let milliseconds = Date::now();
    milliseconds.is_finite().then_some(milliseconds as i64)
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["globalThis", "crypto"], js_name = getRandomValues, catch)]
    fn get_random_values(buf: &js_sys::Uint8Array) -> Result<(), JsValue>;
}

/// Fills a buffer using Web Crypto, without a weak randomness fallback.
pub(super) fn fill_entropy(buf: &mut [u8]) -> bool {
    // Web Crypto limits each getRandomValues request to 65,536 bytes.
    for chunk in buf.chunks_mut(65_536) {
        // Use an unshared JS buffer so Web Crypto also works with shared Wasm memory.
        let array = js_sys::Uint8Array::new_with_length(chunk.len() as u32);
        if get_random_values(&array).is_err() {
            return false;
        }
        array.copy_to(chunk);
    }
    true
}

/// Fills a buffer using Web Crypto, falling back to non-cryptographic randomness.
pub(super) fn random(buf: &mut [u8]) -> usize {
    if !fill_entropy(buf) {
        // Preserve the non-cryptographic VFS fallback, never used for encryption.
        for byte in buf.iter_mut() {
            *byte = (Math::random() * 256.0) as u8;
        }
    }
    buf.len()
}

/// Returns the host's local timezone offset from UTC in seconds at `unix_s`.
pub(super) fn tz_offset(unix_s: i64) -> Option<i32> {
    let date = Date::new(&JsValue::from_f64(unix_s as f64 * 1000.0));
    let offset = date.get_timezone_offset();
    offset.is_finite().then_some(-(offset * 60.0) as i32)
}
