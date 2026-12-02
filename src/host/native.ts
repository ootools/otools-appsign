/** Native command client; SDK aliases adapt official Tauri calls to OTools. */
import { invoke } from '@tauri-apps/api/core';
import type { AccountSummary, BaseProject, CertSummary, InspectResult, JobStatus, ServiceStatus } from '../types.ts';

export class AppsignError extends Error {
  constructor(message: string) { super(message); this.name = 'AppsignError'; }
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


export class AppsignClient {
  constructor(private readonly invokeCommand: typeof invoke = invoke) {}

  private async request<T>(method: string, payload: Record<string, unknown> = {}): Promise<T> {
    try {
      const result = await this.invokeCommand<T | { ok: boolean; data?: T; error?: string }>(method, payload);
      if (result && typeof result === 'object' && 'ok' in result) {
        const envelope = result as { ok: boolean; data?: T; error?: string };
        if (envelope.ok === false) throw new AppsignError(envelope.error || 'Native signing command failed.');
        if ('data' in envelope) return envelope.data as T;
      }
      return result as T;
    } catch (error) {
      if (error instanceof AppsignError) throw error;
      throw new AppsignError(error instanceof Error ? error.message : String(error));
    }
  }

  status(): Promise<ServiceStatus> { return this.request('appsign_status'); }
  settings(): Promise<{ anisetteUrl: string; zsignAvailable: boolean }> { return this.request('appsign_settings'); }
  setAnisetteUrl(anisetteUrl: string): Promise<{ ok: boolean }> { return this.request('appsign_set_settings', { anisette_url: anisetteUrl }); }
  certs(): Promise<{ certs: CertSummary[] }> { return this.request('appsign_certs'); }
  importCert(body: { p12_path: string; password: string; provision_path?: string; label?: string }): Promise<{ certId: string; summary: CertSummary }> {
    return this.request('appsign_import_cert', body);
  }
  checkCert(id: string): Promise<{ valid: boolean; details: Record<string, string>; summary: CertSummary }> { return this.request('appsign_check_cert', { id }); }
  deleteCert(id: string): Promise<{ ok: boolean }> { return this.request('appsign_delete_cert', { id }); }
  accounts(): Promise<{ accounts: AccountSummary[] }> { return this.request('appsign_accounts'); }
  addAccount(body: { apple_id: string; password: string; label?: string }): Promise<{ accountId: string; state: string }> { return this.request('appsign_add_account', body); }
  deleteAccount(id: string): Promise<{ ok: boolean }> { return this.request('appsign_delete_account', { id }); }
  validateAccount(id: string, code?: string): Promise<{ state: string; detail: string; localChecks?: Record<string, boolean> }> { return this.request('appsign_validate_account', { id, code: code ?? null }); }
  inspect(ipaPath: string): Promise<InspectResult> { return this.request('appsign_inspect', { ipa_path: ipaPath }); }
  sign(body: SignStartRequest): Promise<{ jobId: string }> { return this.request('appsign_sign', { ...body }); }
  job(id: string): Promise<JobStatus> { return this.request('appsign_job', { id }); }
  async cancel(id: string): Promise<void> { await this.request('appsign_cancel', { id }); }
  hbuilderxProjects(root: string): Promise<{ projects: BaseProject[] }> { return this.request('appsign_hbuilderx_scan', { root }); }
  hbuilderxOneClick(body: { ipa_path: string; identity_mode: 'certificate' | 'adhoc'; cert_id?: string; output_mode: 'beside' | 'inplace' }): Promise<{ jobId: string; ipaPath: string; outputPath: string }> {
    return this.request('appsign_hbuilderx_one_click', body);
  }
  async close(): Promise<void> { try { await this.request('appsign_close'); } catch { /* host shutdown is the final cleanup authority */ } }
}
