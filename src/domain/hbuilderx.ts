import type { BaseProject } from '../types.ts';

export function kindLabelKey(kind: BaseProject['kind']): string {
  switch (kind) {
    case 'custom':
      return 'hbx.kind.custom';
    case 'sdk':
      return 'hbx.kind.sdk';
    case 'vapor':
      return 'hbx.kind.vapor';
    default:
      return 'hbx.kind.standard';
  }
}

export function isCustomBase(project: BaseProject): boolean {
  return project.kind !== 'standard_copy';
}

export function displayName(project: BaseProject): string {
  return project.app_name || project.app_id || project.project_path.split(/[\\/]/).pop() || project.ipa_name;
}

export function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}
