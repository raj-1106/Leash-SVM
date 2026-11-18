import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Keypair } from '@solana/web3.js';
import { decodeVault, programDataAuthority, trimmedLength } from '../src/decode.js';

/** Build account data in the layout programs/leash/src/state.rs produces. */
function encode(opts: { agent: Keypair | null; allowlist: Keypair[]; paused: boolean; pending: boolean }) {
  const parts: Buffer[] = [Buffer.alloc(8, 7)]; // discriminator
  const ownerMint = Keypair.generate();
  const guardian = Keypair.generate();
  parts.push(Buffer.from(ownerMint.publicKey.toBytes()));
  parts.push(opts.agent ? Buffer.concat([Buffer.from([1]), Buffer.from(opts.agent.publicKey.toBytes())]) : Buffer.from([0]));
  parts.push(Buffer.concat([Buffer.from([1]), Buffer.from(guardian.publicKey.toBytes())]));
  const nums = Buffer.alloc(8 + 8 + 4 + 4);
  nums.writeBigUInt64LE(500n, 0);
  nums.writeBigUInt64LE(2000n, 8);
  nums.writeUInt32LE(1440, 16);
  nums.writeUInt32LE(3600, 20);
  parts.push(nums, Buffer.alloc(24 * 16)); // buckets + epochs
  const n = Buffer.alloc(4);
  n.writeUInt32LE(opts.allowlist.length);
  parts.push(n, ...opts.allowlist.map((k) => Buffer.from(k.publicKey.toBytes())));
  parts.push(Buffer.from([opts.paused ? 1 : 0, opts.pending ? 1 : 0]));
  return { data: Buffer.concat(parts), ownerMint, guardian };
}

test('decodes the fields the verifier needs', () => {
  const agent = Keypair.generate();
  const vendors = [Keypair.generate(), Keypair.generate()];
  const { data, ownerMint, guardian } = encode({ agent, allowlist: vendors, paused: true, pending: false });
  const v = decodeVault(data);
  assert.equal(v.ownerMint, ownerMint.publicKey.toBase58());
  assert.equal(v.agent, agent.publicKey.toBase58());
  assert.equal(v.guardian, guardian.publicKey.toBase58());
  assert.equal(v.perTxCap, 500n);
  assert.equal(v.periodCap, 2000n);
  assert.equal(v.periodSecs, 1440);
  assert.equal(v.timelockSecs, 3600);
  assert.deepEqual(v.allowlist, vendors.map((k) => k.publicKey.toBase58()));
  assert.equal(v.paused, true);
  assert.equal(v.pending, false);
});

test('a revoked agent decodes as null', () => {
  const { data } = encode({ agent: null, allowlist: [Keypair.generate()], paused: false, pending: true });
  const v = decodeVault(data);
  assert.equal(v.agent, null);
  assert.equal(v.pending, true);
});

test('truncated data is rejected', () => {
  const { data } = encode({ agent: Keypair.generate(), allowlist: [Keypair.generate()], paused: false, pending: false });
  assert.throws(() => decodeVault(data.subarray(0, 100)));
});

test('an allowlist longer than 16 is rejected', () => {
  const { data } = encode({ agent: Keypair.generate(), allowlist: Array.from({ length: 17 }, () => Keypair.generate()), paused: false, pending: false });
  assert.throws(() => decodeVault(data), /allowlist/);
});

test('reads the upgrade authority from program data, or null when burned', () => {
  const key = Keypair.generate();
  const live = Buffer.alloc(45);
  live[12] = 1;
  Buffer.from(key.publicKey.toBytes()).copy(live, 13);
  assert.equal(programDataAuthority(live), key.publicKey.toBase58());
  assert.equal(programDataAuthority(Buffer.alloc(45)), null);
});

test('trims trailing zero padding like solana-verify', () => {
  assert.equal(trimmedLength(Buffer.from([1, 2, 3, 0, 0])), 3);
  assert.equal(trimmedLength(Buffer.from([0, 0])), 0);
  assert.equal(trimmedLength(Buffer.from([1, 0, 2])), 3);
});
