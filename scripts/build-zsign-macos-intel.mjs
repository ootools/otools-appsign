/** Build an x86_64 macOS zsign on a Rosetta-capable macOS runner. */
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { verifyZsignBinary } from './verify-zsign.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const lock = JSON.parse(fs.readFileSync(path.join(root, 'runtime-source-lock.json'), 'utf8'));
const version = lock.components.zsign.version;
const source = path.join(root, 'upstream', 'zsign');
const build = path.join(source, 'build', 'macos');

if (process.platform !== 'darwin') throw new Error('macos-intel zsign must be built on a macOS runner');
if (!fs.existsSync(source)) {
  execFileSync('git', ['clone', '--depth', '1', '--branch', `v${version}`, 'https://github.com/zhlynn/zsign.git', source], { stdio: 'inherit' });
}
const environment = {
  ...process.env,
  PKG_CONFIG_PATH: '/usr/local/opt/openssl@3/lib/pkgconfig:/usr/local/lib/pkgconfig',
};
execFileSync('make', ['clean'], { cwd: build, env: environment, stdio: 'inherit' });
execFileSync('arch', ['-x86_64', 'make'], { cwd: build, env: environment, stdio: 'inherit' });
const binary = [path.join(build, 'zsign'), path.join(source, 'bin', 'zsign')].find((candidate) => fs.existsSync(candidate));
if (!fs.existsSync(binary)) throw new Error('x86_64 zsign build produced no binary');
const bytes = fs.readFileSync(binary);
verifyZsignBinary(bytes, { os: 'darwin' });
const dir = path.join(root, 'resources', 'zsign', 'macos-intel');
fs.mkdirSync(dir, { recursive: true });
fs.copyFileSync(binary, path.join(dir, 'zsign'));
const { createHash } = await import('node:crypto');
const digest = createHash('sha256').update(bytes).digest('hex');
fs.writeFileSync(path.join(dir, 'runtime.json'), `${JSON.stringify({
  component: 'zsign',
  version,
  license: lock.components.zsign.license,
  sourceUrl: lock.components.zsign.source,
  asset: 'source build (x86_64)',
  sha256: digest,
  files: { zsign: { sha256: digest } },
}, null, 2)}\n`, 'utf8');
process.stdout.write(`macos-intel zsign ${bytes.length} bytes ${digest}\n`);

