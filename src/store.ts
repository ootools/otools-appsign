import { ref, shallowRef } from 'vue';
import { AppsignClient } from './host/native.ts';
import type { HostAdapter } from './host/adapter.ts';
import type { AccountSummary, CertSummary, InspectResult, JobStatus, ServiceStatus } from './types.ts';

export const client = shallowRef<AppsignClient | null>(null);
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
const pollTimers = new Set<ReturnType<typeof setTimeout>>();
let generation = 0;

export async function connect(host: HostAdapter): Promise<void> {
  const currentGeneration = ++generation;
  adapter.value = host;
  errorMessage.value = '';
  client.value = null;
  connectionState.value = 'starting';
  try {
    const connected = await host.connect();
    if (generation !== currentGeneration) { await connected.close(); return; }
    client.value = connected;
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
  const pending = { id, state: 'running' as const, phase: 'prepare', percent: 0, message: '', output: null, diagnostics: [] };
  jobs.value = [pending, ...jobs.value];
  const current = client.value;
  if (!current) return;
  void pollJob(id, 0, generation);
}

async function pollJob(id: string, attempts: number, started: number): Promise<void> {
  const current = client.value;
  if (!current) return;
  try {
    const job = await current.job(id);
    if (client.value !== current || started !== generation) return;
    const index = jobs.value.findIndex((item) => (item as JobStatus & { id?: string }).id === id);
    const entry = { ...job, id } as JobStatus & { id?: string };
    if (index >= 0) jobs.value.splice(index, 1, entry);
    else jobs.value.unshift(entry);
    if (job.state === 'running' && attempts < 600) {
      const timer = setTimeout(() => { pollTimers.delete(timer); void pollJob(id, attempts + 1, started); }, 500);
      pollTimers.add(timer);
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
  generation++;
  for (const timer of pollTimers) clearTimeout(timer);
  pollTimers.clear();
  stopFiles?.();
  stopFiles = undefined;
  void client.value?.close();
  client.value = null;
}

