//! C runtime hooks used by the bundled SQLite library.

use crate::{host, WasmOsCallback};
use core::alloc::Layout;
use core::ffi::{c_char, c_int, c_long, c_longlong, c_void};
use core::ptr;

type c_size_t = usize;
type c_time_t = c_longlong;

/// Matches [Emscripten's `struct tm`](https://github.com/emscripten-core/emscripten/blob/df69e2ccc287beab6f580f33b33e6b5692f5d20b/system/lib/libc/musl/include/time.h#L40).
#[repr(C)]
pub struct tm {
    pub tm_sec: c_int,
    pub tm_min: c_int,
    pub tm_hour: c_int,
    pub tm_mday: c_int,
    pub tm_mon: c_int,
    pub tm_year: c_int,
    pub tm_wday: c_int,
    pub tm_yday: c_int,
    pub tm_isdst: c_int,
    pub tm_gmtoff: c_long,
    pub tm_zone: *mut c_char,
}

/// Supplies secure entropy to SQLite3MC, returning `0` on success or `-1` on failure.
///
/// Uses the host's secure entropy hook, without a weak fallback or errno reporting.
///
/// # Safety
///
/// For a nonzero length, `buf` must be exclusively writable for `buf_len` bytes
/// in one allocation, with `buf_len <= isize::MAX`. Contents may be uninitialized.
/// A null pointer is allowed only when `buf_len` is zero.
#[no_mangle]
pub unsafe extern "C" fn rust_sqlite_wasm_getentropy(buf: *mut u8, buf_len: c_size_t) -> c_int {
    if buf_len == 0 {
        return 0;
    }
    if buf.is_null() || buf_len > isize::MAX as usize {
        return -1;
    }

    // C output buffers need not be initialized, but a Rust byte slice must be.
    ptr::write_bytes(buf, 0, buf_len);
    if host::fill_entropy(core::slice::from_raw_parts_mut(buf, buf_len)) {
        0
    } else {
        -1
    }
}

/// Reports a C assertion failure by panicking; cannot unwind through the C ABI.
///
/// # Safety
///
/// `expr`, `file` and `func` must point to readable, NUL-terminated strings.
#[no_mangle]
pub unsafe extern "C" fn rust_sqlite_wasm_assert_fail(
    expr: *const c_char,
    file: *const c_char,
    line: c_int,
    func: *const c_char,
) {
    let expr = core::ffi::CStr::from_ptr(expr).to_string_lossy();
    let file = core::ffi::CStr::from_ptr(file).to_string_lossy();
    let func = core::ffi::CStr::from_ptr(func).to_string_lossy();
    panic!("Assertion failed: {expr} ({file}: {func}: {line})");
}

#[no_mangle]
pub unsafe extern "C" fn rust_sqlite_wasm_abort() {
    core::unreachable!();
}

fn unix_to_tm(unix_s: i64, offset_s: i32) -> Option<tm> {
    let local_s = unix_s.checked_add(i64::from(offset_s))?;
    let days = local_s.div_euclid(86_400);
    let secs = local_s.rem_euclid(86_400) as i32;
    // Howard Hinnant's civil-from-days algorithm (proleptic Gregorian calendar).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as i32;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as i32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    let tm_year = c_int::try_from(year - 1900).ok()?;
    const MONTH_DAYS: [i32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let yearday = MONTH_DAYS[(month - 1) as usize] + (day - 1) + i32::from(month > 2 && leap);
    let weekday = (days + 4).rem_euclid(7) as i32;

    Some(tm {
        tm_sec: secs % 60,
        tm_min: (secs % 3600) / 60,
        tm_hour: secs / 3600,
        tm_mday: day,
        tm_mon: month - 1,
        tm_year,
        tm_wday: weekday,
        tm_yday: yearday,
        tm_isdst: -1,
        tm_gmtoff: offset_s as c_long,
        tm_zone: ptr::null_mut(),
    })
}

/// Converts host calendar fields to the C ABI. A failed conversion returns null.
///
/// The result uses static storage, overwritten by the next successful call.
///
/// # Safety
///
/// `t` must be aligned and readable. Serialize calls and accesses to the returned
/// storage, and never free the returned pointer.
#[no_mangle]
pub unsafe extern "C" fn rust_sqlite_wasm_localtime(t: *const c_time_t) -> *mut tm {
    // Single shared buffer, matches libc behavior; assumes no concurrent callers.
    static mut TM: tm = tm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 0,
        tm_mon: 0,
        tm_year: 0,
        tm_wday: 0,
        tm_yday: 0,
        tm_isdst: 0,
        tm_gmtoff: 0,
        tm_zone: ptr::null_mut(),
    };
    if t.is_null() {
        return ptr::null_mut();
    }
    let Some(offset_s) = host::tz_offset(*t) else {
        return ptr::null_mut();
    };
    let Some(local) = unix_to_tm(*t, offset_s) else {
        return ptr::null_mut();
    };
    ptr::addr_of_mut!(TM).write(local);
    ptr::addr_of_mut!(TM)
}

