import assert from 'node:assert/strict';
import { test } from 'node:test';
import { evaluate, type Observed, type Release } from '../src/evaluate.js';
import type { Vault } from '../src/decode.js';

const PROGRAM = 'Leash1111111111111111111111111111111111111';
const HASH = 'a'.repeat(64);

const vault: Vault = {
  ownerMint: 'Mint',
  agent: 'Agent',
  guardian: 'Guardian',
  perTxCap: 500n,
  periodCap: 2000n,
  periodSecs: 1440,
  timelockSecs: 3600,
  allowlist: ['Vendor'],
  paused: false,
  pending: false,
};
const release: Release = { program_id: PROGRAM, program_hash: HASH, upgrade_authority: null };
const good: Observed = { vaultOwner: PROGRAM, vault, upgradeAuthority: null, programHash: HASH };

test('matching hash, burned authority and a valid vault is LOCKED_AND_VERIFIED', () => {
  assert.equal(evaluate(good, release).verdict, 'LOCKED_AND_VERIFIED');
});

test('a vault owned by another program is INVALID', () => {
  assert.equal(evaluate({ ...good, vaultOwner: 'Other' }, release).verdict, 'INVALID');
});

test('undecodable vault data is INVALID', () => {
  assert.equal(evaluate({ ...good, vault: null }, release).verdict, 'INVALID');
});

test('a vault with no agent key is INVALID', () => {
  assert.equal(evaluate({ ...good, vault: { ...vault, agent: null } }, release).verdict, 'INVALID');
});

test('a vault with an empty allowlist is INVALID', () => {
  assert.equal(evaluate({ ...good, vault: { ...vault, allowlist: [] } }, release).verdict, 'INVALID');
});

test('invalid caps are INVALID', () => {
  assert.equal(evaluate({ ...good, vault: { ...vault, perTxCap: 0n } }, release).verdict, 'INVALID');
  assert.equal(evaluate({ ...good, vault: { ...vault, perTxCap: 3000n } }, release).verdict, 'INVALID');
});

test('a single upgrade authority is UPGRADEABLE, even when the hash matches', () => {
  const r = evaluate({ ...good, upgradeAuthority: 'Dev' }, release);
  assert.equal(r.verdict, 'UPGRADEABLE');
  assert.match(r.reasons[0], /Dev/);
});

test('an authority the release names is accepted as a multisig', () => {
  const r = evaluate({ ...good, upgradeAuthority: 'Squads' }, { ...release, upgrade_authority: 'Squads' });
  assert.equal(r.verdict, 'LOCKED_AND_VERIFIED');
});

test('a burned authority is rejected when the release expects a multisig', () => {
  const r = evaluate(good, { ...release, upgrade_authority: 'Squads' });
  assert.equal(r.verdict, 'UPGRADEABLE');
});

test('a hash that differs from the release is CODE_UNVERIFIED', () => {
  assert.equal(evaluate({ ...good, programHash: 'b'.repeat(64) }, release).verdict, 'CODE_UNVERIFIED');
});

test('a release without a published hash is CODE_UNVERIFIED', () => {
  assert.equal(evaluate(good, { ...release, program_hash: null }).verdict, 'CODE_UNVERIFIED');
});

test('upgradeability is reported before a hash mismatch', () => {
  const r = evaluate({ ...good, upgradeAuthority: 'Dev', programHash: 'b'.repeat(64) }, release);
  assert.equal(r.verdict, 'UPGRADEABLE');
});

test('a paused vault with a pending action still verifies, with notes', () => {
  const r = evaluate({ ...good, vault: { ...vault, paused: true, pending: true } }, release);
  assert.equal(r.verdict, 'LOCKED_AND_VERIFIED');
  assert.deepEqual(r.info, ['vault is paused', 'an owner action is queued']);
});
