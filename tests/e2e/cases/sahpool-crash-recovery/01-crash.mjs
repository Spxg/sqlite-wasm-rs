import { spawnWorker } from '../../harness/client.mjs';

const worker = spawnWorker();
await worker.call('sahpool::crash_prepare');
// Hard-kill the worker while an uncommitted transaction and sync access handles are open.
worker.terminate();