// Match dlmalloc's two-word alignment:
// https://github.com/alexcrichton/dlmalloc-rs/blob/fb116603713825b43b113cc734bb7d663cb64be9/src/dlmalloc.rs#L141
const ALIGN: usize = core::mem::size_of::<usize>() * 2;

fn allocation_layout(size: usize) -> Option<Layout> {
    Layout::from_size_align(size.checked_add(ALIGN)?, ALIGN).ok()
}

#[inline]
unsafe fn alloc_with(size: usize, alloc_fn: unsafe fn(Layout) -> *mut u8) -> *mut c_void {
    let Some(layout) = allocation_layout(size) else {
        return ptr::null_mut();
    };

    let ptr = alloc_fn(layout);
    if ptr.is_null() {
        return ptr::null_mut();
    }
    // Store size for free/realloc; pointer returned is offset by ALIGN.
    *ptr.cast::<usize>() = size;

    ptr.add(ALIGN).cast()
}

#[no_mangle]
pub unsafe extern "C" fn rust_sqlite_wasm_malloc(size: c_size_t) -> *mut c_void {
    alloc_with(size, alloc::alloc::alloc)
}

/// Frees an allocation from this shim; a null pointer is a no-op.
///
/// # Safety
///
/// A non-null `ptr` must be a live allocation returned by this shim's allocation
/// functions. No references or other accesses to the allocation may remain.
#[no_mangle]
pub unsafe extern "C" fn rust_sqlite_wasm_free(ptr: *mut c_void) {
    if ptr.is_null() {
        return;
    }

    let ptr: *mut u8 = ptr.sub(ALIGN).cast();
    let size = *(ptr.cast::<usize>());

    // This size was validated before allocating the block.
    let layout = Layout::from_size_align_unchecked(size + ALIGN, ALIGN);
    alloc::alloc::dealloc(ptr, layout);
}

/// Resizes an allocation, leaving it intact on failure. Null acts as `malloc`.
///
/// # Safety
///
/// A non-null `ptr` must be a live allocation returned by this shim's allocation
/// functions. No references or other accesses to the allocation may remain.
#[no_mangle]
pub unsafe extern "C" fn rust_sqlite_wasm_realloc(
    ptr: *mut c_void,
    new_size: c_size_t,
) -> *mut c_void {
    if ptr.is_null() {
        return rust_sqlite_wasm_malloc(new_size);
    }
    let Some(new_layout) = allocation_layout(new_size) else {
        // A failed realloc must leave the original allocation intact.
        return ptr::null_mut();
    };

    let ptr: *mut u8 = ptr.sub(ALIGN).cast();
    let size = *(ptr.cast::<usize>());

    // The old size was validated before allocating the block.
    let layout = Layout::from_size_align_unchecked(size + ALIGN, ALIGN);
    let ptr = alloc::alloc::realloc(ptr, layout, new_layout.size());

    if ptr.is_null() {
        return ptr::null_mut();
    }
    *ptr.cast::<usize>() = new_size;

    ptr.add(ALIGN).cast()
}

#[no_mangle]
pub unsafe extern "C" fn rust_sqlite_wasm_calloc(num: c_size_t, size: c_size_t) -> *mut c_void {
    match num.checked_mul(size) {
        Some(total) => alloc_with(total, alloc::alloc::alloc_zeroed),
        None => ptr::null_mut(),
    }
}

