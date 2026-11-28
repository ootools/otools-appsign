/** Verify a freshly packed .oplg contains the sidecar and zsign runtime. */
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';
import { readZip } from './verify-plugin.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const suffix = process.argv[2] || 'windows';
const metaPath = path.join(root, 'dist-pack', suffix, 'meta.json');
if (!fs.existsSync(metaPath)) throw new Error(`missing ${metaPath}`);
const meta = JSON.parse(fs.readFileSync(metaPath, 'utf8'));
const archive = path.isAbsolute(meta.output) ? meta.output : path.join(root, 'dist-pack', suffix, meta.output);
const names = readZip(fs.readFileSync(archive)).map((entry) => entry.name);
for (const required of ['plugin.json', 'logo.svg', 'dist/index.html', `bin/appsignd-${suffix}${suffix.startsWith('windows') ? '.exe' : ''}`, `resources/zsign/${suffix}/zsign${suffix.startsWith('windows') ? '.exe' : ''}`, `resources/zsign/${suffix}/runtime.json`]) {
  if (!names.includes(required)) throw new Error(`package missing ${required}`);
}
process.stdout.write(`package smoke ok: ${meta.output} (${names.length} entries)\n`);

