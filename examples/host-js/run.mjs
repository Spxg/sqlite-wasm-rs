import { readFile } from 'node:fs/promises';
import { randomFillSync } from 'node:crypto';

const path = process.argv[2] ?? 'target/wasm32-unknown-unknown/debug/host_js.wasm';
const module = await WebAssembly.compile(await readFile(path));
// The C ABI hooks are supplied directly by the Wasm runtime.
for (const entry of WebAssembly.Module.imports(module)) {
    if (entry.module !== 'env') throw new Error(`Unexpected import: ${entry.module}.${entry.name}`);
}
let memory;
const { exports } = await WebAssembly.instantiate(module, {
    env: {
        sqlite_wasm_sleep: us => {
            Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, (us >>> 0) / 1000);
        },
        sqlite_wasm_now_ms: ptr => {
            new DataView(memory.buffer).setBigInt64(ptr >>> 0, BigInt(Date.now()), true);
            return 0;
        },
        sqlite_wasm_random: (ptr, len) => {
            try {
                randomFillSync(new Uint8Array(memory.buffer, ptr >>> 0, len >>> 0));
                return 0;
            } catch {
                return 1;
            }
        },
        sqlite_wasm_tz_offset: (unix_s, ptr) => {
            const date = new Date(Number(unix_s) * 1000);
            if (!Number.isFinite(date.getTime())) return 1;
            new DataView(memory.buffer).setInt32(ptr >>> 0, -date.getTimezoneOffset() * 60, true);
            return 0;
        },
    },
});
memory = exports.memory;
const value = exports.run();
if (value !== 42) throw new Error(`Unexpected query result: ${value}`);
console.log(value);
