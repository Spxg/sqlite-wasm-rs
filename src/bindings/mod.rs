//! Generated SQLite bindings and SQLite destructor sentinels.

#[cfg(feature = "bindgen")]
mod bindgen {
    include!(concat!(env!("OUT_DIR"), "/bindgen.rs"));
}

#[cfg(all(not(feature = "bindgen"), feature = "sqlite3mc"))]
#[path = "sqlite3mc_bindgen.rs"]
#[rustfmt::skip]
mod bindgen;

#[cfg(all(not(feature = "bindgen"), feature = "sqlcipher"))]
#[path = "sqlcipher_bindgen.rs"]
#[rustfmt::skip]
mod bindgen;

#[cfg(all(
    not(feature = "bindgen"),
    not(feature = "sqlcipher"),
    not(feature = "sqlite3mc")
))]
#[path = "sqlite3_bindgen.rs"]
#[rustfmt::skip]
mod bindgen;

pub use bindgen::*;

use core::mem;

/// Tells SQLite to borrow the supplied buffer without freeing it.
///
/// The caller must keep the buffer valid for as long as the receiving API requires.
#[must_use]
pub fn SQLITE_STATIC() -> sqlite3_destructor_type {
    None
}

/// Tells SQLite to copy the supplied buffer before the receiving call returns.
///
/// This is a SQLite sentinel, not a callable destructor.
#[must_use]
pub fn SQLITE_TRANSIENT() -> sqlite3_destructor_type {
    // SQLite uses -1 as a sentinel for "make your own copy".
    Some(unsafe { mem::transmute::<isize, unsafe extern "C" fn(*mut core::ffi::c_void)>(-1_isize) })
}
