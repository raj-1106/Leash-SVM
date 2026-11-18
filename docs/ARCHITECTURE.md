# Architecture: Leash for Solana

Only the on-chain program can move funds. Every other part either reads the chain or signs as a key the program limits.

## 1. Overview

```
   OWNER (holds owner NFT)                          GUARDIAN (optional key)
     | pause / tighten / revoke agent  (instant)      | pause / cancel only
     | propose -> timelock -> execute                 |
     |   (unpause, loosen, add recipient,             |
     |    set agent key, withdraw)                    |
     v                                                v
+------------------------------------------------------------------------+
|                  LEASH PROGRAM  (Anchor, Rust, on-chain)               |
|                                                                        |
|  spend guards, in order:                                               |
|   1 not paused        2 signer = agent key     3 0 < amount <= tx cap  |
|   4 recipient on allowlist   5 window + amount <= period cap           |
|   6 balance after spend >= rent floor                                  |
|                                                                        |
|  +------------------------------+   +-------------------------------+  |
|  | VAULT CONFIG (PDA)           |   | VAULT FUNDS                   |  |
|  | policy, 24 buckets, pending  |   | SOL in the vault PDA          |  |
|  | action, agent + guardian key |   | + one PDA-owned token account |  |
|  +------------------------------+   +-------------------------------+  |
+------------------------------------------------------------------------+
     ^ spend only            | transfer                    | events + tx logs
     |                       v                             v
 AI AGENT + SDK        ALLOWLISTED RECIPIENT         WATCHER -> TELEGRAM BOT
 (agent key,                                         (alerts, /status,
  typed errors)                                       holds no keys)

 SETUP CLI  --initialize_vault-->  program
 VERIFIER / INSPECTOR  --read only-->  chain   (one verdict, signs nothing)
```

## 2. Components

| Component | Tech | Does | Must never |
|---|---|---|---|
| Leash program | Anchor, Rust | Owns vaults, enforces spend rules, applies owner and guardian actions | Move funds outside `spend` and a timelocked `withdraw` |
| Vault config (PDA) | Account owned by the program | Holds policy and window state | Be writable by anything but the program |
| Vault funds | Lamports in the vault PDA; a token account whose authority is the PDA | Hold the agent's budget | Have a private key |
| Owner NFT | Metaplex NFT, supply 1 | Whoever holds it is the owner | Bypass the timelock |
| Agent key | Ed25519 keypair held by the agent | Signs `spend` | Sign any other Leash instruction; hold more SOL than fees need |
| Guardian key | Ed25519 keypair | Pause, cancel | Unpause, loosen, withdraw |
| Setup CLI | TypeScript | Mints the owner NFT, creates and funds the vault, runs the verifier | Store the owner's key |
| Agent SDK | TypeScript | Builds and sends `spend`, maps errors to types, reports remaining budget | Retry a rejected spend with a changed amount on its own |
| Verifier | TypeScript CLI | Reads the chain and returns one verdict | Sign or send anything |
| Watcher | TypeScript service | Subscribes to program logs and the vault's transactions, detects spends and rejections | Hold any key |
| Telegram bot | TypeScript | Sends alerts, answers `/status` | Hold any key |
| Web inspector (Should) | Static site, strict CSP | Shows verdict, keys, spend meter | Sign anything |

## 3. Trust boundaries

| Boundary | Trusted side | Untrusted side |
|---|---|---|
| Program | Program code at the verified hash | Every caller, every argument |
| Agent | Nothing | The agent's reasoning, inputs, and its key |
| Owner | NFT holder's signature | The owner's other software |
| Off-chain tools | Chain state they read | Their own host (assume it can be compromised; they hold no keys) |

## 4. Main flows

### 4.1 Setup

1. Owner runs `leash init --config vault.toml`.
2. CLI mints the owner NFT to the owner's wallet.
3. CLI sends `initialize_vault` with caps, period, allowlist, agent public key, optional guardian, timelock.
4. CLI deposits the budget into the vault.
5. CLI runs `leash verify` and prints the verdict.

The agent keypair is generated on the agent's host. Only its public key goes to the CLI.

### 4.2 Spend

1. Agent calls `sdk.spend(amount, recipient, memo)`.
2. SDK sends `spend` signed by the agent key.
3. Program runs guards 1 to 6 in order. Any failure aborts the transaction.
4. On success: transfer, record the amount in the current bucket, emit `Spent`.
5. SDK returns success or a typed error.
6. Watcher sees the transaction. On failure, it sends a Telegram alert with the reason.

### 4.3 Owner tightens (instant)

1. Owner signs `tighten` (or `pause`, `revoke_agent`) with the wallet holding the NFT.
2. Program checks the signer holds the owner NFT, applies the change, emits an event.

### 4.4 Owner loosens (timelocked)

1. Owner signs `propose(action)`. Program stores it with the current time and the NFT holder.
2. Watcher alerts: "Action queued, executable at T".
3. After the timelock, owner signs `execute`. Program checks the time, checks the NFT holder is unchanged, applies it.
4. Owner or guardian can `cancel` at any time before `execute`.

### 4.5 Verify

1. Anyone runs `leash verify <vault>`.
2. Verifier reads: program account and its upgrade authority, program data hash, vault config, owner NFT holder.
3. Verifier compares the program hash to `release.json` of the tagged release.
4. Verifier returns one verdict (FRD 4.5).

## 5. Rejections and observability

A Solana transaction that fails reverts entirely, so the program cannot emit an event for a rejected spend. The watcher reads failed transactions that reference the vault and parses the program's error code from the transaction result. This is how rejections reach alerts and history.

## 6. Repository layout (planned)

```
leash-svm/
  programs/leash/         Anchor program
  sdk/                    TypeScript agent SDK
  cli/                    setup CLI and verifier
  watcher/                watcher and Telegram bot
  web/                    inspector (Should)
  tests/                  local-validator integration tests, attack scenarios
  scripts/                reproducible build, release
  docs/                   these documents
  release.json            published program hash per release
```

## 7. What carries over from NEAR Leash

| NEAR | Solana | Note |
|---|---|---|
| Account born with no full-access key | Vault PDA with no private key | Native on Solana |
| Function-call key limited to `spend` | Agent key checked by the program | Enforced in code, not by the runtime |
| NEP-171 owner NFT | Metaplex NFT | Same model |
| 24-bucket ring buffer | Same, in the vault config | Same math |
| Private rollback callback | Not needed | Solana transactions are atomic |
| `cargo near` reproducible build | `solana-verify` | Same release order |
| Code hash check | Program data hash + upgrade authority check | Upgrade authority is a new, critical check |
