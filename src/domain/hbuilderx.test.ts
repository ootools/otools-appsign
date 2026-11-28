import test from 'node:test';
import assert from 'node:assert/strict';
import { displayName, formatSize, isCustomBase, kindLabelKey } from './hbuilderx.ts';

const project = {
  project_path: 'D:/work/demo',
  app_id: '__UNI__DEMO',
  app_name: 'Demo',
  ipa_path: 'D:/work/demo/unpackage/debug/iOS_debug.ipa',
  ipa_name: 'iOS_debug.ipa',
  kind: 'custom' as const,
  modified: '1700000000',
  size: 2 * 1024 * 1024,
};

test('custom base is signable, standard copy is not', () => {
  assert.equal(isCustomBase(project), true);
  assert.equal(isCustomBase({ ...project, kind: 'standard_copy' }), false);
});

test('kind maps to i18n keys', () => {
  assert.equal(kindLabelKey('custom'), 'hbx.kind.custom');
  assert.equal(kindLabelKey('standard_copy'), 'hbx.kind.standard');
});

test('display falls back through name, appid and folder', () => {
  assert.equal(displayName(project), 'Demo');
  assert.equal(displayName({ ...project, app_name: '', app_id: '' }), 'demo');
  assert.equal(formatSize(project.size), '2.0 MB');
});
