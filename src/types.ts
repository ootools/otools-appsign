export interface CertSummary {
  id: string;
  label: string;
  subject: string;
  cert_type: string;
  team_id: string;
  expiry: string;
  valid: boolean;
}

export interface AccountSummary {
  id: string;
  apple_id: string;
  label: string;
  state: string;
  note: string;
}

export type JobState = 'running' | 'done' | 'failed' | 'cancelled';

export interface JobStatus {
  state: JobState;
  phase: string;
  percent: number;
  message: string;
  output: string | null;
  diagnostics: string[];
  lines?: string[];
}

export interface SignConfig {
  ipaPath: string;
  outputPath: string;
  identityMode: 'certificate' | 'adhoc';
  certId: string;
  bundleId: string;
  bundleName: string;
  bundleVersion: string;
  minVersion: string;
  removeExtensions: boolean;
  removeWatch: boolean;
  enableDocs: boolean;
  force: boolean;
}

export interface ServiceStatus {
  version: string;
  uptimeSeconds: number;
  zsignAvailable: boolean;
  anisetteConfigured: boolean;
  jobsActive: number;
  certCount: number;
  accountCount: number;
}

export interface InspectResult {
  bundleId: string;
  name: string;
  version: string;
  minVersion: string;
  teamId: string;
  iconDataUrl: string;
}

export interface BaseProject {
  project_path: string;
  app_id: string;
  app_name: string;
  ipa_path: string;
  ipa_name: string;
  kind: 'custom' | 'sdk' | 'vapor' | 'standard_copy';
  modified: string;
  size: number;
}