/// Installs the default memory VFS during SQLite initialization.
///
/// # Safety
///
/// Must satisfy [`rsqlite_vfs::memvfs::install`]'s threading and ownership contract.
#[no_mangle]
pub unsafe extern "C" fn sqlite3_os_init() -> core::ffi::c_int {
    // SAFETY: SQLite calls this after its mutex subsystem is initialized.
    #[cfg(feature = "threadsafe")]
    if host::memory_is_shared() && unsafe { no_op_mutex() } {
        return rsqlite_vfs::ffi::SQLITE_MISUSE;
    }
    match rsqlite_vfs::memvfs::install(WasmOsCallback, true) {
        Ok(_) => rsqlite_vfs::ffi::SQLITE_OK,
        Err(_) => rsqlite_vfs::ffi::SQLITE_ERROR,
    }
}

/// Reports whether SQLite runs on its no-op mutex, which returns one address for every static mutex.
///
/// # Safety
///
/// SQLite's mutex subsystem is initialized.
#[cfg(feature = "threadsafe")]
unsafe fn no_op_mutex() -> bool {
    use crate::bindings::{sqlite3_mutex_alloc, SQLITE_MUTEX_STATIC_MAIN, SQLITE_MUTEX_STATIC_MEM};
    // SAFETY: the caller guarantees an initialized mutex subsystem, and static mutexes are never freed.
    unsafe {
        sqlite3_mutex_alloc(SQLITE_MUTEX_STATIC_MAIN)
            == sqlite3_mutex_alloc(SQLITE_MUTEX_STATIC_MEM)
    }
}

/// Reclaims the memory VFS during SQLite shutdown.
///
/// # Safety
///
/// Must satisfy [`rsqlite_vfs::memvfs::uninstall`]'s cleanup and threading contract.
#[no_mangle]
pub unsafe extern "C" fn sqlite3_os_end() -> core::ffi::c_int {
    match rsqlite_vfs::memvfs::uninstall() {
        Ok(()) => rsqlite_vfs::ffi::SQLITE_OK,
        Err(_) => rsqlite_vfs::ffi::SQLITE_ERROR,
    }
}

#[cfg(all(test, feature = "bindings", feature = "wasm-bindgen"))]
mod tests {
    use super::*;
    use crate::{
        sqlite3_close, sqlite3_column_count, sqlite3_column_text, sqlite3_column_type,
        sqlite3_finalize, sqlite3_initialize, sqlite3_open, sqlite3_prepare_v3, sqlite3_shutdown,
        sqlite3_step, SQLITE_DONE, SQLITE_OK, SQLITE_ROW, SQLITE_TEXT,
    };
    use rsqlite_vfs::transfer::DbTransfer;
    use rsqlite_vfs::VfsFilesManager;

    use wasm_bindgen_test::wasm_bindgen_test;

