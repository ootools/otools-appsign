import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { productionManifest } from './pack-plugin.mjs';
import * as common from './package-common.mjs';

const source = JSON.parse(fs.readFileSync(new URL('../plugin.json', import.meta.url), 'utf8'));
const { sidecars, ...base } = source;
const manifest = { ...base, native: { enabled: true, autoReload: true } };

test('production native manifest does not need or retain a sidecar declaration', () => {
  const result = productionManifest(manifest);
  assert.deepEqual(result.native, { enabled: true, autoReload: false });
  assert.equal('sidecars' in result, false);
  assert.equal('devUrl' in result, false);
  assert.equal('quickDev' in result, false);
});

test('native packaging rejects disabled libraries and obsolete sidecar manifests', () => {
  assert.throws(() => productionManifest({ ...manifest, native: { enabled: false } }));
  assert.throws(() => productionManifest({ ...manifest, sidecars: [{ id: 'appsignd', bin: 'appsignd' }] }));
});

function library(target) {
  const bytes = Buffer.alloc(256);
  if (target.os === 'win32') {
    bytes.write('MZ'); bytes.writeUInt32LE(64, 60); bytes.write('PE\0\0', 64);
    bytes.writeUInt16LE(target.arch === 'arm64' ? 0xaa64 : 0x8664, 68);
    bytes.writeUInt16LE(0x2002, 86);
  } else if (target.os === 'darwin') {
    bytes.writeUInt32LE(0xfeedfacf, 0);
    bytes.writeUInt32LE(target.arch === 'arm64' ? 0x100000c : 0x1000007, 4);
    bytes.writeUInt32LE(6, 12);
  } else {
    bytes.write('7f454c46', 0, 'hex'); bytes[4] = 2; bytes[5] = 1;
    bytes.writeUInt16LE(3, 16); bytes.writeUInt16LE(target.arch === 'arm64' ? 183 : 62, 18);
  }
  return bytes;
}

for (const target of common.platforms) {
  test(`native library contract validates ${target.suffix}`, () => {
    const bytes = library(target);
    const expected = target.os === 'win32' ? 'Windows.dll' : target.os === 'darwin' ? 'macOS.dylib' : 'Linux.so';
    assert.equal(common.nativeLibraryName(target), expected);
    assert.doesNotThrow(() => common.verifyNativeLibrary(bytes, target));
    assert.throws(() => common.verifyNativeLibrary(bytes, { ...target, arch: target.arch === 'arm64' ? 'x64' : 'arm64' }));
    assert.throws(() => common.verifyNativeLibrary(Buffer.alloc(256), target));
    if (target.os === 'win32') bytes.writeUInt16LE(2, 86);
    else bytes.writeUInt16LE(2, target.os === 'darwin' ? 12 : 16);
    assert.throws(() => common.verifyNativeLibrary(bytes, target));
  });
}
