# Threat Model: Leash for Solana

Leash limits how much a compromised or tricked agent can lose. It does not make the agent trustworthy, and it does not protect funds sent to an allowlisted recipient who turns hostile.

## 1. Assets

| Asset | Where |
|---|---|
| Vault funds | Vault PDA and its token account |
| Policy | VaultConfig: caps, allowlist, agent, guardian, timelock |
| Ownership | The owner NFT |
| Trust in the verdict | `release.json`, the verifier, the program hash |

## 2. Actors

| Actor | Can |
|---|---|
| Compromised or tricked agent | Sign `spend` with any arguments, as often as it likes |
| Attacker holding the agent key | Same as above |
| Attacker holding the guardian key | Pause, cancel |
| Attacker holding the owner NFT | Everything the owner can, subject to the timelock |
| Malicious program upgrader | Replace the program, if upgrade authority is not burned |
| Hostile recipient on the allowlist | Receive funds within the caps |
| Compromised watcher or bot host | Read chain data, send false alerts |

## 3. Threats and mitigations

| # | Threat | Mitigation | Residual risk |
|---|---|---|---|
| T1 | Agent sends all funds to an attacker | Allowlist rejects unknown recipients | None for non-allowlisted addresses |
| T2 | Agent sends a large amount to an allowlisted address | Per-tx cap and period cap | Up to the period cap per window |
| T3 | Agent splits a drain across many small spends | Rolling 24-bucket period cap | Up to the period cap per window |
| T4 | Agent bursts spends across a window boundary | Rolling window, not a fixed reset | About one bucket of slack |
| T5 | Stolen agent key used from another host | Same caps apply to any signer of the agent key; owner can revoke at once | Losses up to the cap until revoked |
| T6 | Agent key drained of SOL for fees by spam | Agent key holds only fee money; vault funds untouched | Fee balance |
| T7 | Attacker with owner NFT raises caps and withdraws | Timelock; alerts on `Proposed`; guardian can cancel | Lost if no one acts during the timelock |
| T8 | Owner sells the NFT with a queued withdraw | Action void after the NFT changes hands | None |
| T9 | Guardian key stolen | Guardian can only pause and cancel | Denial of service until owner acts |
| T10 | Program upgraded to a malicious version | Burn upgrade authority or use a multisig; verifier reports `UPGRADEABLE` otherwise | Real until authority is burned |
| T11 | Fake program at a lookalike address | Verifier checks program ID and hash against `release.json` | User must verify the right vault |
| T12 | Arithmetic overflow in caps or window | Checked arithmetic; tests at u64 limits | Low |
| T13 | Clock skew moves buckets | 60-second minimum bucket; skew is seconds | Small |
| T14 | Account substitution (wrong vault, wrong token account, wrong NFT account) | Anchor constraints on seeds, owners and mints; tests with substituted accounts | Low after audit |
| T15 | Recipient is a PDA or program that re-enters | No state change after the transfer; transfer is the last step before the event | Low |
| T16 | Watcher sends false "all good" or misses a rejection | Watcher is advisory; chain is the source of truth; `leash verify` reads chain directly | Missed alerts |
| T17 | Prompt injection tricks the agent | Program enforces policy whatever the agent was told | Within caps, to allowlisted recipients |
| T18 | Supply chain: malicious SDK or CLI update | Pin versions; reproducible program build; SDK holds only the agent key | SDK compromise = agent key compromise (T5) |

## 4. Out of scope

- Safety of the agent's other actions (files, email, non-Leash wallets).
- A malicious allowlisted recipient.
- Loss of the owner NFT through the owner's own wallet being compromised, beyond the timelock window.
- Solana validator or runtime bugs.

## 5. Before mainnet

1. Independent audit of the program.
2. Upgrade authority burned, or held by a published multisig.
3. Every threat above has a test or a written reason why not.
4. A public disclosure policy and a contact for security reports.
