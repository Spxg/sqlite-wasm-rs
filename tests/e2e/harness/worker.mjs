import init, { run_worker_case } from '../pkg/sqlite_wasm_e2e.js';

const ready = init();

self.onmessage = async ({ data }) => {
    if (data?.close) {
        self.postMessage({ closed: true });
        self.close();
        return;
    }
    try {
        await ready;
        const output = await run_worker_case(data.name, data.input);
        if (output instanceof Uint8Array) {
            self.postMessage({ ok: true, output }, [output.buffer]);
        } else {
            self.postMessage({ ok: true, output });
        }
    } catch (error) {
        self.postMessage({ ok: false, error: String(error?.stack ?? error) });
    }
};

self.postMessage({ ready: true });
