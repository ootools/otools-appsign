import test from 'node:test';
import assert from 'node:assert/strict';
import { certLabel, expiringSoon, expiryDays } from './certs.ts';

const cert = {
  id: 'cert-1',
  label: 'dev',
  subject: 'Apple Development',
  cert_type: 'development',
  team_id: 'TEAM',
  expiry: '2030-01-01T00:00:00Z (365 days remaining)',
  valid: true,
};

test('parses zsign expiry text', () => {
  assert.equal(expiryDays(cert, Date.parse('2029-12-31T00:00:00Z')), 1);
  assert.equal(expiryDays({ ...cert, expiry: '' }), null);
});

test('expiring threshold includes expired and seven-day certificates', () => {
  assert.equal(expiringSoon(0), true);
  assert.equal(expiringSoon(7), true);
  assert.equal(expiringSoon(8), false);
  assert.equal(expiringSoon(null), false);
});

test('falls back through label, subject and id', () => {
  assert.equal(certLabel(cert), 'dev');
  assert.equal(certLabel({ ...cert, label: '' }), 'Apple Development');
});
