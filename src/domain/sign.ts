import type { SignConfig } from '../types.ts';

export function validateSignConfig(config: SignConfig): string | null {
  if (!config.ipaPath) return 'sign.needIpa';
  if (!config.outputPath) return 'sign.needOutput';
  if (config.identityMode === 'certificate' && !config.certId) return 'sign.noCert';
  if (config.minVersion && !/^\d+(?:\.\d+)?$/.test(config.minVersion.trim())) return 'common.error';
  if (config.bundleVersion && !/^\d+(?:\.\d+){0,2}$/.test(config.bundleVersion.trim())) return 'common.error';
  return null;
}

export function phasePercent(phase: string): number {
  switch (phase) {
    case 'prepare':
      return 5;
    case 'unzip':
      return 15;
    case 'sign':
      return 55;
    case 'zip':
      return 80;
    case 'verify':
      return 95;
    case 'done':
      return 100;
    default:
      return 0;
  }
}
