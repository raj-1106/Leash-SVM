# Functional Requirements: Leash for Solana, version 1

## 1. Purpose

An AI agent that pays for things needs a key. That key can be stolen, or the agent can be tricked into using it. Leash keeps the agent's funds in a vault that only a program can move, and the program pays out only within limits the owner set.

## 2. Users

| User | Goal |
|---|---|
| Agent owner (primary) | Give an agent a budget without risking the whole wallet. See what it did. Stop it fast. |
| Agent (software) | Pay allowlisted recipients. Know why a payment was refused. |
| Guardian (optional) | Stop the agent in an emergency, nothing more. |
| Verifier (anyone: judge, auditor, counterparty) | Check that a vault is what it claims to be. |

## 3. Scope

**In version 1:** the on-chain program, a setup CLI, a TypeScript agent SDK, a verifier CLI, a read-only watcher with a Telegram bot. Devnet only.

**Not in version 1:** see section 7.

## 4. Functional requirements

Priority: **Must** = version 1 cannot ship without it. **Should** = ships if time allows. **Later** = waits for user demand.
Basis: **NEAR** = proven in Leash v0.1.0. **Assumed** = to be confirmed in interviews.

### 4.1 Vault creation

| ID | Requirement | Priority | Basis |
|---|---|---|---|
| FR-1 | A vault is created in one transaction with its policy, agent key and owner NFT. No private key can move its funds directly. | Must | NEAR |
| FR-2 | The vault address is derived from the owner NFT mint, so one owner NFT maps to one vault. | Must | Assumed |
| FR-3 | Creation fails if any cap is zero, the period is shorter than 24 minutes, the allowlist is empty, or the timelock is shorter than the minimum. | Must | NEAR |

**Acceptance:** after `initialize_vault`, the vault holds the deposit, its config matches the input, and no signer other than the program can transfer from it.

### 4.2 Spending

| ID | Requirement | Priority | Basis |
|---|---|---|---|
| FR-4 | The agent key can call `spend` and no other instruction. | Must | NEAR |
| FR-5 | `spend` rejects an amount of zero or above the per-transaction cap. | Must | NEAR |
| FR-6 | `spend` rejects a recipient not on the allowlist. | Must | NEAR |
| FR-7 | `spend` rejects a spend that would take the rolling window total over the period cap. The window is 24 buckets. | Must | NEAR |
| FR-8 | `spend` rejects a spend that would drop the vault below its rent-exempt floor. | Must | NEAR |
| FR-9 | `spend` rejects every spend while the vault is paused. | Must | NEAR |
| FR-10 | A memo of up to 256 bytes is recorded with each spend. | Must | NEAR |
| FR-11 | The vault can hold and spend one SPL token (USDC) as well as SOL. | Should | Assumed |

**Acceptance:** each rejection leaves balances and window state unchanged and returns its specific error code.

### 4.3 Owner and guardian control

| ID | Requirement | Priority | Basis |
|---|---|---|---|
| FR-12 | The holder of the owner NFT can, at once: pause, lower either cap, remove an allowlisted recipient, revoke the agent key. | Must | NEAR |
| FR-13 | Unpause, raising a cap, adding a recipient, setting a new agent key and withdrawing take effect only after a timelock. | Must | NEAR |
| FR-14 | Only one action can be queued at a time. The owner or guardian can cancel it. | Must | NEAR |
| FR-15 | A queued action is void if the owner NFT has changed hands since it was proposed. | Must | NEAR |
| FR-16 | An optional guardian key can pause and cancel, and nothing else. | Must | NEAR |

**Acceptance:** each owner action works when signed by the NFT holder and fails for every other signer; `execute` fails before the timelock ends and after an NFT transfer.

### 4.4 Visibility

