# Open Questions and Decisions: Leash for Solana

## Open questions

| # | Question | Options | Decide by | Status |
|---|---|---|---|---|
| Q1 | Which asset in version 1? | SOL only · USDC only · both | Interviews | Open |
| Q2 | Owner model on Solana? | Metaplex NFT (planned) · plain wallet · Squads multisig | Interviews | Open |
| Q3 | Allowlist holds wallets, programs, or both? | Wallets (planned) · programs for x402-style payments · both | Interviews | Open |
| Q4 | Timelock length builders accept? | 1 hour minimum (NEAR) · other | Interviews | Open |
| Q5 | Is the name "Leash" free on Solana? | Search programs, tokens, projects | Before milestone 1 | Open |
| Q6 | One shared program for all vaults, or one deploy per user? | Shared (planned, simpler to verify) · per user (bug isolation) | Before milestone 1 | Open |
| Q7 | Test framework? | Anchor on local validator · Bankrun · LiteSVM | Before milestone 1 | Open |
| Q8 | Where does the watcher run, who pays for it? | User self-hosts · hosted service (possible revenue) | Before milestone 5 | Open |
| Q9 | Allowlist size limit? | 16 (proposal) · other | After compute measurement | Open |
| Q10 | What does a paying customer buy? | Hosted alerts · managed setup · audits and support | After milestone 6 | Open |

## Decisions log

Add a row each time a question is settled. Never delete a row; mark it superseded instead.

| Date | Decision | Reason | Supersedes |
|---|---|---|---|
| 2026-11-17 | Build on Solana first, NEAR stays the reference implementation | Wider agent-payments market; vault PDA fits the "no private key" design | none |
| 2026-11-17 | Version 1 is devnet only; mainnet waits for an audit | No real funds behind unaudited code | none |
| 2026-11-17 | Policy, guard order and window math copied from NEAR v0.1.0 | Proven by 80 tests and a testnet deploy | none |
