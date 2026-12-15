# sqlite-wasm-mutex

[![Crates.io](https://img.shields.io/crates/v/sqlite-wasm-mutex.svg)](https://crates.io/crates/sqlite-wasm-mutex)

A recursive SQLite mutex on Wasm atomics, for workers that share one [`sqlite-wasm-rs`](https://crates.io/crates/sqlite-wasm-rs) module and its memory. Contended mutexes spin, then sleep on threads that may block.

```toml
[dependencies]
sqlite-wasm-mutex = "0.1"
```

Install it on one thread before other workers use SQLite. It registers the mutex with `SQLITE_CONFIG_MUTEX` and initializes SQLite.

```rust
// SAFETY: no other worker uses SQLite yet.
unsafe { sqlite_wasm_mutex::install() }.unwrap();
```

Workers need a nightly shared-memory build:

```sh
CFLAGS_wasm32_unknown_unknown="-matomics -mbulk-memory" \
RUSTFLAGS="-Ctarget-feature=+atomics -Clink-args=--shared-memory -Clink-args=--import-memory \
  -Clink-args=--max-memory=1073741824 -Clink-args=--export=__wasm_init_tls -Clink-args=--export=__tls_size \
  -Clink-args=--export=__tls_align -Clink-args=--export=__tls_base -Clink-args=--export=__heap_base" \
cargo +nightly build --target wasm32-unknown-unknown -Z build-std=panic_abort,std
```

* The browser main thread never waits, so mutexes spin there.
* A worker terminated inside a SQLite call leaves its mutexes locked.