| ID | Requirement | Priority | Basis |
|---|---|---|---|
| FR-17 | Every spend, rejection, pause, policy change and queued action emits an event with amount, recipient and reason. | Must | Assumed |
| FR-18 | A history view lists every spend and rejection with its memo. | Should | Assumed |
| FR-19 | A web inspector shows the verdict, the keys and the spend meter for any vault. | Should | NEAR |

Note on FR-17: a rejected Solana transaction leaves no event, because the whole transaction reverts. Rejections are therefore observed by the watcher from failed transactions, not from program events. See ARCHITECTURE.md.

### 4.5 Verification

| ID | Requirement | Priority | Basis |
|---|---|---|---|
| FR-20 | `leash verify <vault>` returns one verdict from: program upgrade authority, vault ownership, agent key scope, code hash against the published release. | Must | NEAR |
| FR-21 | The verifier signs nothing and needs no keys. | Must | NEAR |
| FR-22 | `--json` output for scripts and CI. | Should | Assumed |

Verdicts:

| Verdict | Meaning |
|---|---|
| `LOCKED_AND_VERIFIED` | Program matches the published release, upgrade authority is burned or a known multisig, vault config is valid |
| `CODE_UNVERIFIED` | Vault config is valid, but the program hash does not match a published release |
| `UPGRADEABLE` | Program upgrade authority is a single key |
| `INVALID` | Vault config fails a check (for example no agent key, empty allowlist) |
| `ERROR` | The vault could not be read |

### 4.6 Developer tools

| ID | Requirement | Priority | Basis |
|---|---|---|---|
| FR-23 | The setup CLI creates, funds and verifies a vault from a short config file in one command. | Must | Assumed |
| FR-24 | The SDK exposes `spend(amount, recipient, memo)` and returns typed errors: `OVER_TX_CAP`, `OVER_PERIOD_CAP`, `NOT_ALLOWLISTED`, `PAUSED`, `BELOW_FLOOR`. | Must | Assumed |
| FR-25 | The SDK reports remaining budget in the current window. | Should | Assumed |

### 4.7 Alerts

| ID | Requirement | Priority | Basis |
|---|---|---|---|
| FR-26 | The Telegram bot sends an alert on each rejected spend, on pause, and when the window reaches 80% of the period cap. | Must | Assumed |
| FR-27 | `/status` returns the verdict and the window total. | Must | Assumed |
| FR-28 | The bot holds no owner, agent or guardian key. | Must | Assumed |

## 5. Later (not version 1)

| ID | Requirement |
|---|---|
| FR-L1 | Spends above a threshold wait for owner approval |
| FR-L2 | Per-recipient caps |
| FR-L3 | Agent key expiry date |
| FR-L4 | Several SPL tokens per vault |
| FR-L5 | Allowlist of programs for x402-style payments |

## 6. Non-functional requirements

| ID | Requirement |
|---|---|
| NFR-1 | Program upgrade authority is burned or a multisig before any mainnet funds. |
| NFR-2 | Release builds are reproducible with `solana-verify` in a pinned image; the hash is published. |
| NFR-3 | Audit before mainnet. Until then every page says "tested, not audited, devnet only". |
| NFR-4 | Test suite covers every FR in sections 4.1 to 4.3 and the attack scenarios in TEST_PLAN.md. |
| NFR-5 | `spend` fits one transaction and its compute use is measured and published. |
| NFR-6 | A new user reaches a verified vault in under 10 minutes. |
| NFR-7 | No secrets in the repository. Keys live in gitignored files or environment variables. |
| NFR-8 | Watcher and bot are read-only; compromising them cannot move funds. |

## 7. Out of scope for version 1

- EVM port, cross-chain spending, NEAR Intents
- Plain-English rule compiler, general policy engine, non-crypto rails
- Team accounts, billing, multi-agent dashboards
- Mainnet deployment (waits for the audit)
- Anything no interviewed builder asked for

## 8. Assumptions to confirm

Every row marked "Assumed" above, plus the questions in OPEN_QUESTIONS.md.
