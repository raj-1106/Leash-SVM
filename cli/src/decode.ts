import { PublicKey } from '@solana/web3.js';

export interface Vault {
  ownerMint: string;
  agent: string | null;
  guardian: string | null;
  perTxCap: bigint;
  periodCap: bigint;
  periodSecs: number;
  timelockSecs: number;
  allowlist: string[];
  paused: boolean;
  pending: boolean;
}

const BUCKETS = 24;

/** Decode a VaultConfig account (Anchor layout, see programs/leash/src/state.rs). */
export function decodeVault(data: Uint8Array): Vault {
  const v = new DataView(data.buffer, data.byteOffset, data.byteLength);
  let o = 8; // Anchor discriminator
  const need = (n: number) => {
    if (o + n > data.length) throw new Error('vault account data is too short');
  };
  const key = (): string => {
    need(32);
    const k = new PublicKey(data.slice(o, o + 32)).toBase58();
    o += 32;
    return k;
  };
  const optKey = (): string | null => {
    need(1);
    const tag = data[o++];
    if (tag === 0) return null;
    if (tag !== 1) throw new Error('bad option tag');
    return key();
  };
  const u64 = (): bigint => {
    need(8);
    const x = v.getBigUint64(o, true);
    o += 8;
    return x;
  };
  const u32 = (): number => {
    need(4);
    const x = v.getUint32(o, true);
    o += 4;
    return x;
  };

  const ownerMint = key();
  const agent = optKey();
  const guardian = optKey();
  const perTxCap = u64();
  const periodCap = u64();
  const periodSecs = u32();
  const timelockSecs = u32();
  need(BUCKETS * 16);
  o += BUCKETS * 8; // buckets
  o += BUCKETS * 8; // bucket_epoch
  const n = u32();
  if (n > 16) throw new Error('allowlist longer than the program allows');
  const allowlist: string[] = [];
  for (let i = 0; i < n; i++) allowlist.push(key());
  need(2);
  const paused = data[o++] === 1;
  const pending = data[o++] === 1;
  return { ownerMint, agent, guardian, perTxCap, periodCap, periodSecs, timelockSecs, allowlist, paused, pending };
}

/** Header of a ProgramData account: 4 (enum) + 8 (slot) + 1 + 32 (upgrade authority option). */
export const PROGRAMDATA_HEADER = 45;

export function programDataAuthority(data: Uint8Array): string | null {
  if (data.length < PROGRAMDATA_HEADER) throw new Error('program data account is too short');
  if (data[12] === 0) return null;
  return new PublicKey(data.slice(13, 45)).toBase58();
}

/** Hex SHA-256 of the program bytes with trailing zero padding removed, as `solana-verify` does. */
export function trimmedLength(elf: Uint8Array): number {
  let end = elf.length;
  while (end > 0 && elf[end - 1] === 0) end--;
  return end;
}
