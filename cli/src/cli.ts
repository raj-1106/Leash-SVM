#!/usr/bin/env node
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { Connection, PublicKey } from '@solana/web3.js';
import { decodeVault, PROGRAMDATA_HEADER, programDataAuthority, trimmedLength } from './decode.js';
import { evaluate, type Release } from './evaluate.js';

const USAGE = 'Usage: leash verify <vault> [--rpc <url>] [--release <path>] [--json]';

function arg(args: string[], name: string): string | undefined {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : undefined;
}

async function main(): Promise<number> {
  const args = process.argv.slice(2);
  if (args[0] !== 'verify' || !args[1] || args[1].startsWith('--')) {
    console.error(USAGE);
    return 2;
  }
  const rpc = arg(args, '--rpc') ?? 'https://api.devnet.solana.com';
  const releasePath = arg(args, '--release') ?? new URL('../../release.json', import.meta.url).pathname;
  const json = args.includes('--json');

  const out = (verdict: string, reasons: string[], info: string[], extra: object = {}) => {
    if (json) console.log(JSON.stringify({ verdict, reasons, info, ...extra }, null, 2));
    else {
      console.log(`STATUS: [ ${verdict} ]`);
      for (const r of reasons) console.log(`  - ${r}`);
      for (const i of info) console.log(`  note: ${i}`);
    }
  };

  try {
    const release: Release = JSON.parse(readFileSync(releasePath, 'utf8'));
    const conn = new Connection(rpc, 'confirmed');
    const vaultKey = new PublicKey(args[1]);
    const programId = new PublicKey(release.program_id);

    const vaultAcc = await conn.getAccountInfo(vaultKey);
    if (!vaultAcc) {
      out('ERROR', [`vault ${args[1]} does not exist on this network`], []);
      return 1;
    }
    const progAcc = await conn.getAccountInfo(programId);
    if (!progAcc || !progAcc.executable) {
      out('ERROR', [`program ${release.program_id} is not deployed on this network`], []);
      return 1;
    }
    // The program account points at its ProgramData account (4-byte enum tag, then the address).
    const dataKey = new PublicKey(progAcc.data.slice(4, 36));
    const dataAcc = await conn.getAccountInfo(dataKey);
    if (!dataAcc) {
      out('ERROR', ['program data account is missing'], []);
      return 1;
    }

    let vault = null;
    try {
      vault = decodeVault(vaultAcc.data);
    } catch {
      vault = null;
    }
    const elf = dataAcc.data.slice(PROGRAMDATA_HEADER);
    const programHash = createHash('sha256').update(elf.slice(0, trimmedLength(elf))).digest('hex');

    const res = evaluate(
      {
        vaultOwner: vaultAcc.owner.toBase58(),
        vault,
        upgradeAuthority: programDataAuthority(dataAcc.data),
        programHash,
      },
      release,
    );
    out(res.verdict, res.reasons, res.info, { vault: args[1], programHash, release_tag: release.release_tag });
    return res.verdict === 'LOCKED_AND_VERIFIED' ? 0 : 1;
  } catch (e) {
    out('ERROR', [(e as Error).message], []);
    return 1;
  }
}

process.exit(await main());
