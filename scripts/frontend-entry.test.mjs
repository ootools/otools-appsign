import test from 'node:test';
import assert from 'node:assert/strict';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { build } from 'vite';

const root = fileURLToPath(new URL('..', import.meta.url));
const result = await build({ root, logLevel: 'silent', build: { write: false } });
const output = (Array.isArray(result) ? result[0] : result).output;
const html = String(output.find((asset) => asset.fileName === 'index.html')?.source ?? '');

async function adapterModule() {
  const result = await build({
    root, logLevel: 'silent',
    build: { write: false, minify: false, rollupOptions: {
      input: path.join(root, 'src/host/adapter.ts'), preserveEntrySignatures: 'strict',
    } },
  });
  const entry = (Array.isArray(result) ? result[0] : result).output.find((item) => item.type === 'chunk' && item.isEntry);
  assert.ok(entry);
  const code = `${entry.code}\n//# sourceURL=appsign-host-adapter.mjs`;
  return import(`data:text/javascript;base64,${Buffer.from(code).toString('base64')}`);
}

function host(context, api) {
  const previousWindow = globalThis.window;
  const previousFetch = globalThis.fetch;
  context.after(() => {
    if (previousWindow === undefined) delete globalThis.window;
    else globalThis.window = previousWindow;
    globalThis.fetch = previousFetch;
  });
  globalThis.window = { otools: api };
  globalThis.fetch = async () => { throw new Error('Native plugins must not use HTTP'); };
}

const serviceStatus = {
  accountCount: 0, anisetteConfigured: true, certCount: 0, jobsActive: 0,
  uptimeSeconds: 0, version: '0.1.0', zsignAvailable: true,
};

test('packaged entry resolves scripts and styles inside its own plugin directory', () => {
  const entry = new URL('http://otools-plugin.localhost/otools-appsign/dist/index.html');
  const assets = [...html.matchAll(/(?:src|href)="([^"]+\.(?:js|css))"/g)];
  assert.ok(assets.length >= 2);
  for (const [, reference] of assets) {
    const url = new URL(reference, entry);
    assert.ok(url.pathname.startsWith('/otools-appsign/dist/'), `asset escapes plugin directory: ${url.pathname}`);
    assert.ok(output.some((asset) => asset.fileName === url.pathname.slice('/otools-appsign/dist/'.length)));
  }
});

test('entry HTML does not display an escaped PowerShell newline', () => {
  assert.doesNotMatch(html, /`n/);
});

test('host adapter saves through the plugin dialog capability', async (context) => {
  let options;
  host(context, { dialog: { async save(value) { options = value; return 'C:\\exports\\signed.ipa'; } } });
  const { createHostAdapter } = await adapterModule();
  assert.equal(await createHostAdapter().saveIpa('signed'), 'C:\\exports\\signed.ipa');
  assert.equal(options.defaultPath, 'signed.ipa');
});

test('native startup needs neither a sidecar nor fetch nor Tauri internals', async (context) => {
  const calls = [];
  host(context, { async invoke(method, payload) {
    calls.push({ method, payload });
    return { ok: true, data: serviceStatus };
  } });
  const { createHostAdapter } = await adapterModule();
  const client = await createHostAdapter().connect();
  assert.deepEqual(await client.status(), serviceStatus);
  assert.ok(calls.length > 0);
  assert.ok(calls.every((call) => call.method === 'appsign_status'));
});

test('native client sends commands and filesystem paths without HTTP encoding', async (context) => {
  const calls = [];
  host(context, { async invoke(method, payload) {
    calls.push({ method, payload });
    return { ok: true, data: method === 'appsign_status' ? serviceStatus : { jobId: 'job-1' } };
  } });
  const { createHostAdapter } = await adapterModule();
  const client = await createHostAdapter().connect();
  const request = { ipa_path: 'C:\\测试\\Demo.ipa', output_path: 'C:\\测试\\Signed.ipa', identity_mode: 'adhoc' };
  assert.deepEqual(await client.sign(request), { jobId: 'job-1' });
  await client.cancel('job-1');
  assert.deepEqual(calls.slice(-2), [
    { method: 'appsign_sign', payload: request },
    { method: 'appsign_cancel', payload: { id: 'job-1' } },
  ]);
});

test('native client supports unwrapped SDK results and normalizes string rejections', async (context) => {
  let fail = false;
  host(context, { async invoke() { if (fail) throw 'signing engine unavailable'; return serviceStatus; } });
  const { createHostAdapter } = await adapterModule();
  const client = await createHostAdapter().connect();
  assert.deepEqual(await client.status(), serviceStatus);
  fail = true;
  await assert.rejects(client.status(), { name: 'AppsignError', message: 'signing engine unavailable' });
});
