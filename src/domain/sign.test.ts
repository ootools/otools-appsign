import test from 'node:test';
import assert from 'node:assert/strict';
import { phasePercent, validateSignConfig } from './sign.ts';

const base = {
  ipaPath: '/tmp/app.ipa',
  outputPath: '/tmp/out.ipa',
  identityMode: 'adhoc' as const,
  certId: '',
  bundleId: '',
  bundleName: '',
  bundleVersion: '',
  minVersion: '',
  removeExtensions: false,
  removeWatch: false,
  enableDocs: false,
  force: false,
};

test('requires paths and a certificate in certificate mode', () => {
  assert.equal(validateSignConfig(base), null);
  assert.equal(validateSignConfig({ ...base, ipaPath: '' }), 'sign.needIpa');
  assert.equal(validateSignConfig({ ...base, identityMode: 'certificate' }), 'sign.noCert');
});

test('rejects malformed versions', () => {
  assert.equal(validateSignConfig({ ...base, minVersion: 'abc' }), 'common.error');
  assert.equal(validateSignConfig({ ...base, minVersion: '14.0' }), null);
});

test('maps progress phases to percentages', () => {
  assert.equal(phasePercent('sign'), 55);
  assert.equal(phasePercent('unknown'), 0);
});
