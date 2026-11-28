import type { CertSummary } from '../types.ts';

export function expiryDays(cert: CertSummary, now = Date.now()): number | null {
  if (!cert.expiry) return null;
  const text = cert.expiry.replace(/\s*\(.*\)\s*$/, '').trim();
  const timestamp = Date.parse(text);
  if (Number.isNaN(timestamp)) return null;
  return Math.ceil((timestamp - now) / 86_400_000);
}

export function certLabel(cert: CertSummary): string {
  return cert.label || cert.subject || cert.id;
}

export function expiringSoon(days: number | null): boolean {
  return days !== null && days <= 7;
}
