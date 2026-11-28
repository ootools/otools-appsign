const STATE_KEYS: Record<string, string> = {
  ok: 'accounts.ok',
  two_factor_required: 'accounts.twofa',
  anisette_unavailable: 'accounts.anisette',
  invalid_credentials: 'accounts.invalid',
  network_error: 'accounts.network',
  unsupported: 'accounts.unsupported',
};

export function isValidAppleId(value: string): boolean {
  const text = value.trim();
  return (
    text.length >= 6 &&
    text.length <= 254 &&
    !text.startsWith('@') &&
    !text.endsWith('@') &&
    text.split('@').length === 2 &&
    (text.split('@')[1] ?? '').includes('.')
  );
}

export function stateKey(state: string): string {
  return STATE_KEYS[state] ?? 'accounts.unsupported';
}
