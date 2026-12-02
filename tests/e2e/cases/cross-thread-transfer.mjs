import { runMain, runWorker } from '../harness/client.mjs';

const bytes = await runWorker('sahpool::export_for_main');
if (!(bytes instanceof Uint8Array) || bytes.length === 0) {
    throw new Error('expected non-empty Uint8Array from worker export');
}
await runMain('memvfs::import_and_verify', bytes);
