/** Build the Rust native plugin and stage host-standard platform libraries. */
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';
import { currentPlatform, nativeLibraryName, platforms, verifyNativeLibrary } from './package-common.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const target = platforms.find((target) => target.suffix === (process.argv[2] || currentPlatform().suffix));
if (!target) throw new Error('Unsupported native target');
const triple = process.env.CARGO_TARGET || '';
if (triple && !/^[a-zA-Z0-9_-]+$/.test(triple)) throw new Error('Invalid Rust target');
const manifest = path.join(root, 'native', 'Cargo.toml');
const args = ['build', '--locked', '--release', '--manifest-path', manifest];
if (triple) args.push('--target', triple);
execFileSync('cargo', args, { cwd: root, stdio: 'inherit' });
const metadata = JSON.parse(execFileSync('cargo', ['metadata', '--locked', '--manifest-path', manifest, '--format-version', '1', '--no-deps'], { cwd: root, encoding: 'utf8' }));
const artifact = target.os === 'win32' ? 'otools_appsign_native.dll' : `libotools_appsign_native.${target.os === 'darwin' ? 'dylib' : 'so'}`;
const built = path.join(metadata.target_directory, triple, 'release', artifact);
const bytes = fs.readFileSync(built);
verifyNativeLibrary(bytes, target);
const directory = path.join(root, 'lib', target.suffix);
fs.mkdirSync(directory, { recursive: true });
const name = nativeLibraryName(target);
fs.writeFileSync(path.join(directory, name), bytes);
if (target.suffix === currentPlatform().suffix) fs.writeFileSync(path.join(root, 'lib', name), bytes);
console.log(`lib/${target.suffix}/${name} ${bytes.length} bytes`);
