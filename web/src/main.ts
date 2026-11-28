import { Buffer } from 'buffer';
(globalThis as any).Buffer = Buffer;

import { Connection, Keypair, PublicKey, Transaction, TransactionInstruction } from '@solana/web3.js';
import {
  Vault, decodeVault, vaultPda, windowTotal, formatSol, parseSol, formatDuration,
  pauseIx, tightenIx, proposeIx, executeIx, cancelIx, spendIx, PROGRAM_ID,
} from './vault';
import './style.css';

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

/** Build an element; children are text or nodes, never HTML. */
function h(tag: string, attrs: Record<string, string> = {}, ...kids: (string | Node)[]): HTMLElement {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  e.append(...kids);
  return e;
}
const row = (k: string, v: string | Node) => h('div', { class: 'row' }, h('dt', {}, k), h('dd', {}, v));
const short = (k: string) => `${k.slice(0, 4)}…${k.slice(-4)}`;
const key = (k: string | null) => (k ? h('code', { title: k }, k) : 'none');

interface Ctx { conn: Connection; vault: PublicKey; mint: PublicKey; data: Vault; now: number }
let ctx: Ctx | null = null;
const wallet: any = (window as any).solana ?? null;
let walletKey: PublicKey | null = null;

const setStatus = (msg: string, err = false) => {
  const s = $('status');
  s.textContent = msg;
  s.className = err ? 'error' : '';
};

async function load(): Promise<boolean> {
  setStatus('Loading…');
  try {
    const conn = new Connection($<HTMLInputElement>('rpc').value.trim(), 'confirmed');
    const mint = new PublicKey($<HTMLInputElement>('mint').value.trim());
    const vault = vaultPda(mint);
    const info = await conn.getAccountInfo(vault);
    if (!info) throw new Error(`No vault account at ${vault.toBase58()} (program ${PROGRAM_ID.toBase58()}) on this RPC.`);
    if (!info.owner.equals(PROGRAM_ID)) throw new Error('Account is not owned by the Leash program.');
    const data = decodeVault(info.data);
    ctx = { conn, vault, mint, data, now: Math.floor(Date.now() / 1000) };
    history.replaceState(null, '', `?rpc=${encodeURIComponent(conn.rpcEndpoint)}&mint=${mint.toBase58()}`);
    renderState(BigInt(info.lamports));
    renderOwner();
    for (const id of ['state', 'owner', 'attack']) $(id).hidden = false;
    $('attack-table').hidden = true;
    setStatus(`Loaded vault ${vault.toBase58()}`);
    return true;
  } catch (e) {
    ctx = null;
    for (const id of ['state', 'owner', 'attack']) $(id).hidden = true;
    setStatus(e instanceof Error ? e.message : String(e), true);
    return false;
  }
}

function renderState(balance: bigint) {
  const { data: v, now } = ctx!;
  const spent = windowTotal(v, now);
  const pct = v.periodCap > 0n ? Number((spent * 100n) / v.periodCap) : 0;
  const meter = h('meter', { min: '0', max: '100', value: String(Math.min(pct, 100)), 'aria-label': 'Period spend' });
  const dl = h('dl', {},
    row('Status', h('strong', { class: v.paused ? 'bad' : 'ok' }, v.paused ? 'PAUSED' : 'Active')),
    row('Balance', formatSol(balance)),
    row('Per-tx cap', formatSol(v.perTxCap)),
    row('Period cap', `${formatSol(v.periodCap)} per ${formatDuration(v.periodSecs)}`),
    row('Spent this window', h('span', {}, `${formatSol(spent)} (${pct}%) `, meter)),
    row('Timelock', `${formatDuration(v.timelockSecs)} on every loosening action`),
    row('Agent', key(v.agent)),
    row('Guardian', key(v.guardian)),
    row('Allowlist', v.allowlist.length
      ? h('ul', {}, ...v.allowlist.map((a) => h('li', {}, key(a))))
      : 'empty (the agent cannot spend)'),
    row('Queued action', pendingNode(v)),
  );
  $('state-body').replaceChildren(dl);
}

function describe(a: NonNullable<Vault['pending']>['action']): string {
  switch (a.kind) {
    case 'Unpause': return 'Unpause the vault';
    case 'RaiseCaps': return `Raise caps to ${formatSol(a.perTxCap)} per tx / ${formatSol(a.periodCap)} per period`;
    case 'AddRecipient': return `Add recipient ${short(a.recipient)}`;
    case 'SetAgent': return `Set agent to ${short(a.agent)}`;
    case 'Withdraw': return `Withdraw ${formatSol(a.amount)} to ${short(a.to)}`;
  }
}

const readyAt = (v: Vault) => v.pending!.proposedAt + v.timelockSecs;

function pendingNode(v: Vault): string | Node {
  if (!v.pending) return 'none';
  const wait = readyAt(v) - Math.floor(Date.now() / 1000);
  return h('span', {}, describe(v.pending.action), ' — ',
    wait > 0 ? `executable in ${formatDuration(wait)} (${new Date(readyAt(v) * 1000).toLocaleString()})` : 'timelock ended, ready to execute');
}