    #[wasm_bindgen_test]
    fn test_initialize_shutdown() {
        unsafe {
            assert_eq!(sqlite3_initialize(), SQLITE_OK, "failed to initialize");
            let util = crate::vfs::memvfs::MemVfsUtil::get().unwrap();
            let original_default = crate::sqlite3_vfs_find(core::ptr::null());
            for name in ["", "hidden\0suffix"] {
                assert!(matches!(
                    util.import_db_unchecked(name, &[42; 512]),
                    Err(crate::vfs::memvfs::MemVfsError::InvalidFilename)
                ));
            }
            assert!(util.is_empty().unwrap());
            assert_eq!(crate::sqlite3_vfs_find(core::ptr::null()), original_default);
            util.import_db_unchecked("survives-shutdown.db", &[42; 512])
                .unwrap();
            assert!(matches!(
                util.import_db_unchecked("survives-shutdown.db", &[99; 512]),
                Err(crate::vfs::memvfs::MemVfsError::AlreadyExists(_))
            ));
            assert_eq!(sqlite3_shutdown(), SQLITE_OK, "failed to shutdown");
            assert!(util.contains("survives-shutdown.db").unwrap());
            assert_eq!(util.len().unwrap(), 1);
            assert_eq!(util.names().unwrap(), ["survives-shutdown.db"]);
            assert_eq!(util.export_db("survives-shutdown.db").unwrap(), [42; 512]);
            let new_util = crate::vfs::memvfs::MemVfsUtil::get().unwrap();
            assert!(!new_util.contains("survives-shutdown.db").unwrap());
            util.remove("survives-shutdown.db").unwrap();
            assert_eq!(sqlite3_shutdown(), SQLITE_OK, "failed to shutdown again");

            // Raw unregistration removes registry membership, not ownership.
            use alloc::sync::Arc;
            use core::time::Duration;
            use rsqlite_vfs::{memvfs, OsCallback, VfsResult};
            struct TrackedOs {
                _token: Arc<()>,
            }
            impl OsCallback for TrackedOs {
                fn sleep(&self, duration: Duration) {
                    WasmOsCallback.sleep(duration);
                }
                fn random(&self, bytes: &mut [u8]) -> usize {
                    WasmOsCallback.random(bytes)
                }
                fn epoch_timestamp_in_ms(&self) -> VfsResult<i64> {
                    WasmOsCallback.epoch_timestamp_in_ms()
                }
            }
            assert_eq!(sqlite3_initialize(), SQLITE_OK);
            memvfs::uninstall().unwrap();
            let token = Arc::new(());
            let util = memvfs::install(
                TrackedOs {
                    _token: token.clone(),
                },
                true,
            )
            .unwrap();
            util.import_db_unchecked("detached.db", &[42; 512]).unwrap();
            let original = crate::sqlite3_vfs_find(c"memvfs".as_ptr());
            assert_eq!(crate::sqlite3_vfs_unregister(original), SQLITE_OK);
            let reinstalled = memvfs::install(WasmOsCallback, true).unwrap();
            assert_eq!(crate::sqlite3_vfs_find(c"memvfs".as_ptr()), original);
            assert_eq!(reinstalled.export_db("detached.db").unwrap(), [42; 512]);
            drop(util);
            drop(reinstalled);
            assert_eq!(Arc::strong_count(&token), 2);
            assert_eq!(crate::sqlite3_vfs_unregister(original), SQLITE_OK);
            memvfs::uninstall().unwrap();
            assert_eq!(Arc::strong_count(&token), 1);
            assert_eq!(sqlite3_shutdown(), SQLITE_OK);
        }
    }

    #[wasm_bindgen_test]
    fn test_random_get() {
        let mut buf = core::mem::MaybeUninit::<[u8; 32]>::uninit();
        assert_eq!(
            unsafe { rust_sqlite_wasm_getentropy(buf.as_mut_ptr().cast(), 32) },
            0
        );
        assert_eq!(
            unsafe { rust_sqlite_wasm_getentropy(ptr::null_mut(), 0) },
            0
        );

        // Must succeed using crypto itself, not the VFS's Math.random fallback.
        let mut large = alloc::vec![0; 65_537];
        assert!(host::fill_entropy(&mut large));
    }

    #[wasm_bindgen_test]
    fn test_memory() {
        unsafe {
            rust_sqlite_wasm_free(ptr::null_mut());
            let ptr1 = rust_sqlite_wasm_realloc(ptr::null_mut(), 10);
            assert!(!ptr1.is_null());
            ptr::write_bytes(ptr1.cast::<u8>(), 42, 10);
            let ptr2 = rust_sqlite_wasm_realloc(ptr1, 100);
            assert!(!ptr2.is_null());
            assert_eq!(
                core::slice::from_raw_parts(ptr2.cast::<u8>(), 10),
                &[42; 10]
            );
            for size in [usize::MAX, isize::MAX as usize, isize::MAX as usize - ALIGN] {
                assert!(rust_sqlite_wasm_malloc(size).is_null());
                assert!(rust_sqlite_wasm_realloc(ptr2, size).is_null());
                assert_eq!(
                    core::slice::from_raw_parts(ptr2.cast::<u8>(), 10),
                    &[42; 10]
                );
            }
            rust_sqlite_wasm_free(ptr2);
            assert!(rust_sqlite_wasm_calloc(usize::MAX / 2 + 1, 2).is_null());

            let ptr: *mut u8 = rust_sqlite_wasm_calloc(2, 8).cast();
            assert!(!ptr.is_null());
            let buf = core::slice::from_raw_parts(ptr, 2 * 8);

            assert!(buf.iter().all(|&x| x == 0));
            rust_sqlite_wasm_free(ptr.cast());
        }
    }

