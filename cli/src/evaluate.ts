import type { Vault } from './decode.js';

export type Verdict = 'LOCKED_AND_VERIFIED' | 'CODE_UNVERIFIED' | 'UPGRADEABLE' | 'INVALID' | 'ERROR';

export interface Release {
  release_tag?: string;
  program_id: string;
  /** Hex SHA-256 of the released program, or null before the first release. */
  program_hash: string | null;
  /** Expected upgrade authority: null means it must be burned; a key means that multisig is accepted. */
  upgrade_authority: string | null;
}

export interface Observed {
  vaultOwner: string;
  vault: Vault | null;
  /** Upgrade authority of the program, null if burned. */
  upgradeAuthority: string | null;
  programHash: string;
}

export interface Result {
  verdict: Verdict;
  reasons: string[];
  info: string[];
}

/** One verdict from what was read on chain and the published release. No I/O, so it is easy to test. */
export function evaluate(o: Observed, release: Release): Result {
  const reasons: string[] = [];
  const info: string[] = [];

  if (o.vaultOwner !== release.program_id) {
    reasons.push(`vault is owned by ${o.vaultOwner}, not the Leash program ${release.program_id}`);
  }
  if (!o.vault) {
    reasons.push('vault data could not be decoded');
  } else {
    if (!o.vault.agent) reasons.push('vault has no agent key');
    if (o.vault.allowlist.length === 0) reasons.push('vault allowlist is empty');
    if (o.vault.perTxCap === 0n || o.vault.perTxCap > o.vault.periodCap) reasons.push('vault caps are invalid');
    if (o.vault.paused) info.push('vault is paused');
    if (o.vault.pending) info.push('an owner action is queued');
    if (!o.vault.guardian) info.push('vault has no guardian');
  }
  if (reasons.length) return { verdict: 'INVALID', reasons, info };

  if (o.upgradeAuthority !== release.upgrade_authority) {
    reasons.push(
      o.upgradeAuthority === null
        ? 'upgrade authority is burned, but the release expects a multisig'
        : `program can be upgraded by ${o.upgradeAuthority}` +
            (release.upgrade_authority ? `, release expects ${release.upgrade_authority}` : ''),
    );
    return { verdict: 'UPGRADEABLE', reasons, info };
  }

  if (!release.program_hash) {
    reasons.push('the release has no published program hash');
    return { verdict: 'CODE_UNVERIFIED', reasons, info };
  }
  if (o.programHash !== release.program_hash) {
    reasons.push(`program hash ${o.programHash} does not match the release ${release.program_hash}`);
    return { verdict: 'CODE_UNVERIFIED', reasons, info };
  }
  return { verdict: 'LOCKED_AND_VERIFIED', reasons, info };
}
