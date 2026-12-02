# `e2e`

Browser end-to-end tests powered by [`limo`](https://github.com/Spxg/limo).

## Layout

- `run.mjs`: discovers and runs all cases in `cases/` with isolated `--profile-dir`s and dynamic ports.
- `harness/`: shared browser client (`client.mjs`) and module worker (`worker.mjs`).
- `cases/*.mjs`: single-session browser tests.
- `cases/*/*.mjs`: multi-session tests run in sorted order against the same `--profile-dir` and `--port` (same-origin OPFS persistence across browser restarts).
- `cases/cipher-*`: encryption cases automatically run when built with `--features sqlite3mc` or `--features sqlcipher` (skipped on plain `sqlite3`).
- `src/cases/`: Rust test cases dispatched through `run_main_case` / `run_worker_case`.

## Usage

```sh
wasm-pack build --target web --dev
node run.mjs                # run all cases for the built backend
node run.mjs sahpool        # filter by case name

# Encryption backends (OPFS cross-restart persistence)
wasm-pack build --target web --dev --features sqlite3mc
node run.mjs cipher-persist

wasm-pack build --target web --dev --features sqlcipher
node run.mjs cipher-persist
```
