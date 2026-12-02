/** Test-only native loader: no ports, HTTP or runtime sidecars. */
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import { fileURLToPath } from 'node:url';
import { currentPlatform, nativeLibraryName, platforms } from './package-common.mjs';

export const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export function nativeHarness(data, suffix = currentPlatform().suffix, packageRoot = root) {
  const target = platforms.find((target) => target.suffix === suffix);
  if (!target) throw new Error('Unsupported native target');
  const staged = path.join(packageRoot, 'lib', suffix, nativeLibraryName(target));
  const library = fs.existsSync(staged) ? staged : path.join(packageRoot, 'lib', nativeLibraryName(target));
  const child = spawn(process.env.PYTHON || (process.platform === 'win32' ? 'python' : 'python3'), [
    '-X', 'utf8', path.join(root, 'scripts', 'native-bridge.py'),
    '--library', library, '--plugin-dir', packageRoot, '--data-dir', data,
  ], { windowsHide: true, env: { ...process.env, OTOOLS_APPSIGN_DATA: data }, stdio: ['pipe', 'pipe', 'pipe'] });
  const pending = [];
  let failure;
  const exited = new Promise((resolve) => child.once('close', resolve));
  let stderr = '';
  child.stderr.on('data', (data) => { stderr = (stderr + data).slice(-4000); });
  const lines = createInterface({ input: child.stdout });
  lines.on('line', (line) => {
    const current = pending.shift();
    if (!current) return;
    clearTimeout(current.timer);
    try { current.resolve(JSON.parse(line)); } catch { current.reject(new Error('Invalid native ABI response')); }
  });
  const fail = (error) => { failure = error; for (const item of pending.splice(0)) { clearTimeout(item.timer); item.reject(error); } };
  child.on('error', fail);
  child.stdin.on('error', fail);
  child.on('exit', (code) => fail(new Error(`Native ABI harness exited (${code}): ${stderr}`)));
  function invoke(method, payload = {}) {
    if (failure) return Promise.reject(failure);
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => { reject(new Error('Native ABI request timed out')); child.kill(); }, 60_000);
      pending.push({ resolve, reject, timer });
      child.stdin.write(`${JSON.stringify({ method, payload })}\n`);
    });
  }
  async function call(method, payload) {
    const result = await invoke(method, payload);
    if (result.ok !== true) throw new Error(result.error || 'Native command failed');
    return result.data;
  }
  async function close() {
    try { await call('__otools_shutdown__'); } finally {
      const timer = setTimeout(() => child.kill(), 4000);
      child.stdin.end(); await exited; clearTimeout(timer); lines.close();
    }
  }
  return { invoke, call, close, child };
}

export function removeTemporary(directory, prefix) {
  const resolved = path.resolve(directory);
  const parent = path.resolve(os.tmpdir());
  // Require the exact caller-owned basename; never remove a repository or system root.
  if (!path.basename(resolved).startsWith(prefix) || path.dirname(resolved) !== parent) {
    throw new Error('Unsafe smoke fixture cleanup');
  }
  fs.rmSync(resolved, { recursive: true, force: true, maxRetries: 8, retryDelay: 250 });
}
