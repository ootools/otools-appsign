/** Verify bundled zsign runtime binaries (format + pinned SHA256). */
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath, pathToFileURL } from 'node:url';

export function verifyZsignBinary(bytes, target) {
  if (bytes.length < 16) throw new Error('zsign binary is too small');
  if (target.os === 'darwin') {
    const magic = bytes.readUInt32BE(0);
    if (![0xcffaedfe, 0xfeedfacf, 0xcafebabe, 0xbebafeca].includes(magic)) {
      throw new Error('zsign is not a Mach-O binary');
    }
  } else if (target.os === 'win32') {
    if (bytes[0] !== 0x4d || bytes[1] !== 0x5a) throw new Error('zsign is not a PE binary');
  } else if (bytes[0] !== 0x7f || bytes[1] !== 0x45 || bytes[2] !== 0x4c || bytes[3] !== 0x46) {
    throw new Error('zsign is not an ELF binary');
  }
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
  if (formal && expected) {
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
