/** End-to-end smoke for HBuilderX base discovery and one-click signing. */
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';
import { readZip } from './verify-plugin.mjs';
import { createFixtureIpa } from './test-fixture.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const suffix = process.argv[2] || 'windows';
const binary = path.join(root, 'bin', `appsignd-${suffix}${suffix.startsWith('windows') ? '.exe' : ''}`);
if (!fs.existsSync(binary)) throw new Error(`missing bin/appsignd-${suffix}`);

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function main() {
  const token = 'b'.repeat(64);
  const initOrigin = 'http://127.0.0.1:9';
  const child = spawn(binary, ['--stdio'], { stdio: ['pipe', 'pipe', 'pipe'] });
  let buffer = '';
  const readyPromise = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('handshake timed out')), 10_000);
    child.stdout.on('data', (chunk) => {
      buffer += chunk.toString();
      const lines = buffer.split('\n');
      buffer = lines.pop() ?? '';
      for (const line of lines) {
        try {
          const parsed = JSON.parse(line);
          if (parsed.event === 'ready') { clearTimeout(timer); resolve(parsed); }
        } catch { /* ignore */ }
      }
    });
  });
  child.stdin.write(`${JSON.stringify({ type: 'init', token, origin: initOrigin })}\n`);
  const ready = await readyPromise;
  const origin = `http://127.0.0.1:${ready.port}`;
  const headers = { Authorization: `Bearer ${token}`, Origin: initOrigin };
  async function request(route, body) {
    const response = await fetch(`${origin}${route}`, {
      method: body === undefined ? 'GET' : 'POST',
      headers: body === undefined ? headers : { ...headers, 'Content-Type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const payload = await response.json();
    if (!response.ok) throw new Error(`${route}: ${JSON.stringify(payload)}`);
    return payload;
  }

  const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'hbx-smoke-'));
  try {
    const a = path.join(temp, 'DemoApp', 'unpackage', 'debug');
    const b = path.join(temp, 'CliApp', 'dist', 'debug');
    fs.mkdirSync(a, { recursive: true });
    fs.mkdirSync(b, { recursive: true });
    fs.writeFileSync(path.join(temp, 'DemoApp', 'manifest.json'), JSON.stringify({ appid: '__UNI__DEMO', name: 'DemoApp' }));
    fs.writeFileSync(path.join(temp, 'CliApp', 'manifest.json'), JSON.stringify({ appid: '__UNI__CLI', name: 'CliApp' }));
    const custom = path.join(a, 'iOS_debug.ipa');
    createFixtureIpa(custom);
    createFixtureIpa(path.join(b, 'iOS_debug_sdk.ipa'));
    createFixtureIpa(path.join(a, 'iOS_debug_4.71.ipa'));

    const { projects } = await request('/api/hbuilderx/scan', { root: temp });
    if (projects.length !== 3) throw new Error(`expected 3 bases, got ${projects.length}`);
    const byKind = Object.fromEntries(projects.map((item) => [item.kind, item]));
    if (byKind.custom.app_name !== 'DemoApp' || byKind.custom.app_id !== '__UNI__DEMO') {
      throw new Error(`manifest not read: ${JSON.stringify(byKind.custom)}`);
    }
    if (byKind.sdk.app_name !== 'CliApp') throw new Error('SDK base project mismatch');

    const result = await request('/api/hbuilderx/one-click', {
      ipa_path: custom,
      identity_mode: 'adhoc',
      output_mode: 'beside',
    });
    if (!result.outputPath.endsWith('iOS_debug_signed.ipa')) throw new Error(`bad output: ${result.outputPath}`);
    let job;
    for (let attempt = 0; attempt < 120; attempt += 1) {
      job = await request(`/api/sign/${result.jobId}`);
      if (job.state !== 'running') break;
      await sleep(250);
    }
    if (!job || job.state !== 'done') throw new Error(`one-click failed: ${JSON.stringify(job)}`);
    const entries = readZip(fs.readFileSync(result.outputPath));
    if (!entries.some((entry) => entry.name.includes('Info.plist'))) throw new Error('signed base is invalid');
    process.stdout.write(`hbuilderx smoke ok: ${projects.length} bases, app=${byKind.custom.app_name}, signed=${entries.length} entries\n`);
  } finally {
    fs.rmSync(temp, { recursive: true, force: true });
    try { await request('/api/close', {}); } catch { /* already gone */ }
    child.stdin.end();
    await Promise.race([
      new Promise((resolve) => child.on('exit', resolve)),
      sleep(3000).then(() => child.kill()),
    ]);
  }
}

await main();
