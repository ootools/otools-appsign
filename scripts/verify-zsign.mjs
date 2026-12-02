/** Verify bundled zsign runtime binaries (format + pinned SHA256). */
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { verifyExecutable } from './package-common.mjs';

export function verifyZsignBinary(bytes, target) {
  // Upstream supplies x64 zsign for Windows ARM emulation; the native library itself is ARM64.
  verifyExecutable(bytes, target.suffix === 'windows-arm' ? { ...target, arch: 'x64' } : target);
}

export function validateZsignRuntime(root, target, { formal = true } = {}) {
  const dir = path.join(root, 'resources', 'zsign', target.suffix);
  const name = target.os === 'win32' ? 'zsign.exe' : 'zsign';
  const binary = path.join(dir, name);
  if (!fs.existsSync(binary)) throw new Error(`缺少 zsign 运行时：resources/zsign/${target.suffix}/${name}`);
  const bytes = fs.readFileSync(binary);
  if (formal) verifyZsignBinary(bytes, target);
  const runtimePath = path.join(dir, 'runtime.json');
  if (!fs.existsSync(runtimePath)) throw new Error(`缺少 zsign 元数据：${runtimePath}`);
  const runtime = JSON.parse(fs.readFileSync(runtimePath, 'utf8'));
  const expected = runtime.files?.[name]?.sha256;
  if (formal && !/^[a-f0-9]{64}$/i.test(expected || '')) throw new Error('Missing zsign checksum');
  if (formal) {
    const actual = createHash('sha256').update(bytes).digest('hex');
    if (actual !== expected) throw new Error('zsign 校验和不匹配');
  }
  return { name, bytes, runtime };
}

const PLATFORM_TARGETS = {
  macos: { suffix: 'macos', os: 'darwin', arch: 'arm64' },
  'macos-intel': { suffix: 'macos-intel', os: 'darwin', arch: 'x64' },
  windows: { suffix: 'windows', os: 'win32', arch: 'x64' },
  'windows-arm': { suffix: 'windows-arm', os: 'win32', arch: 'arm64' },
  linux: { suffix: 'linux', os: 'linux', arch: 'x64' },
  'linux-arm': { suffix: 'linux-arm', os: 'linux', arch: 'arm64' },
};

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
  const suffixes = process.argv[2] ? [process.argv[2]] : Object.keys(PLATFORM_TARGETS);
  for (const suffix of suffixes) {
    const target = PLATFORM_TARGETS[suffix];
    if (!target) throw new Error(`未知平台：${suffix}`);
    const { name, bytes } = validateZsignRuntime(root, target, { formal: true });
    process.stdout.write(`${suffix} ${name} ${bytes.length} bytes\n`);
  }
}