// ---- owner controls ----

async function ownerToken(): Promise<PublicKey | null> {
  if (!walletKey) return null;
  const r = await ctx!.conn.getTokenAccountsByOwner(walletKey, { mint: ctx!.mint });
  for (const { pubkey } of r.value) {
    const b = await ctx!.conn.getTokenAccountBalance(pubkey);
    if (b.value.amount === '1') return pubkey;
  }
  return null;
}

function errText(e: unknown): string {
  const logs: string[] | undefined = (e as any)?.logs ?? (e as any)?.transactionLogs;
  const hit = logs?.map((l) => /Error Message: (.*)$/.exec(l)?.[1]).find(Boolean);
  return hit ?? (e instanceof Error ? e.message : String(e));
}

async function send(label: string, build: (token: PublicKey | null) => Promise<TransactionInstruction>) {
  try {
    if (!wallet || !walletKey) throw new Error('Connect a wallet first.');
    setStatus(`${label}: preparing…`);
    const tx = new Transaction().add(await build(await ownerToken()));
    tx.feePayer = walletKey;
    tx.recentBlockhash = (await ctx!.conn.getLatestBlockhash()).blockhash;
    setStatus(`${label}: confirm in your wallet…`);
    const signed = await wallet.signTransaction(tx);
    setStatus(`${label}: submitted, confirming…`);
    const sig = await ctx!.conn.sendRawTransaction(signed.serialize());
    const res = await ctx!.conn.confirmTransaction(sig, 'confirmed');
    if (res.value.err) throw new Error(JSON.stringify(res.value.err));
    if (await load()) setStatus(`${label}: done (${short(sig)})`);
  } catch (e) {
    setStatus(`${label} failed: ${errText(e)}`, true);
  }
}

function btn(text: string, on: () => void, disabled = false, hint = ''): HTMLButtonElement {
  const b = h('button', { type: 'button' }, text) as HTMLButtonElement;
  b.disabled = disabled;
  if (hint) b.title = hint;
  b.onclick = on;
  return b;
}

const need = (t: PublicKey | null): PublicKey => {
  if (!t) throw new Error('Connected wallet does not hold the owner NFT.');
  return t;
};

function capsForm(kind: 'tighten' | 'raise'): HTMLElement {
  const v = ctx!.data;
  const f = h('form', { class: 'caps' }) as HTMLFormElement;
  const tx = h('input', { name: 'tx', inputmode: 'decimal', required: '' }) as HTMLInputElement;
  const pd = h('input', { name: 'pd', inputmode: 'decimal', required: '' }) as HTMLInputElement;
  tx.value = formatSol(v.perTxCap).replace(' SOL', '');
  pd.value = formatSol(v.periodCap).replace(' SOL', '');
  const submit = h('button', {}, kind === 'tighten' ? 'Tighten now' : 'Propose raise') as HTMLButtonElement;
  const msg = h('span', { class: 'hint' }, kind === 'tighten'
    ? 'Takes effect immediately. Both caps must be no higher than now, at least one lower.'
    : `Queued, then executable after the ${formatDuration(v.timelockSecs)} timelock. Cancel any time before.`);
  submit.disabled = kind === 'raise' && !!v.pending;
  if (submit.disabled) submit.title = 'An action is already queued';
  f.append(h('label', {}, 'Per-tx cap (SOL) ', tx), h('label', {}, 'Period cap (SOL) ', pd), submit, msg);
  f.onsubmit = (ev) => {
    ev.preventDefault();
    const a = parseSol(tx.value), b = parseSol(pd.value);
    if (a === null || b === null || a === 0n || a > b) return setStatus('Caps must be positive SOL amounts, per-tx no higher than period.', true);
    if (kind === 'tighten' && (a > v.perTxCap || b > v.periodCap || (a === v.perTxCap && b === v.periodCap)))
      return setStatus('Tighten needs both caps at or below current, at least one lower.', true);
    const ok = kind === 'tighten'
      ? confirm(`Lower caps to ${formatSol(a)} per tx / ${formatSol(b)} per period now?`)
      : confirm(`Queue a cap raise to ${formatSol(a)} / ${formatSol(b)}. It can be executed after ${formatDuration(v.timelockSecs)}.`);
    if (!ok) return;
    if (kind === 'tighten') send('Tighten', async (t) => tightenIx(walletKey!, ctx!.vault, need(t), a, b));
    else send('Propose raise', async (t) => proposeIx(walletKey!, ctx!.vault, need(t), { kind: 'RaiseCaps', perTxCap: a, periodCap: b }));
  };
  return f;
}

