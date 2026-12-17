# `sqlite-wasm-rs` Change Log
--------------------------------------------------------------------------------

## [0.7.1](https://github.com/Spxg/sqlite-wasm-rs/compare/0.7.0...0.7.1)

### Changed

* Update SQLite to 3.55.0.

* Update SQLCipher to 4.22.0 (SQLite 3.55.0) through `sqlcipher-src` 422.0.0.
  [#229](https://github.com/Spxg/sqlite-wasm-rs/pull/229)

* Update SQLite3MC to 2.8.0 (SQLite 3.54.1) through `sqlite3mc-src` 208.0.0.
  [#227](https://github.com/Spxg/sqlite-wasm-rs/pull/227)

  **Compatibility note for `sqlite3mc` users.** The layout of `CipherParams`
  has changed. If you construct it with a Rust struct literal, add
  `m_flags: 0`, `m_aliases: core::ptr::null()` and `m_ops: core::ptr::null()`
  to retain the previous behavior. Use `..` in patterns that omit these fields.

### Fixed

* Fix the undefined `putchar_` symbol when linking Wasm with `--no-gc-sections`
  by switching the shim to `mpaland/printf` 4.2.2 with character output disabled.
  [#230](https://github.com/Spxg/sqlite-wasm-rs/pull/230)
  [#228](https://github.com/Spxg/sqlite-wasm-rs/pull/228)

### sqlite-wasm-vfs 0.3.1

* Add `OpfsSAHPoolUtil::rename` to rename a closed file without copying its
  contents or allocating another slot. It rejects existing destinations and
  leaves journal and WAL files untouched. A crash can interrupt the rename.
  [#231](https://github.com/Spxg/sqlite-wasm-rs/pull/231)

* Add `OpfsSAHPoolUtil::last_error` to read the last VFS error the pool
  reported to SQLite. The error remains available after successful operations.
  [#220](https://github.com/Spxg/sqlite-wasm-rs/pull/220)

--------------------------------------------------------------------------------

## [0.7.0](https://github.com/Spxg/sqlite-wasm-rs/compare/0.6.3...0.7.0)

### Breaking changes

* Remove `libsqlite3-sys` compatibility helpers (`Error`, `ErrorCode`, `error_code`,
  and `Default` impls for `sqlite3_vtab` and `sqlite3_vtab_cursor`). `SQLITE_STATIC`
  and `SQLITE_TRANSIENT` remain available.

* Simplify link-time C ABI host hooks when `wasm-bindgen` is disabled to four
  functions (`sqlite_wasm_sleep`, `sqlite_wasm_now_ms`, `sqlite_wasm_random`, and
  `sqlite_wasm_tz_offset`, returning `0` on success). Make the `host` module private
  (`host::OK`, `host::Error`, `host::Result`, and `host::LocalTime` are removed;
  `WasmOsCallback` remains exported at the crate root).

* Trim non-essential default SQLite compile flags (`SQLITE_DEFAULT_CACHE_SIZE=-16384`,
  `SQLITE_DEFAULT_PAGE_SIZE=8192`, `SQLITE_ENABLE_BYTECODE_VTAB`,
  `SQLITE_ENABLE_DBPAGE_VTAB`, `SQLITE_ENABLE_STMTVTAB`,
  `SQLITE_ENABLE_OFFSET_SQL_FUNC`, and `SQLITE_ENABLE_UNKNOWN_SQL_FUNCTION`).
  Re-enable any needed flags through `SQLITE_WASM_RS_FLAGS`.

### Added

* Add an optional `bindings` feature (enabled by default) gating the Rust SQLite
  bindings so crates such as `libsqlite3-sys` can disable it with
  `default-features = false` and link only the bundled SQLite C library and shim.

* Expose `sqlite3_close_v2`, `sqlite3_create_collation`, `sqlite3_create_function`,
  `sqlite3_create_module`, and `sqlite3_prepare` in the generated bindings by
  removing `libsqlite3-sys`-only bindgen blocklists.

### Changed

* Update SQLCipher to 4.21.0 through `sqlcipher-src` 421.0.0.
  [#224](https://github.com/Spxg/sqlite-wasm-rs/pull/224)

* Update SQLite3MC to 2.7.1 (SQLite 3.54.1) through `sqlite3mc-src` 207.1.0.
  [#225](https://github.com/Spxg/sqlite-wasm-rs/pull/225)

* Move `sqlite3_load_extension` and `sqlite3_enable_load_extension` stubs into
  `shim/sqlite3_stub.c` as internal C symbols and call the `wasm-bindgen` host
  adapter directly without `#[export_name]`, avoiding Wasm export pollution.

* Compute `struct tm` from Unix time and UTC offset in `shim`, use `Date::now()`
  in the `wasm-bindgen` clock adapter, and use `alloc::alloc::alloc_zeroed` in
  `rust_sqlite_wasm_calloc`.

### Fixed

* Validate pointer and length bounds in `rust_sqlite_wasm_getentropy` and
  `rust_sqlite_wasm_localtime`, clamp sub-microsecond non-zero sleeps to `1` us,
  and validate `getTimezoneOffset()` finiteness.

--------------------------------------------------------------------------------

## [0.6.3](https://github.com/Spxg/sqlite-wasm-rs/compare/0.6.2...0.6.3)

### Changed

* Update SQLite to 3.54.1.
  [#214](https://github.com/Spxg/sqlite-wasm-rs/pull/214)

* Update SQLite3MC to 2.6.1 through `sqlite3mc-src` 206.1.0.
  [#213](https://github.com/Spxg/sqlite-wasm-rs/pull/213)

* Update SQLCipher to 4.20.0 through `sqlcipher-src` 420.0.0.
  [#212](https://github.com/Spxg/sqlite-wasm-rs/pull/212)

### Fixed

* Fix invalid Wasm modules and unresolved `putchar_` references when linking
  alongside another libc by giving the shim's musl internals and printf functions
  private symbol names.
  [#218](https://github.com/Spxg/sqlite-wasm-rs/pull/218)

--------------------------------------------------------------------------------

## [0.6.2](https://github.com/Spxg/sqlite-wasm-rs/compare/0.6.1...0.6.2)

### Added

* SQLCipher encryption through the `sqlcipher` feature, built from `sqlcipher-src`
  with LibTomCrypt. The `sqlcipher` and `sqlite3mc` features are mutually exclusive.
  [#194](https://github.com/Spxg/sqlite-wasm-rs/pull/194)

* `SQLITE_WASM_RS_FLAGS` for custom SQLite compile options, supporting `-D`, `-U`
  and bare `SQLITE_` names. Options apply to both C compilation and binding generation.
  [#209](https://github.com/Spxg/sqlite-wasm-rs/pull/209)

### Changed

* Use JavaScript `Atomics.wait` for `wasm-bindgen` sleep, removing the requirement
  for Wasm atomics and unstable Rust atomic-wait intrinsics.
  [#207](https://github.com/Spxg/sqlite-wasm-rs/pull/207)

### Fixed

* Make `sqlite3_sleep` return immediately on browser main threads and when
  synchronous waiting is unavailable.
  [#203](https://github.com/Spxg/sqlite-wasm-rs/pull/203)

* Fix Web Crypto entropy generation with shared Wasm memory by using an unshared
  JavaScript buffer.
  [#207](https://github.com/Spxg/sqlite-wasm-rs/pull/207)

--------------------------------------------------------------------------------

## [0.6.1](https://github.com/Spxg/sqlite-wasm-rs/compare/0.6.0...0.6.1)

### Changed

* Relax build dependency requirements to `cc = "1"` and `bindgen = "0.73"`.

--------------------------------------------------------------------------------

## [0.6.0](https://github.com/Spxg/sqlite-wasm-rs/compare/0.5.5...0.6.0)

Changes since 0.5.5, covering `sqlite-wasm-rs` 0.6.0, `rsqlite-vfs` 0.2.0
and `sqlite-wasm-vfs` 0.3.0.

### Breaking changes

* No features are enabled by default. Enable `wasm-bindgen` in `sqlite-wasm-rs`
  for the JavaScript host adapter, and `sahpool` in `sqlite-wasm-vfs` for OPFS.
  Without `wasm-bindgen`, applications must supply the C ABI host hooks.

* Remove `relaxed_idb` support. Its asynchronous persistence did not meet
  SQLite's synchronous durability requirements.

* Replace `sqlite_wasm_rs::utils` with `sqlite_wasm_rs::vfs`. Access `MemVfsUtil`
  and `MemVfsError` through `vfs::memvfs` instead of the crate root.

* Redesign `VfsStore` around owned per-open handles, associated `File`/`AppData`
  types and typed open options. `open_file` takes `OpenRequest` and returns
  `OpenedFile`; backends implement close, access, path resolution and deletion.

* Use `u64` for file offsets and lengths. `VfsFile::read` now takes `&mut self`
  and returns a byte count. Replace `flush` with `sync(SyncOptions)` and require
  lock delegates; deletion receives `sync_dir`.

* Make `OsCallback` instance-based through `SQLiteVfs::Os` and `os`. Clocks
  return a result and randomness reports the number of bytes filled.
  Backends own diagnostic storage and synchronization; `VfsError` uses typed
  SQLite/OS codes and borrowed or owned messages.

* Make raw VFS construction, lookup and registration unsafe. `register_vfs`
  returns `VfsRegistration` with explicit unsafe `unregister`; dropping the
  handle leaves the VFS registered. Raw file access no longer returns static references.

* Separate memory VFS installation from management: use fallible
  `memvfs::install(os, default_vfs)` and non-generic `MemVfsUtil::get()`.
  Installation, lookup and uninstallation require unsafe, same-thread access.

* Move management methods to `VfsFilesManager`: `remove`, `clear`, `contains`,
  `names`, `len` and `is_empty`, all returning `Result`. Memory VFS management
  uses `Infallible`; SAH queries reject paused, uninstalled, busy or
  recovery-required states.
  Move import/export methods to `transfer::DbTransfer`; import these traits to
  call their methods. Unchecked imports preserve all bytes and no longer take `clear_wal`.

* Make registration, memory VFS and transfer errors non-exhaustive. Common
  transfer failures use `MemVfsError::Transfer` or `OpfsSAHError::Transfer`,
  replacing duplicate backend-specific import/export variants.

* Rename SAH pool methods to `capacity`, `ensure_capacity`, `pause` and `resume`;
  capacity values use `usize`. Add unsafe `uninstall`; `install` now requires
  `OsCallback + Default + 'static`. Limit database names to 499 UTF-8 bytes for
  SAH pools and 1012 for memvfs, reserving space for journal suffixes.

* Remove `xOpenImpl`, `xCloseImpl`, `memvfs::MemFile`, public helper macros,
  `random_name`, `SQLITE3_HEADER`, `check_import_db` and `check_db_and_page_size`.
  Move `ImportDbError` to `transfer`.

### Added

* C ABI host adapters, with `host-js` and `host-c` examples for environments
  without wasm-bindgen.

* `SQLITE_WASM_RS_SOURCE_DIR` for custom SQLite or SQLite3MC amalgamations.
  Enable `bindgen` to generate bindings from the selected headers.

* Reusable chunked import/export through `DbTransfer`, implemented by memvfs
  and SAH pools. Transfers use `u64` lengths without requiring a full-image buffer;
  unfinished imports are discarded. Memory and backend limits still apply.

### Changed

* Update SQLite to 3.53.4, SQLite3MC to 2.5.1 and printf to 6.4.0.

* Default `SQLiteVfs::VERSION` to 2 and `SQLiteIoMethods::VERSION` to 1.
  Add typed delegates for size hints, sector size and device characteristics.

* Remove `hashbrown` from `rsqlite-vfs`, retaining `no_std` support, and replace
  Tokio with `futures-util` in `sqlite-wasm-vfs`.

* Use SQLite's own error messages in `code_to_str`. Expand the doc-hidden
  `test_suite` for custom VFS implementations and provide a native VFS example.

### Fixed

* Correct default VFS callback buffer handling, short reads, time conversion,
  diagnostics and unsupported operations. Preserve SQLite filename URI metadata
  and fix registration ownership, cleanup and reinstallation.

* Fix memory-file truncation, sparse writes and allocation failure handling.
  Preserve open-file identity after deletion/recreation and enforce exclusive creation.

* Fix SAH hot-journal recovery, persistent namespace updates and header validation.
  Recover resources after failures or cancellation, prevent overlapping directory
  ownership and preserve invalid files for recovery. Transfers reject open files
  and nonempty journal/WAL sidecars; the on-disk pool format is unchanged.

* Fix C allocation overflow/null handling, entropy buffer initialization and
  invalid local-time handling. Split Web Crypto requests at 64 KiB. Correct the
  extension symbol callback signature and refresh SQLite configuration constants.

--------------------------------------------------------------------------------

## [0.5.5](https://github.com/Spxg/sqlite-wasm-rs/compare/0.5.4...0.5.5)

* Minimal `cc` version.
  [#175](https://github.com/Spxg/sqlite-wasm-rs/pull/175)

--------------------------------------------------------------------------------

## [0.5.4](https://github.com/Spxg/sqlite-wasm-rs/compare/0.5.3...0.5.4)

### Changed

* Make crates compile on 1.81.0.
  [#172](https://github.com/Spxg/sqlite-wasm-rs/pull/172)

--------------------------------------------------------------------------------

## [0.5.3](https://github.com/Spxg/sqlite-wasm-rs/compare/0.5.2...0.5.3)

### Changed

* Bump SQLite Version to 3.53.0 and SQLite3MC Version to 2.3.3.
  [#171](https://github.com/Spxg/sqlite-wasm-rs/pull/171)

--------------------------------------------------------------------------------

## [0.5.2](https://github.com/Spxg/sqlite-wasm-rs/compare/0.5.1...0.5.2)

### Added

* Introduced the `rsqlite-vfs` crate.
  [#156](https://github.com/Spxg/sqlite-wasm-rs/pull/156)

### Changed

* Bump SQLite Version to 3.51.2 and SQLite3MC Version to 2.2.7.
  [#168](https://github.com/Spxg/sqlite-wasm-rs/pull/168)

--------------------------------------------------------------------------------

## [0.5.1](https://github.com/Spxg/sqlite-wasm-rs/compare/0.5.0...0.5.1)

### Changed

* Removed emcc requirement.
  [#157](https://github.com/Spxg/sqlite-wasm-rs/pull/157)

--------------------------------------------------------------------------------

## [0.5.0](https://github.com/Spxg/sqlite-wasm-rs/compare/0.4.8...0.5.0)

### Added

* New crate `sqlite-wasm-vfs`: some experimental VFS implementations.
  [#146](https://github.com/Spxg/sqlite-wasm-rs/pull/146)

* Added `no_std` support for `sqlite-wasm-rs`.
  [#149](https://github.com/Spxg/sqlite-wasm-rs/pull/149)

### Changed

* Moved `relaxed-idb` vfs to `sqlite-wasm-vfs`.
  [#146](https://github.com/Spxg/sqlite-wasm-rs/pull/146)

* Removed `relaxed-idb`, `precompiled`, `custom-libc`, `bundled` features.
  [#146](https://github.com/Spxg/sqlite-wasm-rs/pull/146)

* Renamed `buildtime-bindgen` feature to `bindgen`.
  [#146](https://github.com/Spxg/sqlite-wasm-rs/pull/146)

* Bump MSRV to 1.82.0.
  [#148](https://github.com/Spxg/sqlite-wasm-rs/pull/148)

* Moved `opfs-sahpool` vfs to `sqlite-wasm-vfs`.
  [#149](https://github.com/Spxg/sqlite-wasm-rs/pull/149)

--------------------------------------------------------------------------------

## [0.4.8](https://github.com/Spxg/sqlite-wasm-rs/compare/0.4.7...0.4.8)

### Changed

* Bump SQLite Version to 3.51.1 and SQLite3MC Version to 2.2.6
  [#124](https://github.com/Spxg/sqlite-wasm-rs/pull/145)

--------------------------------------------------------------------------------

## [0.4.7](https://github.com/Spxg/sqlite-wasm-rs/compare/0.4.6...0.4.7)

### Added

* Added comment about incorrect implementation of `Send` + `Sync`.
  [#125](https://github.com/Spxg/sqlite-wasm-rs/pull/125)

* Added `sqlite-vec` extension support.
  [#130](https://github.com/Spxg/sqlite-wasm-rs/pull/130)

### Changed

* Reduced the use of `JsValue` in opfs-sahpool VFS.
  [#124](https://github.com/Spxg/sqlite-wasm-rs/pull/124)

--------------------------------------------------------------------------------

## [0.4.6](https://github.com/Spxg/sqlite-wasm-rs/compare/0.4.5...0.4.6)

### Added

* Added `sqlite3_os_end` C interface.
  [#117](https://github.com/Spxg/sqlite-wasm-rs/pull/117)

* Added `pause_vfs`, `unpause_vfs`, and `is_paused` to `opfs-sahpool` VFS.
  [#121](https://github.com/Spxg/sqlite-wasm-rs/pull/121)

--------------------------------------------------------------------------------

## [0.4.5](https://github.com/Spxg/sqlite-wasm-rs/compare/0.4.4...0.4.5)

### Changed

* Moved VFS documentation to source files.
  [#112](https://github.com/Spxg/sqlite-wasm-rs/pull/112)

* Removed unnecessary `thread_local` used.
  [#113](https://github.com/Spxg/sqlite-wasm-rs/pull/113)
