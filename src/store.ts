import { ref, shallowRef } from 'vue';
import { AppsigndClient } from './host/service.ts';
import type { HostAdapter } from './host/adapter.ts';
import type { AccountSummary, CertSummary, InspectResult, JobStatus, ServiceStatus } from './types.ts';

export const client = shallowRef<AppsigndClient | null>(null);
export const adapter = shallowRef<HostAdapter | null>(null);
export const connectionState = ref<'starting' | 'ready' | 'unavailable'>('starting');
export const errorMessage = ref('');
export const status = ref<ServiceStatus | null>(null);
export const certs = ref<CertSummary[]>([]);
export const accounts = ref<AccountSummary[]>([]);
export const jobs = ref<JobStatus[]>([]);
export const incomingIpa = ref('');
export const inspectResult = ref<InspectResult | null>(null);
export const settings = ref<{ anisetteUrl: string; zsignAvailable: boolean }>({
  anisetteUrl: '',
  zsignAvailable: false,
});

let stopFiles: (() => void) | undefined;

export async function connect(host: HostAdapter): Promise<void> {
  adapter.value = host;
  connectionState.value = 'starting';
  try {
    const connection = await host.connect();
    client.value = new AppsigndClient(connection);
    connectionState.value = 'ready';
    stopFiles = await host.listenFiles((paths) => {
      const ipa = paths.find((path) => path.toLowerCase().endsWith('.ipa'));
      if (ipa) incomingIpa.value = ipa;
    });
  } catch (error) {
    connectionState.value = 'unavailable';
    errorMessage.value = error instanceof Error ? error.message : String(error);
  }
}

export async function refresh(): Promise<void> {
  const current = client.value;
  if (!current) return;
  try {
    status.value = await current.status();
    settings.value = await current.settings();
    certs.value = (await current.certs()).certs;
    accounts.value = (await current.accounts()).accounts;
  } catch (error) {
    errorMessage.value = error instanceof Error ? error.message : String(error);
  }
}

export function trackJob(id: string): void {
  jobs.value = [{ state: 'running', phase: 'prepare', percent: 0, message: '', output: null, diagnostics: [] }, ...jobs.value];
  const current = client.value;
  if (!current) return;
  void pollJob(id, 0);
}

async function pollJob(id: string, attempts: number): Promise<void> {
  const current = client.value;
  if (!current) return;
  try {
    const job = await current.job(id);
    const index = jobs.value.findIndex((item) => (item as JobStatus & { id?: string }).id === id);
    const entry = { ...job, id } as JobStatus & { id?: string };
    if (index >= 0) jobs.value.splice(index, 1, entry);
    else jobs.value.unshift(entry);
    if (job.state === 'running' && attempts < 600) {
      setTimeout(() => void pollJob(id, attempts + 1), 500);
    } else {
      await refresh();
    }
  } catch {
    /* transient polling failures are ignored */
  }
}

export function jobId(job: JobStatus): string {
  return (job as JobStatus & { id?: string }).id ?? '';
}

export function dispose(): void {
  stopFiles?.();
  void client.value?.close();
  client.value = null;
}

