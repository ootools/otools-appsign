/** End-to-end signing through the actual native invoke/free ABI. */
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';
import { nativeHarness, removeTemporary } from './native-harness.mjs';
import { createFixtureIpa } from './test-fixture.mjs';
import { readZip } from './verify-plugin.mjs';

const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'appsign-native-smoke-'));
const native = nativeHarness(path.join(temp, 'data'), process.argv[2]);
try {
  const status = await native.call('appsign_status');
  assert.equal(status.zsignAvailable, true);
  await native.call('appsign_settings');
  assert.deepEqual((await native.call('appsign_certs')).certs, []);
  assert.deepEqual((await native.call('appsign_accounts')).accounts, []);
  const ipa = path.join(temp, 'Fixture.ipa');
  createFixtureIpa(ipa);
  const original = fs.readFileSync(ipa);
  const inspected = await native.call('appsign_inspect', { ipa_path: ipa });
  assert.equal(inspected.bundleId, 'com.example.fixture');
  const output = path.join(temp, 'signed.ipa');
  const { jobId } = await native.call('appsign_sign', { ipa_path: ipa, output_path: output, identity_mode: 'adhoc', force: true });
  let job;
  for (let attempt = 0; attempt < 120; attempt++) {
    job = await native.call('appsign_job', { id: jobId });
    if (job.state !== 'running') break;
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
  assert.equal(job.state, 'done', JSON.stringify(job));
  assert.ok(Array.isArray(job.lines));
  const entries = readZip(fs.readFileSync(output));
  assert.ok(entries.some((entry) => entry.name.endsWith('Info.plist')));
  assert.deepEqual(fs.readFileSync(ipa), original);
  await native.call('appsign_close');
  assert.equal((await native.call('appsign_status')).jobsActive, 0);
  console.log(`native smoke ok: inspect=${inspected.bundleId}, signed=${entries.length} entries, job=${job.state}`);
} finally {
  await native.close();
  removeTemporary(temp, 'appsign-native-smoke-');
}
