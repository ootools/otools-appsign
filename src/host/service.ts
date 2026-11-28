/** appsignd sidecar client: stdio handshake -> loopback HTTP. */
import type { SidecarApi, SidecarEvent } from 'otools-plugin-sdk';
import type { AccountSummary, BaseProject, CertSummary, InspectResult, JobStatus, ServiceStatus } from '../types.ts';

export class AppsigndError extends Error {
  constructor(
    public readonly code: 'quota' | 'startup' | 'network' | 'service',
    message: string,
  ) {
    super(message);
    this.name = 'AppsigndError';
  }
}

interface ReadyMessage {
  event: 'ready';
  port: number;
  protocol: 1;
}

export class JsonLineBuffer {
  private carry = '';
  constructor(private readonly maxLineBytes = 64 * 1024) {}

  push(chunk: string): unknown[] {
    this.carry += chunk;
    const lines = this.carry.split('\n');
    if (lines.some((line) => new TextEncoder().encode(line).byteLength > this.maxLineBytes)) {
      this.carry = '';
      throw new Error('sidecar stdout line exceeded limit');
    }
    this.carry = lines.pop() ?? '';
    return lines.flatMap((line) => {
      const text = line.trim();
      if (!text) return [];
      try {
        return [JSON.parse(text) as unknown];
      } catch {
        return [];
      }
    });
  }

  reset(): void {
    this.carry = '';
  }
}

export function parseReady(value: unknown): ReadyMessage | null {
  if (!value || typeof value !== 'object') return null;
  const record = value as Record<string, unknown>;
  if (
    record.event !== 'ready' ||
    record.protocol !== 1 ||
    typeof record.port !== 'number' ||
    !Number.isInteger(record.port) ||
    record.port < 1 ||
    record.port > 65535
  ) {
    return null;
  }
  return { event: 'ready', port: record.port, protocol: 1 };
}

export function createSessionToken(): string {
  const bytes = new Uint8Array(32);
  if (!globalThis.crypto?.getRandomValues) throw new Error('Secure random tokens are unavailable');
  globalThis.crypto.getRandomValues(bytes);
  return [...bytes].map((byte) => byte.toString(16).padStart(2, '0')).join('');
}

export interface SidecarConnection {
  origin: string;
  token: string;
  dispose(): Promise<void>;
}

export async function connectAppsignd(api: SidecarApi, timeoutMs = 15_000): Promise<SidecarConnection> {
  const token = createSessionToken();
  const lines = new JsonLineBuffer();
  let handle = '';
  let stop: (() => void) | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let disposed = false;
  const early: SidecarEvent[] = [];
  let resolveReady!: (port: number) => void;
  let rejectReady!: (reason: Error) => void;
  const ready = new Promise<number>((resolve, reject) => {
    resolveReady = resolve;
    rejectReady = reject;
  });
  void ready.catch(() => {});
  const dispose = async () => {
    if (disposed) return;
    disposed = true;
    if (timer) clearTimeout(timer);
    stop?.();
    lines.reset();
    if (handle) {
      try {
        await api.kill(handle);
      } catch {
        /* host view lifecycle is the final cleanup authority */
      }
    }
  };
  const receive = (event: SidecarEvent) => {
    if (disposed) return;
    if (!handle) {
      if (early.length < 32) early.push(event);
      return;
    }
    if (event.handle !== handle) return;
    if (event.event === 'exit' || event.event === 'overflow') {
      rejectReady(new AppsigndError('startup', 'The signing service stopped before it was ready.'));
      return;
    }
    if (event.event !== 'output' || event.stream !== 'stdout') return;
    try {
      for (const line of lines.push(event.data)) {
        const value = parseReady(line);
        if (value) resolveReady(value.port);
      }
    } catch {
      rejectReady(new AppsigndError('startup', 'The signing service sent an invalid handshake.'));
    }
  };
  try {
    stop = await api.onEvent(receive);
    const spawned = await api.spawn('appsignd', ['--stdio'], { lifetime: 'view' });
    handle = spawned.handle;
    for (const event of early) receive(event);
    timer = setTimeout(
      () => rejectReady(new AppsigndError('startup', 'The signing service did not become ready.')),
      timeoutMs,
    );
    const origin = typeof window !== 'undefined' ? window.location.origin : 'http://127.0.0.1';
    await api.writeStdin(handle, `${JSON.stringify({ type: 'init', token, origin })}\n`);
    const port = await ready;
    clearTimeout(timer);
    if (!Number.isInteger(port) || port < 1 || port > 65535) {
      throw new AppsigndError('startup', 'invalid sidecar port');
    }
    return { origin: `http://127.0.0.1:${port}`, token, dispose };
  } catch (error) {
    await dispose();
    if (error instanceof AppsigndError) throw error;
    const message = error instanceof Error ? error.message : String(error);
    if (/quota|limit|最多|上限|8.*(?:slot|进程|服务)|too many/i.test(message)) {
      throw new AppsigndError('quota', 'All sidecar slots are in use');
    }
    throw new AppsigndError('startup', 'Unable to start the signing service.');
  }
}

