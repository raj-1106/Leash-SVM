import { PublicKey, TransactionInstruction } from '@solana/web3.js';

export const PROGRAM_ID = new PublicKey('kyj7w2pZ17uYoBjDcVuezdzdUx5sjXCAcqn9VXSkw91');
const BUCKETS = 24;

export type PendingAction =
  | { kind: 'Unpause' }
  | { kind: 'RaiseCaps'; perTxCap: bigint; periodCap: bigint }
  | { kind: 'AddRecipient'; recipient: string }
  | { kind: 'SetAgent'; agent: string }
  | { kind: 'Withdraw'; amount: bigint; to: string };

export interface Vault {
  ownerMint: string;
  agent: string | null;
  guardian: string | null;
  perTxCap: bigint;
  periodCap: bigint;
  periodSecs: number;
  timelockSecs: number;
  buckets: bigint[];
  bucketEpoch: bigint[];
  allowlist: string[];
  paused: boolean;
  pending: { action: PendingAction; proposedAt: number; proposer: string } | null;
}

export function vaultPda(ownerMint: PublicKey): PublicKey {
  return PublicKey.findProgramAddressSync([new TextEncoder().encode('vault'), ownerMint.toBytes()], PROGRAM_ID)[0];
}

/** Decode a VaultConfig account (Anchor layout, see programs/leash/src/state.rs). */
export function decodeVault(data: Uint8Array): Vault {
  const v = new DataView(data.buffer, data.byteOffset, data.byteLength);
  let o = 8; // Anchor discriminator
  const key = () => new PublicKey(data.slice(o, (o += 32))).toBase58();
  const optKey = () => (data[o++] === 1 ? key() : null);
  const u64 = () => ((o += 8), v.getBigUint64(o - 8, true));
  const i64 = () => ((o += 8), v.getBigInt64(o - 8, true));
  const u32 = () => ((o += 4), v.getUint32(o - 4, true));

  const ownerMint = key();
  const agent = optKey();
  const guardian = optKey();
  const perTxCap = u64();
  const periodCap = u64();
  const periodSecs = u32();
  const timelockSecs = u32();
  const buckets = Array.from({ length: BUCKETS }, u64);
  const bucketEpoch = Array.from({ length: BUCKETS }, i64);
  const allowlist = Array.from({ length: u32() }, key);
  const paused = data[o++] === 1;
  let pending: Vault['pending'] = null;
  if (data[o++] === 1) {
    const tag = data[o++];
    let action: PendingAction;
    if (tag === 0) action = { kind: 'Unpause' };
    else if (tag === 1) action = { kind: 'RaiseCaps', perTxCap: u64(), periodCap: u64() };
    else if (tag === 2) action = { kind: 'AddRecipient', recipient: key() };
    else if (tag === 3) action = { kind: 'SetAgent', agent: key() };
    else if (tag === 4) action = { kind: 'Withdraw', amount: u64(), to: key() };
    else throw new Error('unknown pending action');
    pending = { action, proposedAt: Number(i64()), proposer: key() };
  }
  return { ownerMint, agent, guardian, perTxCap, periodCap, periodSecs, timelockSecs, buckets, bucketEpoch, allowlist, paused, pending };
}

/** Spent inside the rolling window ending at `now` (mirrors VaultConfig::window_total). */
export function windowTotal(v: Vault, now: number): bigint {
  const bucketSecs = Math.floor(v.periodSecs / BUCKETS);
  const epoch = BigInt(Math.floor(now / bucketSecs));
  let total = 0n;
  for (let i = 0; i < BUCKETS; i++) {
    if (v.bucketEpoch[i] > epoch - BigInt(BUCKETS) && v.bucketEpoch[i] <= epoch) total += v.buckets[i];
  }
  return total;
}

const LAMPORTS = 1_000_000_000n;

export function formatSol(l: bigint): string {
  const frac = (l % LAMPORTS).toString().padStart(9, '0').replace(/0+$/, '');
  return `${l / LAMPORTS}${frac ? '.' + frac : ''} SOL`;
}

