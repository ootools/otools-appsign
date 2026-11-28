/** Build the Rust sidecar and stage it into bin/appsignd-<suffix>[.exe]. */
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const hostSuffix = () => {
  if (process.platform === 'win32') return process.arch === 'arm64' ? 'windows-arm' : 'windows';
  if (process.platform === 'darwin') return process.arch === 'arm64' ? 'macos' : 'macos-intel';
  return process.arch === 'arm64' ? 'linux-arm' : 'linux';
};
const suffix = process.argv[2] || hostSuffix();
if (!/^[a-z][a-z0-9-]*$/.test(suffix)) throw new Error('invalid platform suffix');

const triple = process.env.CARGO_TARGET || '';
const args = ['build', '--release', '--manifest-path', path.join(root, 'service', 'Cargo.toml')];
if (triple) args.push('--target', triple);
execFileSync('cargo', args, { cwd: root, stdio: 'inherit' });

const isWindows = triple ? triple.includes('windows') : process.platform === 'win32';
const exe = isWindows ? 'appsignd.exe' : 'appsignd';
const metadata = JSON.parse(execFileSync('cargo', ['metadata', '--manifest-path', path.join(root, 'service', 'Cargo.toml'), '--format-version', '1', '--no-deps'], { cwd: root, encoding: 'utf8' }));
const built = path.join(metadata.target_directory, triple, 'release', exe);
if (!fs.existsSync(built)) throw new Error(`cargo output not found: ${built}`);
const bytes = fs.readFileSync(built);
if (bytes.length < 64 * 1024) throw new Error('suspiciously small sidecar binary');
const output = path.join(root, 'bin', `appsignd-${suffix}${isWindows ? '.exe' : ''}`);
fs.mkdirSync(path.dirname(output), { recursive: true });
fs.copyFileSync(built, output);
if (!isWindows) fs.chmodSync(output, 0o755);
process.stdout.write(`${path.relative(root, output)} ${bytes.length} bytes\n`);

