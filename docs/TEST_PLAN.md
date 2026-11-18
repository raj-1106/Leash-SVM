# Test Plan: Leash for Solana

Every Must requirement in FRD.md and every invariant in PROGRAM_SPEC.md has at least one test. A release is blocked if any test fails.

## 1. Levels

| Level | Tool | Runs on | Covers |
|---|---|---|---|
| Unit | `cargo test` | Host | Window math, cap checks, allowlist, timelock math |
| Integration | Anchor tests on a local validator (or Bankrun / LiteSVM) | Local | Every instruction, every error, every invariant |
| Attack scenarios | Integration harness | Local | Section 3 below |
| Mutation | `cargo-mutants` | Host | Tests catch deliberate bugs in the guards |
| SDK and CLI | Node test runner | Local validator | Typed errors, setup flow, verifier verdicts |
| Devnet acceptance | Scripts | Devnet | Section 5 below |

## 2. Requirement coverage

| Requirement | Test |
|---|---|
| FR-1, FR-2 | Create vault; config matches; vault address is the PDA of the owner mint |
| FR-3 | Each invalid config is rejected with `InvalidConfig` |
| FR-4 | Every non-`spend` instruction signed by the agent fails |
| FR-5 | Zero amount; amount = cap succeeds; amount = cap + 1 fails |
| FR-6 | Non-allowlisted recipient fails; allowlisted succeeds |
| FR-7 | Spends up to the cap succeed; one more fails; after the window rolls, spending works again |
| FR-8 | Spend that crosses the rent floor fails |
| FR-9 | Pause, then spend fails; unpause after timelock, spend succeeds |
| FR-10 | 256-byte memo succeeds; 257 fails |
| FR-12 | Each instant owner action works for the NFT holder and fails for anyone else |
| FR-13 | `execute` before the timelock fails; after succeeds |
| FR-14 | Second `propose` fails with `PendingExists`; `cancel` by owner and by guardian |
| FR-15 | Transfer the NFT, then `execute` fails with `OwnerChanged` |
| FR-16 | Guardian can pause and cancel; every other instruction fails |
| FR-20 | Verifier returns each verdict for a vault built to produce it |
| FR-24 | SDK maps each program error to its typed error |
| FR-26 | Watcher fires an alert for a failed `spend` on a local validator |

## 3. Attack scenarios

Each runs as a script and prints the expected and actual outcome.

| # | Scenario | Expected |
|---|---|---|
| A1 | Agent spends within caps to an allowlisted recipient | Succeeds |
| A2 | Agent spends over the per-tx cap | `OverTxCap` |
| A3 | Agent spends to a non-allowlisted address | `NotAllowlisted` |
| A4 | Agent splits spends to exceed the period cap | Last spend `OverPeriodCap` |
| A5 | Agent bursts at a window boundary | Total within one window stays ≤ period cap |
| A6 | Prompt injection: invoice tells the agent to pay an attacker 5x the cap | `OverTxCap`, then `NotAllowlisted` on retry |
| A7 | Stolen agent key spends from a new host, owner revokes | Spends before revoke within caps; after revoke `NotAgent` |
| A8 | Owner NFT stolen, attacker proposes withdraw, guardian cancels | Withdraw never executes |
| A9 | Owner proposes withdraw, sells NFT | `execute` fails `OwnerChanged` |
| A10 | Substituted accounts: wrong vault, wrong token account, wrong NFT account | Each rejected |

A6 is a scripted agent, not a real model. A later version runs the same scenario with a real LLM agent; label it clearly as a simulation until then.

## 4. Mutation testing

Mutate each guard in `spend` and each check in owner actions (flip a comparison, remove a check). Every mutant must be caught by at least one test. Target: all guard mutants caught, as on NEAR (14 of 14).

## 5. Devnet acceptance (per release)

1. Program deployed from the release build; hash matches `release.json`.
2. `leash verify` on a fresh vault returns `LOCKED_AND_VERIFIED` (or `UPGRADEABLE` before authority is burned, stated in the release notes).
3. A1, A2, A3 and A6 run against devnet and print transaction links.
4. Watcher posts the A2 and A3 rejections to a test Telegram chat.

## 6. Measurements to publish

- Compute units used by `spend` (SOL and token paths).
- Fee per `spend` on devnet.
- Time for a new user from `leash init` to a verified vault.