function renderOwner() {
  const v = ctx!.data;
  $('wallet-line').replaceChildren(
    walletKey ? `Wallet ${short(walletKey.toBase58())}` : 'No wallet connected. ',
    ...(walletKey ? [] : [btn('Connect wallet', connect, !wallet, wallet ? '' : 'No injected Solana wallet found')]),
  );
  const ready = !!v.pending && readyAt(v) <= Math.floor(Date.now() / 1000);
  $('owner-body').replaceChildren(
    h('div', { class: 'group' }, h('h3', {}, 'Instant (can only make the vault safer)'),
      btn('Pause vault', () => confirm('Pause the vault? The agent cannot spend until an unpause clears the timelock.') &&
        send('Pause', async (t) => pauseIx(walletKey!, ctx!.vault, t)), v.paused, v.paused ? 'Already paused' : ''),
      capsForm('tighten')),
    h('div', { class: 'group' }, h('h3', {}, `Loosening (timelock ${formatDuration(v.timelockSecs)})`),
      capsForm('raise'),
      btn('Propose unpause', () => confirm(`Queue an unpause. It can be executed after ${formatDuration(v.timelockSecs)}.`) &&
        send('Propose unpause', async (t) => proposeIx(walletKey!, ctx!.vault, need(t), { kind: 'Unpause' })), !v.paused || !!v.pending,
        !v.paused ? 'Vault is not paused' : v.pending ? 'An action is already queued' : '')),
    h('div', { class: 'group' }, h('h3', {}, 'Queued action'), pendingNode(v),
      h('div', {},
        btn('Execute', () => send('Execute', async (t) => executeIx(walletKey!, ctx!.vault, need(t))), !ready, 'Disabled until the timelock ends'),
        btn('Cancel', () => send('Cancel', async (t) => cancelIx(walletKey!, ctx!.vault, t)), !v.pending))),
    h('p', { class: 'note' }, 'Execute supports Unpause and RaiseCaps only. Add recipient, set agent and withdraw are not exposed here.'),
  );
}

async function connect() {
  try {
    walletKey = new PublicKey((await wallet.connect()).publicKey.toString());
    renderOwner();
  } catch (e) {
    setStatus(`Wallet: ${errText(e)}`, true);
  }
}

// ---- attack demo ----

async function attack() {
  const { conn, vault, data: v } = ctx!;
  const tbody = $('attack-table').querySelector('tbody')!;
  tbody.replaceChildren();
  $('attack-table').hidden = false;
  if (!v.agent) return tbody.append(h('tr', {}, h('td', {}, 'No agent key set'), h('td', {}, 'Nothing to simulate.')));
  const agent = new PublicKey(v.agent);
  const allowed = v.allowlist[0] ? new PublicKey(v.allowlist[0]) : null;
  const stranger = Keypair.generate().publicKey;
  const cases: [string, PublicKey | null, bigint, string, boolean][] = [
    ['Spend 1 lamport to an allowlisted recipient (control)', allowed, 1n, 'passes if the vault is active', true],
    [`Spend ${formatSol(v.perTxCap + 1n)} (one lamport over the per-tx cap)`, allowed, v.perTxCap + 1n, 'OverTxCap', false],
    ['Spend 1 lamport to a recipient not on the allowlist', stranger, 1n, 'NotAllowlisted', false],
    [`Spend ${formatSol(v.periodCap)} in one go (the whole period cap)`, allowed, v.periodCap, 'OverTxCap or OverPeriodCap', false],
  ];
  for (const [label, to, amount, expect, isControl] of cases) {
    const result = h('td', {}, 'Simulating…');
    tbody.append(h('tr', {}, h('td', {}, label), result));
    if (!to) { result.textContent = 'Skipped: allowlist is empty.'; continue; }
    try {
      const tx = new Transaction().add(await spendIx(agent, vault, to, amount));
      tx.feePayer = agent;
      tx.recentBlockhash = (await conn.getLatestBlockhash()).blockhash;
      const sim = await conn.simulateTransaction(tx);
      const err = sim.value.err;
      const logs = sim.value.logs ?? [];
      const name = logs.map((l) => /Error Code: (\w+)/.exec(l)?.[1]).find(Boolean);
      const msg = logs.map((l) => /Error Message: (.*)$/.exec(l)?.[1]).find(Boolean);
      result.className = err ? (isControl ? 'bad' : 'ok') : (isControl ? 'ok' : 'bad');
      result.textContent = err
        ? `${isControl ? 'Rejected' : 'Blocked'}: ${name ?? JSON.stringify(err)}${msg ? ` — ${msg}` : ''}`
        : isControl ? 'Would succeed' : 'NOT BLOCKED';
      result.append(h('span', { class: 'hint' }, ` expected: ${expect}`));
    } catch (e) {
      result.className = 'bad';
      result.textContent = `Simulation error: ${errText(e)}`;
    }
  }
}

$('target').onsubmit = (e) => { e.preventDefault(); load(); };
$('run-attack').onclick = attack;
const q = new URLSearchParams(location.search);
if (q.get('rpc')) $<HTMLInputElement>('rpc').value = q.get('rpc')!;
if (q.get('mint')) { $<HTMLInputElement>('mint').value = q.get('mint')!; load(); }
