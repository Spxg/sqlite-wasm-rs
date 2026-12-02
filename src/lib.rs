#![doc = include_str!("../README.md")]
#![no_std]
#![cfg_attr(
    all(feature = "threadsafe", target_feature = "atomics"),
    feature(stdarch_wasm_atomic_wait, thread_local)
)]
#![allow(clippy::missing_safety_doc)]
#![allow(non_upper_case_globals)]
#![allow(non_camel_case_types)]
#![allow(non_snake_case)]

extern crate alloc;

#[cfg(feature = "bindings")]
#[allow(clippy::type_complexity)]
mod bindings;
mod host;
#[cfg(feature = "threadsafe")]
mod mutex;
mod shim;

/// Types and utilities for implementing SQLite VFS.
#[doc(inline)]
pub use rsqlite_vfs as vfs;

/// Raw C-style bindings to the underlying `libsqlite3` library.
#[cfg(feature = "bindings")]
pub use bindings::*;

pub use host::WasmOsCallback;

#[cfg(feature = "wasm-bindgen")]
pub use host::{memvfs_util, MemVfsUtilError};
