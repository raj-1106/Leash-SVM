# Leash for Solana: planning documents

Leash for Solana is a program-owned vault that lets an AI agent spend within limits the program enforces, and that anyone can verify in one command. It ports the design proven on NEAR (Leash v0.1.0, testnet) to Solana.

**Status:** planning. Nothing here is built or tested on Solana yet. Items marked "assumed" must be confirmed in user interviews before the build starts.

## Documents

| Document | What it answers |
|---|---|
| [FRD.md](FRD.md) | What version 1 must do, with acceptance criteria |
| [ARCHITECTURE.md](ARCHITECTURE.md) | The parts, how they connect, the main flows |
| [PROGRAM_SPEC.md](PROGRAM_SPEC.md) | On-chain accounts, instructions, errors, events, the spend window |
| [THREAT_MODEL.md](THREAT_MODEL.md) | What can go wrong, what stops it, what is left |
| [TEST_PLAN.md](TEST_PLAN.md) | How each requirement is proven |
| [RELEASE.md](RELEASE.md) | How a release is built, deployed and verified |
| [ROADMAP.md](ROADMAP.md) | Build order, what "done" means for each milestone |
| [USER_INTERVIEWS.md](USER_INTERVIEWS.md) | Questions for builders, notes template, decision rule |
| [OPEN_QUESTIONS.md](OPEN_QUESTIONS.md) | Decisions still open, and the decision log |

## Read order

1. USER_INTERVIEWS.md, before anything is built.
2. FRD.md and OPEN_QUESTIONS.md, revised from the interviews.
3. ARCHITECTURE.md and PROGRAM_SPEC.md, before writing the program.
4. THREAT_MODEL.md and TEST_PLAN.md, alongside the build.
5. RELEASE.md, before the first devnet deploy.

## Success test for version 1

Five builders who are not friends each protect an agent in under 10 minutes, and at least three still run it a month later.
