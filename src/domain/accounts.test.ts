import test from 'node:test';
import assert from 'node:assert/strict';
import { isValidAppleId, stateKey } from './accounts.ts';

test('accepts email-shaped Apple IDs only', () => {
  assert.equal(isValidAppleId('dev@example.com'), true);
  assert.equal(isValidAppleId('dev'), false);
  assert.equal(isValidAppleId('dev@example'), false);
});

test('maps validation states to i18n keys', () => {
  assert.equal(stateKey('two_factor_required'), 'accounts.twofa');
  assert.equal(stateKey('unsupported'), 'accounts.unsupported');
  assert.equal(stateKey('mystery'), 'accounts.unsupported');
});
