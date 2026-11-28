/** No-host end-to-end smoke test for appsignd. */
import { spawn } from 'node:child_process';
import { crc32, deflateRawSync } from 'node:zlib';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';
import { readZip } from './verify-plugin.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const suffix = process.argv[2] || (process.platform === 'win32' ? 'windows' : 'linux');
const exe = suffix.startsWith('windows') ? '.exe' : '';
const binary = path.join(root, 'bin', 'appsignd-' + suffix + exe);
if (!fs.existsSync(binary)) throw new Error('missing bin/appsignd-' + suffix + '; run node scripts/build-service.mjs ' + suffix + ' first');

function makeZip(entries) {
  const chunks = [];
  const central = [];
  let offset = 0;
  for (const entry of entries) {
    const name = Buffer.from(entry.name, 'utf8');
    const raw = Buffer.from(entry.data, 'utf8');
    const zipped = deflateRawSync(raw, { level: 9 });
    const useDeflate = zipped.length < raw.length;
    const payload = useDeflate ? zipped : raw;
    const method = useDeflate ? 8 : 0;
    const crc = crc32(raw);
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(0x0800, 6);
    local.writeUInt16LE(method, 8);
    local.writeUInt32LE(crc, 14);
    local.writeUInt32LE(payload.length, 18);
    local.writeUInt32LE(raw.length, 22);
    local.writeUInt16LE(name.length, 26);
    chunks.push(local, name, payload);
    const dir = Buffer.alloc(46);
    dir.writeUInt32LE(0x02014b50, 0);
    dir.writeUInt16LE(20, 4);
    dir.writeUInt16LE(20, 6);
    dir.writeUInt16LE(0x0800, 8);
    dir.writeUInt16LE(method, 10);
    dir.writeUInt32LE(crc, 16);
    dir.writeUInt32LE(payload.length, 20);
    dir.writeUInt32LE(raw.length, 24);
    dir.writeUInt16LE(name.length, 28);
    dir.writeUInt32LE(offset, 42);
    central.push(dir, name);
    offset += local.length + name.length + payload.length;
  }
  const middle = Buffer.concat(central);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(middle.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...chunks, middle, end]);
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function main() {
  const token = 'a'.repeat(64);
  const initOrigin = 'http://127.0.0.1:9';
  const child = spawn(binary, ['--stdio'], { stdio: ['pipe', 'pipe', 'pipe'] });
  let stderr = '';
  child.stderr.on('data', (chunk) => { stderr += chunk.toString(); });
  let ready;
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
          if (parsed.event === 'ready' && parsed.protocol === 1) {
            clearTimeout(timer);
            resolve(parsed);
          }
        } catch { /* ignore */ }
      }
    });
  });
  child.stdin.write(`${JSON.stringify({ type: 'init', token, origin: initOrigin })}\n`);
  ready = await readyPromise;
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

  const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'appsign-smoke-'));
  try {
    const status = await request('/api/status');
    if (!status.zsignAvailable) throw new Error('zsign is not available');
    await request('/api/settings');
    const certs = await request('/api/certs');
    const accounts = await request('/api/accounts');
    if (!Array.isArray(certs.certs) || !Array.isArray(accounts.accounts)) throw new Error('bad list responses');

    const ipa = path.join(temp, 'Fixture.ipa');
    const macho = path.join(root, 'resources', 'zsign', 'macos', 'zsign');
    if (!fs.existsSync(macho)) throw new Error('missing macOS zsign fixture; run node scripts/fetch-zsign.mjs macos');
    const plist = '<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>'
      + '<key>CFBundleIdentifier</key><string>com.example.fixture</string>'
      + '<key>CFBundleDisplayName</key><string>Fixture</string>'
      + '<key>CFBundleExecutable</key><string>Fixture</string>'
      + '<key>CFBundleVersion</key><string>1</string>'
      + '<key>CFBundleShortVersionString</key><string>1.0</string>'
      + '<key>MinimumOSVersion</key><string>14.0</string></dict></plist>';
    fs.writeFileSync(ipa, makeZip([
      { name: 'Payload/Fixture.app/Info.plist', data: plist },
      { name: 'Payload/Fixture.app/Fixture', data: fs.readFileSync(macho) },
    ]));
    const inspect = await request('/api/inspect', { ipa_path: ipa });
    if (inspect.bundleId !== 'com.example.fixture') throw new Error(`inspect failed: ${JSON.stringify(inspect)}`);

    const output = path.join(temp, 'signed.ipa');
    const { jobId } = await request('/api/sign', {
      ipa_path: ipa,
      output_path: output,
      identity_mode: 'adhoc',
      force: true,
    });
    let job;
    for (let attempt = 0; attempt < 120; attempt += 1) {
      job = await request(`/api/sign/${jobId}`);
      if (job.state !== 'running') break;
      await sleep(250);
    }
    if (!job || job.state !== 'done') throw new Error(`signing did not finish: ${JSON.stringify(job)} ${stderr}`);
    const entries = readZip(fs.readFileSync(output));
    if (!entries.some((entry) => entry.name.includes('Info.plist'))) throw new Error('signed IPA has no Info.plist');

    process.stdout.write(`smoke ok: inspect=${inspect.bundleId} signed=${entries.length} entries job=${job.state}\n`);
  } finally {
    fs.rmSync(temp, { recursive: true, force: true });
    try {
      await request('/api/close', {});
    } catch { /* service may already be exiting */ }
    child.stdin.end();
    await Promise.race([
      new Promise((resolve) => child.on('exit', resolve)),
      sleep(3000).then(() => child.kill()),
    ]);
  }
}

await main();

