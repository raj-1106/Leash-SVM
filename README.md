# Leash for Solana

A program-owned vault that lets an AI agent spend within limits the program enforces, and that anyone can verify in one command.

An agent that holds a wallet key can drain the wallet. Leash removes that risk: the funds sit in a vault PDA with no private key, and the agent holds a separate key that can only call `spend`. The on-chain program checks every spend against rules the owner set. A compromised or misbehaving agent can lose at most what the rules allow.

This is a port of Leash v0.1.0 from NEAR (testnet) to Solana.

**Status:** v0.1.0 on devnet. The program, a read-only verifier CLI and a web dashboard exist. The SDK, watcher and Telegram bot described in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) are not built yet. The program is unaudited. Do not put funds you cannot lose into it.

## How it works

| Role | Holds | Can do |
|---|---|---|
| Owner | The owner NFT (supply 1) | Pause, tighten caps, revoke the agent and remove recipients instantly. Loosen anything only through a timelock. |
| Agent | The agent key | Call `spend` only. |
| Guardian (optional) | A guardian key | Pause and cancel queued actions. Cannot unpause, loosen or withdraw. |

Every `spend` runs these guards in order, and any failure reverts the whole transaction:

1. Vault is not paused
2. Signer is the agent key
3. `0 < amount <= per-tx cap`
4. Recipient is on the allowlist
5. Amount plus the rolling-window total is within the period cap
6. Balance after the spend stays above the rent floor

The rolling window uses 24 time buckets in the vault account. Tightening is instant. Loosening (raise caps, unpause, add recipient, set agent, withdraw) is proposed, waits out the timelock, then executes. Owner or guardian can cancel while it is queued.

## Instructions

`initialize_vault`, `deposit`, `spend`, `pause`, `tighten`, `remove_recipient`, `revoke_agent`, `propose`, `execute`, `cancel`

Full account layouts, errors and events are in [docs/PROGRAM_SPEC.md](docs/PROGRAM_SPEC.md).

## Repository layout

```
programs/leash/   Anchor program (Rust) and its tests
cli/              leash verify: read-only verifier (TypeScript)
web/              dashboard: vault state, owner controls, attack demo (Vite + TypeScript)
docs/             requirements, architecture, spec, threat model, test plan, release process
release.json     published program hash and deploy details for the current release
```

The `app/` directory is empty.

## Requirements

- Rust 1.89.0 (pinned in `rust-toolchain.toml`)
- Anchor and the Solana CLI, for building and deploying the program
- Node.js 20+ for `cli/` and `web/`
- Docker and `solana-verify`, only for reproducible release builds

## Build and test the program

```
cargo test
```

`Anchor.toml` points the `test` script at `cargo test` and skips the local validator.

## Verify a vault

`leash verify` reads the chain and returns one verdict. It signs nothing. It compares the deployed program hash and upgrade authority with `release.json`, then checks the vault config.

```
cd cli
npm install
npm run build
node dist/src/cli.js verify <vault-address> [--rpc <url>] [--release <path>] [--json]
```

The RPC defaults to devnet. `npm test` runs the CLI tests.

## Web dashboard

```
cd web
npm install
npm run dev       # http://localhost:5173/?rpc=<url>&mint=<owner mint>
npm run build
```

Enter an RPC URL (default `http://127.0.0.1:8899`) and the owner NFT mint. The vault is derived as the PDA with seeds `["vault", mint]`.

- **Vault state:** paused or active, balance, caps, spend meter, timelock, agent, guardian, allowlist, queued action.
- **Owner controls:** Pause and Tighten caps are instant. Propose raise-caps, Propose unpause, Execute and Cancel go through the timelock. It uses an injected Phantom-style wallet.
- **Attack demo:** runs spend attempts as the agent key with `simulateTransaction`, so nothing is signed or sent. Each row shows the program error that blocked it, or "NOT BLOCKED" if a guard fails.

Limits: the instruction encodings are not yet tested against the live program, and add-recipient, set-agent and withdraw are not exposed in the UI. Try it on a local vault first.

## Release

The current release is `v0.1.0` on devnet, program `kyj7w2pZ17uYoBjDcVuezdzdUx5sjXCAcqn9VXSkw91`. The upgrade authority is still a developer key, so the verifier reports the program as upgradeable. Steps for building, deploying and verifying a release are in [docs/RELEASE.md](docs/RELEASE.md). Do not rewrite history after tagging, because that breaks the hash match.

## Documentation

| Document | What it answers |
|---|---|
| [docs/FRD.md](docs/FRD.md) | What version 1 must do |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Parts, trust boundaries, main flows |
| [docs/PROGRAM_SPEC.md](docs/PROGRAM_SPEC.md) | Accounts, instructions, errors, spend window |
| [docs/THREAT_MODEL.md](docs/THREAT_MODEL.md) | What can go wrong and what stops it |
| [docs/TEST_PLAN.md](docs/TEST_PLAN.md) | How each requirement is proven |
| [docs/RELEASE.md](docs/RELEASE.md) | Build, deploy and verify a release |
| [docs/ROADMAP.md](docs/ROADMAP.md) | Build order and milestones |
| [docs/OPEN_QUESTIONS.md](docs/OPEN_QUESTIONS.md) | Open decisions and the decision log |
