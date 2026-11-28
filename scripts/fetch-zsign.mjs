/** Download and verify pinned zsign prebuilt binaries for 4 official platforms. */
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { readZip } from './verify-plugin.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const lockPath = path.join(root, 'runtime-source-lock.json');
const lock = JSON.parse(fs.readFileSync(lockPath, 'utf8'));
const component = lock.components.zsign;
const cache = path.join(root, '.cache', 'zsign');
fs.mkdirSync(cache, { recursive: true });

async function download(url, attempts = 3) {
  let lastError;
  for (let attempt = 0; attempt < attempts; attempt += 1) {
    try {
      const response = await fetch(url, { redirect: 'follow', signal: AbortSignal.timeout(30_000) });
      if (!response.ok) throw new Error('download failed ' + response.status + ': ' + url);
      return Buffer.from(await response.arrayBuffer());
    } catch (error) {
      lastError = error;
    }
  }
  throw lastError;
}
function sha256(bytes) {
  return createHash('sha256').update(bytes).digest('hex');
}

async function releaseSums() {
  const text = (await download(`${component.release}SHA256SUMS.txt`)).toString('utf8');
  const sums = new Map();
  for (const line of text.split(/\r?\n/)) {
    const match = line.match(/^([0-9a-fA-F]{64})\s+\*?(.+)$/);
    if (match) sums.set(path.basename(match[2].trim()), match[1].toLowerCase());
  }
  return sums;
}

function writeRuntime(suffix, asset, digest, files) {
  const dir = path.join(root, 'resources', 'zsign', suffix);
  fs.mkdirSync(dir, { recursive: true });
  const runtime = {
    component: 'zsign',
    version: component.version,
    license: component.license,
    sourceUrl: component.source,
    asset,
    sha256: digest,
    files,
  };
  fs.writeFileSync(path.join(dir, 'runtime.json'), `${JSON.stringify(runtime, null, 2)}\n`, 'utf8');
  return dir;
}

async function main() {
  const only = process.argv[2];
  const keys = only ? [only] : ['macos', 'windows', 'windows-arm', 'linux', 'linux-arm'];
  const sums = await releaseSums();
  if (!sums.size) throw new Error('SHA256SUMS from upstream could not be parsed');

  for (const key of keys) {
    const asset = component.assets[key];
    if (!asset) {
      if (key === 'macos-intel') {
        throw new Error('macOS x86_64 zsign must be built in CI (scripts/build-zsign-macos-intel.mjs)');
      }
      if (key === 'windows-arm') {
        const source = path.join(root, 'resources', 'zsign', 'windows');
        const binary = path.join(source, 'zsign.exe');
        if (!fs.existsSync(binary)) throw new Error('fetch windows first: node scripts/fetch-zsign.mjs windows');
        const target = path.join(root, 'resources', 'zsign', 'windows-arm');
        fs.mkdirSync(target, { recursive: true });
        fs.copyFileSync(binary, path.join(target, 'zsign.exe'));
        const digest = sha256(fs.readFileSync(path.join(target, 'zsign.exe')));
        writeRuntime('windows-arm', `${asset || 'windows'} (x64 emulation)`, digest, { 'zsign.exe': { sha256: digest } });
        process.stdout.write(`windows-arm <- windows x64 (emulation) ${digest}\n`);
        continue;
      }
      throw new Error(`no prebuilt asset mapped for ${key}`);
    }

    const expected = sums.get(asset);
    if (!expected) throw new Error(`upstream SHA256SUMS has no entry for ${asset}`);
    const cached = path.join(cache, asset);
    let bytes;
    if (fs.existsSync(cached)) {
      bytes = fs.readFileSync(cached);
      if (sha256(bytes) !== expected) bytes = undefined;
    }
    if (!bytes) {
      bytes = await download(`${component.release}${asset}`);
      fs.writeFileSync(cached, bytes);
    }
    const digest = sha256(bytes);
    if (digest !== expected) throw new Error(`checksum mismatch for ${asset}: ${digest} != ${expected}`);
    if (!lock.sha256) lock.sha256 = {};
    lock.sha256[asset] = digest;

    const name = asset.endsWith('.zip') ? 'zsign.exe' : 'zsign';
    let binary;
    if (asset.endsWith('.zip')) {
      binary = readZip(bytes).find((entry) => entry.name.toLowerCase().endsWith('zsign.exe'))?.data;
    } else {
      const unpack = path.join(cache, key);
      fs.mkdirSync(unpack, { recursive: true });
      fs.writeFileSync(path.join(cache, asset), bytes);
      execFileSync('tar', ['-xzf', path.join(cache, asset), '-C', unpack], { stdio: 'ignore' });
      const walk = (dir) => fs.readdirSync(dir, { withFileTypes: true }).flatMap((item) => {
        const full = path.join(dir, item.name);
        return item.isDirectory() ? walk(full) : [full];
      });
      const found = walk(unpack).find((file) => path.basename(file) === 'zsign');
      if (!found) throw new Error(`no zsign binary in ${asset}`);
      binary = fs.readFileSync(found);
    }
    if (!binary) throw new Error(`no zsign binary in ${asset}`);
    const dir = writeRuntime(key, asset, digest, { [name]: { sha256: sha256(binary) } });
    fs.writeFileSync(path.join(dir, name), binary);
    if (name !== 'zsign.exe') fs.chmodSync(path.join(dir, name), 0o755);
    process.stdout.write(`${key} ${asset} ${digest}\n`);
  }
  fs.writeFileSync(lockPath, `${JSON.stringify(lock, null, 2)}\n`, 'utf8');
}

await main();



