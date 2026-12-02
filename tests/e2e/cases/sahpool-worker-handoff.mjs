import { spawnWorker } from '../harness/client.mjs';

const workerA = spawnWorker();
const workerB = spawnWorker();

try {
    await workerA.call('sahpool::handoff_open_and_write');
    // OPFS SyncAccessHandle locks are exclusive: Worker B must fail while Worker A is active.
    await workerB.call('sahpool::handoff_expect_locked');
    await workerA.call('sahpool::handoff_pause');
    // Once Worker A pauses, Worker B can take over, append, and uninstall.
    await workerB.call('sahpool::handoff_takeover');
    // After Worker B uninstalls, Worker A can resume and read Worker B's committed write.
    await workerA.call('sahpool::handoff_resume_and_verify');
} finally {
    await workerA.close();
    await workerB.close();
}
