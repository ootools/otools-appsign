/** Native ABI smoke for HBuilderX discovery and one-click signing. */
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';
import { nativeHarness, removeTemporary } from './native-harness.mjs';
import { readZip } from './verify-plugin.mjs';
import { createFixtureIpa } from './test-fixture.mjs';

const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'appsign-hbx-smoke-'));
const native = nativeHarness(path.join(temp, 'data'), process.argv[2]);
try {
  const a = path.join(temp, 'DemoApp', 'unpackage', 'debug');
  const b = path.join(temp, 'CliApp', 'dist', 'debug');
  fs.mkdirSync(a, { recursive: true }); fs.mkdirSync(b, { recursive: true });
  fs.writeFileSync(path.join(temp, 'DemoApp', 'manifest.json'), JSON.stringify({ appid: '__UNI__DEMO', name: 'DemoApp' }));
  fs.writeFileSync(path.join(temp, 'CliApp', 'manifest.json'), JSON.stringify({ appid: '__UNI__CLI', name: 'CliApp' }));
  const custom = path.join(a, 'iOS_debug.ipa');
  createFixtureIpa(custom); createFixtureIpa(path.join(b, 'iOS_debug_sdk.ipa')); createFixtureIpa(path.join(a, 'iOS_debug_4.71.ipa'));
  const { projects } = await native.call('appsign_hbuilderx_scan', { root: temp });
  assert.equal(projects.length, 3);
  const byKind = Object.fromEntries(projects.map((item) => [item.kind, item]));
  assert.equal(byKind.custom.app_name, 'DemoApp'); assert.equal(byKind.custom.app_id, '__UNI__DEMO');
  assert.equal(byKind.sdk.app_name, 'CliApp');
  const result = await native.call('appsign_hbuilderx_one_click', { ipa_path: custom, identity_mode: 'adhoc', output_mode: 'beside' });
  assert.ok(result.outputPath.endsWith('iOS_debug_signed.ipa'));
  let job;
  for (let attempt = 0; attempt < 120; attempt++) {
    job = await native.call('appsign_job', { id: result.jobId });
    if (job.state !== 'running') break;
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
  assert.equal(job.state, 'done', JSON.stringify(job));
  assert.ok(readZip(fs.readFileSync(result.outputPath)).some((entry) => entry.name.endsWith('Info.plist')));
  console.log(`native HBuilderX smoke ok: ${projects.length} bases, app=${byKind.custom.app_name}, signed=${job.state}`);
} finally {
  await native.close(); removeTemporary(temp, 'appsign-hbx-smoke-');
}