/** Parse a decimal SOL string to lamports without floats. Returns null if invalid. */
export function parseSol(s: string): bigint | null {
  const m = /^(\d+)(?:\.(\d{1,9}))?$/.exec(s.trim());
  return m ? BigInt(m[1]) * LAMPORTS + BigInt((m[2] ?? '').padEnd(9, '0')) : null;
}

export function formatDuration(secs: number): string {
  if (secs <= 0) return '0s';
  const h = Math.floor(secs / 3600), m = Math.floor((secs % 3600) / 60), s = secs % 60;
  return [h && `${h}h`, m && `${m}m`, !h && s && `${s}s`].filter(Boolean).join(' ');
}

async function disc(name: string): Promise<Uint8Array> {
  const h = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(`global:${name}`));
  return new Uint8Array(h).slice(0, 8);
}

const u64le = (n: bigint) => {
  const b = new Uint8Array(8);
  new DataView(b.buffer).setBigUint64(0, n, true);
  return b;
};
const cat = (...p: Uint8Array[]) => Uint8Array.from(p.flatMap((x) => [...x]));

// Anchor encodes an omitted optional account as the program id.
const acct = (pubkey: PublicKey, isSigner = false, isWritable = false) => ({ pubkey, isSigner, isWritable });
const opt = (k: PublicKey | null, isSigner = false) => acct(k ?? PROGRAM_ID, isSigner && !!k);

export async function pauseIx(authority: PublicKey, vault: PublicKey, ownerToken: PublicKey | null) {
  return new TransactionInstruction({
    programId: PROGRAM_ID,
    keys: [acct(authority, true), acct(vault, false, true), opt(ownerToken)],
    data: Buffer.from(await disc('pause')),
  });
}

export async function tightenIx(owner: PublicKey, vault: PublicKey, ownerToken: PublicKey, perTx: bigint, period: bigint) {
  return new TransactionInstruction({
    programId: PROGRAM_ID,
    keys: [acct(owner, true), acct(vault, false, true), acct(ownerToken)],
    data: Buffer.from(cat(await disc('tighten'), u64le(perTx), u64le(period))),
  });
}

export async function proposeIx(owner: PublicKey, vault: PublicKey, ownerToken: PublicKey, a: PendingAction) {
  let body: Uint8Array;
  if (a.kind === 'Unpause') body = Uint8Array.of(0);
  else if (a.kind === 'RaiseCaps') body = cat(Uint8Array.of(1), u64le(a.perTxCap), u64le(a.periodCap));
  else throw new Error('unsupported action');
  return new TransactionInstruction({
    programId: PROGRAM_ID,
    keys: [acct(owner, true), acct(vault, false, true), acct(ownerToken)],
    data: Buffer.from(cat(await disc('propose'), body)),
  });
}

/** Execute a queued Unpause or RaiseCaps (no destination account needed). */
export async function executeIx(owner: PublicKey, vault: PublicKey, ownerToken: PublicKey) {
  return new TransactionInstruction({
    programId: PROGRAM_ID,
    keys: [acct(owner, true), acct(vault, false, true), acct(ownerToken), opt(null)],
    data: Buffer.from(await disc('execute')),
  });
}

export async function cancelIx(authority: PublicKey, vault: PublicKey, ownerToken: PublicKey | null) {
  return new TransactionInstruction({
    programId: PROGRAM_ID,
    keys: [acct(authority, true), acct(vault, false, true), opt(ownerToken)],
    data: Buffer.from(await disc('cancel')),
  });
}

export async function spendIx(agent: PublicKey, vault: PublicKey, recipient: PublicKey, amount: bigint) {
  const memo = new TextEncoder().encode('attack demo');
  const len = new Uint8Array(4);
  new DataView(len.buffer).setUint32(0, memo.length, true);
  return new TransactionInstruction({
    programId: PROGRAM_ID,
    keys: [acct(agent, true), acct(vault, false, true), acct(recipient, false, true)],
    data: Buffer.from(cat(await disc('spend'), u64le(amount), len, memo)),
  });
}

