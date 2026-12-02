import init, { run_main_case } from '../pkg/sqlite_wasm_e2e.js';

let initialized;

export function initWasm() {
    return (initialized ??= init());
}

export async function runMain(name, input) {
    await initWasm();
    return await run_main_case(name, input);
}

/** Spawns a persistent module worker that can handle sequential RPC calls until closed. */
export function spawnWorker() {
    const worker = new Worker(new URL('./worker.mjs', import.meta.url), { type: 'module' });
    let pending = null;
    let resolveReady;
    let rejectReady;
    const ready = new Promise((resolve, reject) => {
        resolveReady = resolve;
        rejectReady = reject;
    });
    ready.catch(() => {});

    const failPending = error => {
        rejectReady(error);
        if (pending) {
            const { reject } = pending;
            pending = null;
            reject(error);
        }
    };

    worker.onmessage = ({ data }) => {
        if (data?.ready) {
            resolveReady();
            return;
        }
        if (!pending) return;
        const { resolve, reject } = pending;
        pending = null;
        if (data?.closed) {
            resolve();
        } else if (data.ok) {
            resolve(data.output);
        } else {
            reject(new Error(data.error));
        }
    };

    worker.onerror = event => {
        failPending(new Error(event.message || 'worker error'));
    };

    return {
        async call(name, input) {
            await ready;
            if (pending) {
                throw new Error('concurrent worker calls are not supported');
            }
            return await new Promise((resolve, reject) => {
                pending = { resolve, reject };
                if (input instanceof Uint8Array) {
                    worker.postMessage({ name, input }, [input.buffer]);
                } else {
                    worker.postMessage({ name, input });
                }
            });
        },
        async close() {
            try {
                await ready;
                await new Promise((resolve, reject) => {
                    pending = { resolve, reject };
                    worker.postMessage({ close: true });
                });
            } catch {
                worker.terminate();
            }
        },
        terminate() {
            failPending(new Error('worker terminated'));
            worker.terminate();
        },
    };
}

/** Runs a single case in a fresh dedicated worker and closes it cleanly afterward. */
export async function runWorker(name, input) {
    const worker = spawnWorker();
    try {
        return await worker.call(name, input);
    } finally {
        await worker.close();
    }
}