    #[wasm_bindgen_test]
    fn test_localtime_sqlite() {
        unsafe {
            let mut db = core::ptr::null_mut();
            let ret = sqlite3_open(c":memory:".as_ptr().cast(), &mut db as *mut _);
            assert_eq!(ret, SQLITE_OK);
            let mut stmt = core::ptr::null_mut();
            let ret = sqlite3_prepare_v3(
                db,
                c"SELECT datetime('now', 'localtime');".as_ptr().cast(),
                -1,
                0,
                &mut stmt as *mut _,
                core::ptr::null_mut(),
            );
            assert_eq!(ret, SQLITE_OK);
            assert_eq!(sqlite3_step(stmt), SQLITE_ROW);
            assert_eq!(sqlite3_column_count(stmt), 1);
            assert_eq!(sqlite3_column_type(stmt, 0), SQLITE_TEXT);
            assert!(!sqlite3_column_text(stmt, 0).is_null());
            assert_eq!(sqlite3_step(stmt), SQLITE_DONE);
            assert_eq!(sqlite3_finalize(stmt), SQLITE_OK);
            assert_eq!(sqlite3_close(db), SQLITE_OK);
        }
    }

    #[wasm_bindgen_test]
    fn test_localtime() {
        let tm = unsafe { rust_sqlite_wasm_localtime(&1733976732) };
        assert!(!tm.is_null());
        let tm = unsafe { &*tm };
        let gmtoff = tm.tm_gmtoff / 3600;

        assert_eq!(tm.tm_year, 2024 - 1900);
        assert_eq!(tm.tm_mon, 12 - 1);
        assert_eq!(tm.tm_mday, 12);
        assert_eq!(tm.tm_hour as core::ffi::c_long, 12 - 8 + gmtoff);
        assert_eq!(tm.tm_min, 12);
        assert_eq!(tm.tm_sec, 12);
        assert_eq!(tm.tm_wday, 4);
        assert_eq!(tm.tm_yday, 346);
        assert!(unsafe { rust_sqlite_wasm_localtime(ptr::null()) }.is_null());
        assert_eq!(
            unsafe { rust_sqlite_wasm_getentropy(ptr::null_mut(), 1) },
            -1
        );
        assert_eq!(
            unsafe {
                rust_sqlite_wasm_getentropy(
                    ptr::NonNull::dangling().as_ptr(),
                    isize::MAX as usize + 1,
                )
            },
            -1
        );
    }

    #[wasm_bindgen_test]
    fn test_unix_to_tm_edges() {
        // (unix_s, offset_s, year, mon(1..12), day, hour, min, sec, wday(0=Sun), yday)
        let cases = [
            (0, 0, 1970, 1, 1, 0, 0, 0, 4, 0),
            (-1, 0, 1969, 12, 31, 23, 59, 59, 3, 364),
            (0, -18_000, 1969, 12, 31, 19, 0, 0, 3, 364),
            (86_399, 3_600, 1970, 1, 2, 0, 59, 59, 5, 1),
            (951_782_400, 0, 2000, 2, 29, 0, 0, 0, 2, 59),
            (1_709_164_800, 0, 2024, 2, 29, 0, 0, 0, 4, 59),
            (4_107_542_400, 0, 2100, 3, 1, 0, 0, 0, 1, 59),
        ];
        for (unix_s, offset_s, y, m, d, h, min, s, wday, yday) in cases {
            let tm = unix_to_tm(unix_s, offset_s).unwrap();
            assert_eq!(tm.tm_year, y - 1900);
            assert_eq!(tm.tm_mon, m - 1);
            assert_eq!(tm.tm_mday, d);
            assert_eq!(tm.tm_hour, h);
            assert_eq!(tm.tm_min, min);
            assert_eq!(tm.tm_sec, s);
            assert_eq!(tm.tm_wday, wday);
            assert_eq!(tm.tm_yday, yday);
            assert_eq!(tm.tm_gmtoff, offset_s as c_long);
        }
        assert!(unix_to_tm(i64::MAX, 1).is_none());
    }
}
