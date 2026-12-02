import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const workflow = fs.readFileSync(new URL('../.github/workflows/release-plugin.yml', import.meta.url), 'utf8').replace(/\r\n/g, '\n');

test('release workflow uses the pnpm lockfile instead of the obsolete npm lockfile', () => {
  assert.match(workflow, /pnpm\/action-setup@v4/);
  assert.match(workflow, /pnpm install --frozen-lockfile/);
  assert.doesNotMatch(workflow, /npm ci|cache: npm/);
});

test('release workflow tests and builds the native Rust plugin', () => {
  assert.match(workflow, /cargo test --locked --manifest-path native\/Cargo\.toml/);
  assert.match(workflow, /scripts\/build-native\.mjs/);
  assert.match(workflow, /scripts\/smoke-native\.mjs/);
  assert.match(workflow, /pnpm run smoke:hbx/);
  assert.doesNotMatch(workflow, /service\/Cargo\.toml|build-service\.mjs|smoke-appsignd\.mjs|sidecar/i);
});

test('all six platform jobs package and verify their native libraries', () => {
  for (const platform of ['windows', 'windows-arm', 'linux', 'linux-arm', 'macos', 'macos-intel']) {
    assert.ok(workflow.includes(platform), `missing release platform ${platform}`);
  }
  assert.match(workflow, /scripts\/pack-plugin\.mjs/);
  assert.match(workflow, /scripts\/verify-plugin\.mjs/);
  assert.match(workflow, /scripts\/smoke-package\.mjs/);
});

test('macOS Intel native ABI smoke runs on an Intel runner, not a cross-architecture host', () => {
  const intelJob = workflow.split('  macos-intel:\n')[1]?.split('  publish:\n')[0];
  assert.ok(intelJob, 'missing macos-intel job');
  assert.match(intelJob, /runs-on: macos-15-intel/);
  assert.match(intelJob, /node scripts\/smoke-native\.mjs macos-intel/);
  assert.doesNotMatch(intelJob, /CARGO_TARGET|x86_64-apple-darwin/);
});
