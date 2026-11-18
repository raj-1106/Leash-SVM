# Roadmap: Leash for Solana

Estimates are for one person and untested. Milestone 0 decides whether the rest happens.

| # | Milestone | Done when | Estimate |
|---|---|---|---|
| 0 | Interviews and spec | Five builders interviewed; every "Assumed" row in FRD.md confirmed or cut; OPEN_QUESTIONS.md decided | 1 week |
| 1 | Program core | Vault, `spend`, guards, window, events. FR-1 to FR-10 pass on a local validator | 1.5 weeks |
| 2 | Owner, guardian, timelock | FR-12 to FR-16 pass; attack scenarios A1 to A10 pass; mutation run catches every guard mutant | 1 week |
| 3 | Verifier and first devnet release | RELEASE.md followed end to end; `leash verify` returns the expected verdict on devnet | 1 week |
| 4 | Setup CLI and SDK | A new user reaches a verified vault in under 10 minutes; SDK returns typed errors | 1 week |
| 5 | Watcher and Telegram bot | A real rejected spend on devnet reaches Telegram | 3 to 4 days |
| 6 | First users | Three builders run it on devnet and still use it two weeks later | Ongoing |
| 7 | Audit and mainnet | Audit done, findings fixed, upgrade authority burned or multisig, mainnet release | Depends on funding |

## Funding path

| Step | Source | When |
|---|---|---|
| 1 | NEAR hackathon result as credential | 18 Nov 2026 |
| 2 | Solana ecosystem grant (check current programs) | After milestone 3 |
| 3 | Colosseum hackathon entry | Next round after milestone 4 |
| 4 | Audit funded by grant | Before milestone 7 |
| 5 | Angels / pre-seed | Only with users and a paid pilot |

## Not on the roadmap

EVM port, approval queue, per-recipient caps, key expiry. Each goes on only when a user asks for it.
