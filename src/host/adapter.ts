/** Host capability adapter: real path dialogs, file associations, sidecar spawn. */
import { open, save } from '@tauri-apps/plugin-dialog';
import { getOtoolsApi } from 'otools-plugin-sdk/runtime';
import { onOtoolsOpenFile } from 'otools-plugin-sdk';
import type { SidecarApi } from 'otools-plugin-sdk';
import { connectAppsignd, type SidecarConnection } from './service.ts';

function sidecar(api: unknown): SidecarApi | undefined {
  return (api as { sidecar?: SidecarApi } | undefined)?.sidecar;
}

export interface HostAdapter {
  kind: 'otools' | 'browser';
  hasSidecar: boolean;
  pickIpa(): Promise<string | null>;
  pickDirectory(): Promise<string | null>;
  pickP12(): Promise<string | null>;
  pickProvision(): Promise<string | null>;
  saveIpa(defaultName: string): Promise<string | null>;
  listenFiles(handler: (paths: string[]) => void): Promise<() => void>;
  connect(): Promise<SidecarConnection>;
}

function pickOne(api: Record<string, unknown> | undefined, options: unknown): Promise<string | null> {
  if (!api) return Promise.resolve(null);
  const pick = api.pickFiles as ((value: unknown) => Promise<string[] | string | null>) | undefined;
  return (typeof pick === 'function' ? pick(options) : open(options as Parameters<typeof open>[0])).then((result) => {
    if (Array.isArray(result)) return result[0] ?? null;
    return typeof result === 'string' ? result : null;
  });
}

export function createHostAdapter(): HostAdapter {
  const api = getOtoolsApi() as Record<string, unknown> | undefined;
  const isOtools = Boolean(
    api && (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__,
  );
  return {
    kind: isOtools ? 'otools' : 'browser',
    hasSidecar: Boolean(isOtools && sidecar(api)?.spawn),
    pickIpa() {
      return pickOne(api, {
        multiple: false,
        directory: false,
        title: 'Select IPA',
        filters: [{ name: 'IPA', extensions: ['ipa'] }],
      });
    },
    pickDirectory() {
      return pickOne(api, {
        multiple: false,
        directory: true,
        title: 'Select project root',
      });
    },
    pickP12() {
      return pickOne(api, {
        multiple: false,
        directory: false,
        title: 'Select P12',
        filters: [{ name: 'PKCS#12', extensions: ['p12', 'pfx'] }],
      });
    },
    pickProvision() {
      return pickOne(api, {
        multiple: false,
        directory: false,
        title: 'Select provisioning profile',
        filters: [{ name: 'Provisioning profile', extensions: ['mobileprovision'] }],
      });
    },
    saveIpa(defaultName: string) {
      if (!api) return Promise.resolve(null);
      return save({
        title: 'Save signed IPA',
        defaultPath: defaultName.endsWith('.ipa') ? defaultName : `${defaultName}.ipa`,
        filters: [{ name: 'IPA', extensions: ['ipa'] }],
      });
    },
    async listenFiles(handler) {
      if (!isOtools) return () => {};
      const stop = await onOtoolsOpenFile((files) => {
        const paths = files
          .map((file) => (file as { path?: string }).path)
          .filter((path): path is string => Boolean(path));
        if (paths.length) handler(paths);
      });
      return () => void stop?.();
    },
    async connect() {
      const apiSidecar = sidecar(api);
      if (!apiSidecar?.spawn) throw new Error('Sidecar capability is unavailable in this host.');
      return await connectAppsignd(apiSidecar);
    },
  };
}
