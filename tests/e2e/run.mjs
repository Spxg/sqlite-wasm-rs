import { spawn } from 'node:child_process';
import { access, mkdtemp, readdir, rm } from 'node:fs/promises';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const rootDir = path.dirname(fileURLToPath(import.meta.url));
const casesDir = path.join(rootDir, 'cases');
const timeoutMs = Number(process.env.E2E_TIMEOUT_MS ?? 30_000);

async function ensureBuilt() {
    const pkgEntry = path.join(rootDir, 'pkg', 'sqlite_wasm_e2e.js');
    try {
        await access(pkgEntry);
    } catch {
        console.error('Missing pkg/sqlite_wasm_e2e.js. Run `wasm-pack build --target web --dev` first.');
        process.exit(1);
    }
}

async function discoverCases() {
    const entries = (await readdir(casesDir, { withFileTypes: true }))
        .sort((a, b) => a.name.localeCompare(b.name));

    const cases = [];
    for (const entry of entries) {
        if (entry.isFile() && entry.name.endsWith('.mjs')) {
            cases.push({
                name: entry.name.slice(0, -4),
                steps: [`cases/${entry.name}`],
            });
        } else if (entry.isDirectory()) {
            const files = (await readdir(path.join(casesDir, entry.name)))
                .filter(name => name.endsWith('.mjs'))
                .sort((a, b) => a.localeCompare(b));
            if (files.length === 0) {
                throw new Error(`Case directory cases/${entry.name} contains no .mjs files`);
            }
            cases.push({
                name: entry.name,
                steps: files.map(file => `cases/${entry.name}/${file}`),
            });
        }
    }
    return cases;
}

function getFreePort() {
    return new Promise((resolve, reject) => {
        const server = net.createServer();
        server.unref();
        server.on('error', reject);
        server.listen(0, '127.0.0.1', () => {
            const { port } = server.address();
            server.close(err => (err ? reject(err) : resolve(port)));
        });
    });
}

function runLimo(args) {
    return new Promise((resolve, reject) => {
        const child = spawn('limo', ['--timeout-ms', String(timeoutMs), ...args], {
            cwd: rootDir,
            stdio: ['ignore', 'pipe', 'pipe'],
        });
        let output = '';
        let timedOut = false;
        const timer = setTimeout(() => {
            timedOut = true;
            child.kill('SIGKILL');
        }, timeoutMs + 5_000);
        child.stdout.on('data', chunk => { output += chunk; });
        child.stderr.on('data', chunk => { output += chunk; });
        child.on('error', err => {
            clearTimeout(timer);
            reject(err);
        });
        child.on('close', code => {
            clearTimeout(timer);
            if (timedOut) {
                resolve({ code: 124, output: `${output}\nlimo process timed out after ${timeoutMs + 5_000}ms` });
            } else {
                resolve({ code, output });
            }
        });
    });
}

async function detectBackend() {
    const { code, output } = await runLimo([
        '--input-type', 'module',
        '-e', "import init, { backend } from './pkg/sqlite_wasm_e2e.js'; await init(); console.log(backend());",
    ]);
    if (code !== 0) {
        throw new Error(`Failed to detect E2E backend:\n${output}`);
    }
    return output.trim().split('\n').at(-1);
}

async function runCase(testCase) {
    const profileDir = await mkdtemp(path.join(os.tmpdir(), 'sqlite-wasm-e2e-'));
    const port = await getFreePort();
    const startedAt = Date.now();
    try {
        for (const step of testCase.steps) {
            const { code, output } = await runLimo([
                '--port', String(port),
                '--profile-dir', profileDir,
                '--input-type', 'module',
                '-e', `await import('./${step}')`,
            ]);
            if (code !== 0) {
                return { ok: false, elapsedMs: Date.now() - startedAt, failedStep: step, output };
            }
        }
        return { ok: true, elapsedMs: Date.now() - startedAt };
    } finally {
        await rm(profileDir, { recursive: true, force: true });
    }
}

await ensureBuilt();
const backend = await detectBackend();
const hasCipher = backend === 'sqlite3mc' || backend === 'sqlcipher';
console.log(`Running E2E tests (backend: ${backend})\n`);

const filters = process.argv.slice(2);
const allCases = await discoverCases();
const selected = filters.length === 0
    ? allCases
    : allCases.filter(c => filters.some(f => c.name.includes(f)));

if (selected.length === 0) {
    console.error(`No E2E cases matched filter(s): ${filters.join(', ')}`);
    process.exit(1);
}

let passed = 0;
let skipped = 0;
let failed = 0;

for (const testCase of selected) {
    const requiresCipher = testCase.name.startsWith('cipher-');
    if (requiresCipher && !hasCipher) {
        if (filters.length > 0) {
            failed += 1;
            console.error(`FAIL ${testCase.name}: requires --features sqlite3mc or --features sqlcipher (built with ${backend})`);
        } else {
            skipped += 1;
            console.log(`SKIP ${testCase.name} (requires sqlite3mc or sqlcipher)`);
        }
        continue;
    }

    const result = await runCase(testCase);
    const sessions = testCase.steps.length === 1 ? '1 session' : `${testCase.steps.length} sessions`;
    if (result.ok) {
        passed += 1;
        console.log(`PASS ${testCase.name} (${sessions}, ${result.elapsedMs}ms)`);
    } else {
        failed += 1;
        console.error(`FAIL ${testCase.name} at ${result.failedStep} (${result.elapsedMs}ms)`);
        if (result.output.trim()) {
            console.error(result.output.trimEnd());
        }
    }
}

console.log(`\n${passed} passed, ${skipped} skipped, ${failed} failed.`);
if (failed > 0) {
    process.exit(1);
}
