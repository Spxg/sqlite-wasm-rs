[![Crates.io](https://img.shields.io/crates/v/sqlite-wasm-rs.svg)](https://crates.io/crates/sqlite-wasm-rs)

`wasm32-unknown-unknown` bindings to the libsqlite3 library. Try it in the [playground](https://sqlight.dev).

## Usage

```toml
[dependencies]
sqlite-wasm-rs = { version = "0.7", features = ["wasm-bindgen"] }
```

```toml
[dependencies]
# Encryption is supported by SQLite3MultipleCiphers
# See <https://utelle.github.io/SQLite3MultipleCiphers>
sqlite-wasm-rs = { version = "0.7", features = ["wasm-bindgen", "sqlite3mc"] }
```

```toml
[dependencies]
# Encryption is supported by SQLCipher
# See <https://www.zetetic.net/sqlcipher/>
sqlite-wasm-rs = { version = "0.7", features = ["wasm-bindgen", "sqlcipher"] }
```

Raw C-style Rust bindings are gated behind the default `bindings` feature.
Disable it with `default-features = false` when linking SQLite through another FFI crate such as `libsqlite3-sys`.

```rust
use sqlite_wasm_rs as ffi;

fn open_db() {
    // open with memory vfs
    let mut db = std::ptr::null_mut();
    let ret = unsafe {
        ffi::sqlite3_open_v2(
            c"mem.db".as_ptr().cast(),
            &mut db as *mut _,
            ffi::SQLITE_OPEN_READWRITE | ffi::SQLITE_OPEN_CREATE,
            std::ptr::null()
        )
    };
    assert_eq!(ffi::SQLITE_OK, ret);
    assert_eq!(unsafe { ffi::sqlite3_close(db) }, ffi::SQLITE_OK);
}
```

## About VFS

```toml
[dependencies]
sqlite-wasm-vfs = { version = "0.3", features = ["sahpool"] }
```

The following vfs have been implemented:

* [`memory`](./crates/rsqlite-vfs/src/memvfs.rs): as the default vfs, no additional conditions are required, store the database in memory.
* [`sahpool`](./crates/sqlite-wasm-vfs/src/sahpool.rs): ported from sqlite-wasm, store the database in opfs.

### How to implement a VFS

Here is an example showing how to implement a simple in-memory VFS, see [`implement-a-vfs`](./crates/rsqlite-vfs/examples/implement-a-vfs.rs) example.

```sh
cargo run -p rsqlite-vfs --example implement-a-vfs
```

## About multithreading

By default every SQLite call must stay on one thread.

For shared-memory builds, set `CFLAGS_wasm32_unknown_unknown="-matomics -mbulk-memory"`.

The `threadsafe` feature, which enables `wasm-bindgen`, lets workers that share one module and its memory use SQLite and the memory VFS concurrently. It needs a nightly shared-memory build:

```sh
CFLAGS_wasm32_unknown_unknown="-matomics -mbulk-memory" \
RUSTFLAGS="-Ctarget-feature=+atomics -Clink-args=--shared-memory -Clink-args=--import-memory \
  -Clink-args=--max-memory=1073741824 -Clink-args=--export=__wasm_init_tls -Clink-args=--export=__tls_size \
  -Clink-args=--export=__tls_align -Clink-args=--export=__tls_base -Clink-args=--export=__heap_base" \
cargo +nightly build --target wasm32-unknown-unknown -Z build-std=panic_abort,std --features threadsafe
```

* Browsers need `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp` on the page to share memory with workers.
* Make the first SQLite call on one thread before other workers use SQLite.
* The browser main thread never waits, so mutexes spin there and `sqlite3_sleep` returns at once.
* `memvfs_util` serves every worker while SQLite uses these mutexes, and refuses after `SQLITE_CONFIG_SINGLETHREAD`.
* An OPFS `sahpool` works only from the worker that installed it.
* A worker terminated inside a SQLite call leaves its mutexes locked.

## Use without wasm-bindgen

Without the `wasm-bindgen` feature, supply these four C ABI hooks at link time (or as Wasm imports from module `"env"`; fallible hooks return `0` on success and non-zero on failure):

- `void sqlite_wasm_sleep(uint32_t us)` — sleep for up to `us` microseconds.
- `int32_t sqlite_wasm_now_ms(int64_t *out)` — write UTC Unix milliseconds to `*out`.
- `int32_t sqlite_wasm_random(uint8_t *buf, size_t len)` — fill `buf[..len]` with cryptographically secure random bytes.
- `int32_t sqlite_wasm_tz_offset(int64_t unix_s, int32_t *out_s)` — write the local UTC offset in seconds at `unix_s` to `*out_s`.

See [JS Host](./examples/host-js) or [C Host](./examples/host-c) example.

## Use custom SQLite sources and flags

The encryption backends use sources from [`sqlite3mc-src`](https://crates.io/crates/sqlite3mc-src) or [`sqlcipher-src`](https://crates.io/crates/sqlcipher-src).

Set `SQLITE_WASM_RS_SOURCE_DIR` to use custom sources:

- SQLite: a directory containing `sqlite3.c` and `sqlite3.h`.
- `sqlite3mc`: a directory containing `sqlite3mc_amalgamation.c` and `sqlite3mc_amalgamation.h`.
- `sqlcipher`: a source tree matching the `sqlcipher-src` crate's `sqlcipher` directory, including LibTomCrypt.

```sh
SQLITE_WASM_RS_SOURCE_DIR=/path/to/sqlite cargo build --target wasm32-unknown-unknown --features bindgen
```

Set `SQLITE_WASM_RS_FLAGS` to add SQLite compile flags, with the grammar of `LIBSQLITE3_FLAGS` in `libsqlite3-sys`. Entries are separated by whitespace and are either `-D`/`-U` flags or bare `SQLITE_` names, which get `-D`. They follow the built-in flags, so `-U` removes a built-in option. Enable `bindgen` when a flag changes the C API.

```sh
SQLITE_WASM_RS_FLAGS="SQLITE_SOUNDEX -DSQLITE_ENABLE_FTS3" cargo build --target wasm32-unknown-unknown
```

## Minimum supported Rust version (MSRV)

The minimal officially supported rustc version is 1.81.0.

## Extensions

|Extension|About|
|-|-|
|[sqlite-vec](./extensions/sqlite-vec)|A vector search SQLite extension that runs anywhere!|

Contributions are welcome!

## Related Project

* [`diesel`](https://github.com/diesel-rs/diesel): A safe, extensible ORM and Query Builder for Rust.
* [`rusqlite`](https://github.com/rusqlite/rusqlite): Ergonomic bindings to SQLite for Rust.
* [`sqlite-wasm`](https://github.com/sqlite/sqlite-wasm): SQLite Wasm conveniently wrapped as an ES Module.
* [`sqlite-web-rs`](https://github.com/xmtp/sqlite-web-rs): A SQLite WebAssembly backend for Diesel.
* [`wa-sqlite`](https://github.com/rhashimoto/wa-sqlite): WebAssembly SQLite with support for browser storage extensions.
* [`SQLite3MultipleCiphers`](https://github.com/utelle/SQLite3MultipleCiphers): SQLite3 encryption extension with support for multiple ciphers.

## Friends

- [moli](https://github.com/lexmount/moli) - Best browser for AI Agent, written in pure Rust.