export interface SignStartRequest {
  ipa_path: string;
  output_path: string;
  identity_mode: 'certificate' | 'adhoc';
  cert_id?: string;
  bundle_id?: string;
  bundle_name?: string;
  bundle_version?: string;
  min_version?: string;
  remove_extensions?: boolean;
  remove_watch?: boolean;
  enable_docs?: boolean;
  force?: boolean;
}

export class AppsigndClient {
  constructor(
    private readonly connection: SidecarConnection,
    private readonly fetcher: typeof fetch = globalThis.fetch,
  ) {}

  get origin(): string {
    return this.connection.origin;
  }

  private async request<T>(path: string, body?: unknown, method?: string): Promise<T> {
    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 60_000);
    try {
      const response = await this.fetcher(`${this.connection.origin}${path}`, {
        method: method ?? (body === undefined ? 'GET' : 'POST'),
        signal: controller.signal,
        credentials: 'omit',
        cache: 'no-store',
        headers: {
          Authorization: `Bearer ${this.connection.token}`,
          ...(body === undefined ? {} : { 'Content-Type': 'application/json' }),
        },
        ...(body === undefined ? {} : { body: JSON.stringify(body) }),
      });
      if (!response.ok) {
        let message = `appsignd request failed (${response.status})`;
        try {
          const payload = (await response.json()) as { error?: string };
          if (payload?.error) message = payload.error;
        } catch {
          /* keep default message */
        }
        throw new AppsigndError(response.status === 429 ? 'quota' : 'service', message);
      }
      return (await response.json()) as T;
    } catch (error) {
      if (error instanceof AppsigndError) throw error;
      throw new AppsigndError('network', 'The local signing service is unavailable.');
    } finally {
      clearTimeout(timeout);
    }
  }

  status(): Promise<ServiceStatus> {
    return this.request('/api/status');
  }

  settings(): Promise<{ anisetteUrl: string; zsignAvailable: boolean }> {
    return this.request('/api/settings');
  }

  setAnisetteUrl(anisetteUrl: string): Promise<{ ok: boolean }> {
    return this.request('/api/settings', { anisette_url: anisetteUrl });
  }

  certs(): Promise<{ certs: CertSummary[] }> {
    return this.request('/api/certs');
  }

  importCert(body: { p12_path: string; password: string; provision_path?: string; label?: string }): Promise<{
    certId: string;
    summary: CertSummary;
  }> {
    return this.request('/api/certs/import', body);
  }

  checkCert(id: string): Promise<{ valid: boolean; details: Record<string, string>; summary: CertSummary }> {
    return this.request(`/api/certs/${encodeURIComponent(id)}/check`, {});
  }

  deleteCert(id: string): Promise<{ ok: boolean }> {
    return this.request(`/api/certs/${encodeURIComponent(id)}`, undefined, 'DELETE');
  }

  accounts(): Promise<{ accounts: AccountSummary[] }> {
    return this.request('/api/accounts');
  }

  addAccount(body: { apple_id: string; password: string; label?: string }): Promise<{ accountId: string; state: string }> {
    return this.request('/api/accounts', body);
  }

  deleteAccount(id: string): Promise<{ ok: boolean }> {
    return this.request(`/api/accounts/${encodeURIComponent(id)}`, undefined, 'DELETE');
  }

  validateAccount(id: string, code?: string): Promise<{ state: string; detail: string; localChecks?: Record<string, boolean> }> {
    return this.request(`/api/accounts/${encodeURIComponent(id)}/validate`, { code: code ?? null });
  }

  inspect(ipaPath: string): Promise<InspectResult> {
    return this.request('/api/inspect', { ipa_path: ipaPath });
  }

  sign(body: SignStartRequest): Promise<{ jobId: string }> {
    return this.request('/api/sign', body);
  }

  job(id: string): Promise<JobStatus> {
    return this.request(`/api/sign/${encodeURIComponent(id)}`);
  }

  eventsUrl(id: string): string {
    const url = new URL(`/api/sign/${encodeURIComponent(id)}/events`, this.connection.origin);
    url.searchParams.set('access_token', this.connection.token);
    return url.href;
  }

  async cancel(id: string): Promise<void> {
    await this.request(`/api/sign/${encodeURIComponent(id)}/cancel`, {});
  }

  hbuilderxProjects(root: string): Promise<{ projects: BaseProject[] }> {
    return this.request('/api/hbuilderx/scan', { root });
  }

  hbuilderxOneClick(body: {
    ipa_path: string;
    identity_mode: 'certificate' | 'adhoc';
    cert_id?: string;
    output_mode: 'beside' | 'inplace';
  }): Promise<{ jobId: string; ipaPath: string; outputPath: string }> {
    return this.request('/api/hbuilderx/one-click', body);
  }
  async close(): Promise<void> {
    try {
      await this.request('/api/close', {});
    } catch {
      /* service may already be gone */
    } finally {
      await this.connection.dispose();
    }
  }
}

