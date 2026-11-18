# Program Specification: Leash for Solana

Draft. Field sizes and limits are proposals, to be fixed once the program compiles and compute use is measured.

## 1. Accounts

### 1.1 VaultConfig (PDA)

Seeds: `["vault", owner_mint]`. Owned by the Leash program.

| Field | Type | Meaning |
|---|---|---|
| `owner_mint` | Pubkey | Mint of the owner NFT |
| `agent` | Option<Pubkey> | Agent key allowed to call `spend`; `None` after revoke |
| `guardian` | Option<Pubkey> | Optional guardian key |
| `token_mint` | Option<Pubkey> | SPL mint the vault spends (Should, FR-11); `None` = SOL only |
| `per_tx_cap` | u64 | Max per spend, in lamports or token base units |
| `period_cap` | u64 | Max total per rolling window |
| `period_secs` | u32 | Window length; at least 1,440 (24 buckets of 60 s) |
| `buckets` | [u64; 24] | Spend total per bucket |
| `bucket_epoch` | [i64; 24] | Bucket index each slot was last written in |
| `allowlist` | Vec<Pubkey> | Allowed recipients; max 16 (proposal) |
| `paused` | bool | Spends rejected while true |
| `timelock_secs` | u32 | Delay for loosening actions; at least 3,600 (proposal, matches NEAR) |
| `pending` | Option<Pending> | One queued action |
| `bump` | u8 | PDA bump |

### 1.2 Pending

| Field | Type |
|---|---|
| `action` | PendingAction (enum below) |
| `proposed_at` | i64 (unix seconds, from `Clock`) |
| `proposer` | Pubkey (owner NFT holder at proposal time) |

`PendingAction`: `Unpause` · `RaiseCaps { per_tx_cap, period_cap }` · `AddRecipient(Pubkey)` · `SetAgent(Pubkey)` · `Withdraw { amount, to: Pubkey }`

### 1.3 Vault funds

- SOL: lamports held by the VaultConfig PDA itself, above its rent-exempt minimum.
- Token (Should): an associated token account for `token_mint` whose authority is the VaultConfig PDA.

## 2. Instructions

| Instruction | Signer | Args | Delay |
|---|---|---|---|
| `initialize_vault` | Payer + owner NFT holder | caps, period, allowlist, agent, guardian, token_mint, timelock | None |
| `spend` | Agent | amount, recipient, memo | None |
| `pause` | Owner or guardian | none | None |
| `tighten` | Owner | new per_tx_cap, new period_cap (each ≤ current, at least one lower) | None |
| `remove_recipient` | Owner | recipient | None |
| `revoke_agent` | Owner | none | None |
| `propose` | Owner | PendingAction | Starts timelock |
| `execute` | Owner | none | After timelock |
| `cancel` | Owner or guardian | none | None |
| `deposit` | Anyone | amount | None |

"Owner" means: the signer owns a token account for `owner_mint` with balance 1. The instruction takes that token account and checks mint, owner and amount.

## 3. `spend` guard order

Cheapest checks first. Any failure returns its error and the transaction reverts.

| # | Check | Error |
|---|---|---|
| 1 | `!paused` | `Paused` |
| 2 | signer == `agent` (and `agent` is `Some`) | `NotAgent` |
| 3 | memo ≤ 256 bytes | `MemoTooLong` |
| 4 | 0 < amount ≤ `per_tx_cap` | `OverTxCap` (or `ZeroAmount`) |
| 5 | recipient ∈ `allowlist` | `NotAllowlisted` |
| 6 | window_total + amount ≤ `period_cap` | `OverPeriodCap` |
| 7 | balance − amount ≥ rent floor (SOL) / balance ≥ amount (token) | `BelowFloor` / `InsufficientFunds` |

Then: transfer (system transfer signed by PDA seeds, or token CPI), add amount to the current bucket, emit `Spent`.

## 4. Rolling window

- `bucket_secs = period_secs / 24`
- `now_epoch = clock.unix_timestamp / bucket_secs`
- `slot = now_epoch % 24`
- A bucket counts toward the window only if `bucket_epoch[i] > now_epoch - 24`.
- On spend: if `bucket_epoch[slot] != now_epoch`, reset `buckets[slot] = 0`, set `bucket_epoch[slot] = now_epoch`. Then add.
- `window_total = sum of counted buckets`.

Same math as NEAR v0.1.0. Uses `Clock::unix_timestamp`, which validators can skew by seconds; a 60-second minimum bucket keeps that small.

## 5. Errors

`Paused` · `NotAgent` · `NotOwner` · `NotOwnerOrGuardian` · `MemoTooLong` · `ZeroAmount` · `OverTxCap` · `NotAllowlisted` · `OverPeriodCap` · `BelowFloor` · `InsufficientFunds` · `NotTighter` · `PendingExists` · `NoPending` · `TimelockActive` · `OwnerChanged` · `AllowlistFull` · `InvalidConfig`

The SDK maps these to `OVER_TX_CAP`, `OVER_PERIOD_CAP`, `NOT_ALLOWLISTED`, `PAUSED`, `BELOW_FLOOR` and a generic `REJECTED` for the rest.

## 6. Events

| Event | Fields |
|---|---|
| `VaultCreated` | vault, owner_mint, agent, caps, period, timelock |
| `Spent` | vault, recipient, amount, window_total, memo |
| `Paused` | vault, by |
| `Tightened` | vault, per_tx_cap, period_cap |
| `RecipientRemoved` | vault, recipient |
| `AgentRevoked` | vault |
| `Proposed` | vault, action, executable_at |
| `Executed` | vault, action |
| `Cancelled` | vault, by |
| `Deposited` | vault, from, amount |

Rejected spends produce no event (the transaction reverts). The watcher reads them from failed transactions; see ARCHITECTURE.md section 5.

## 7. Invariants

1. Funds leave the vault only through `spend` (within caps, to the allowlist) or an executed `Withdraw`.
2. No instruction raises a cap, adds a recipient, sets an agent or withdraws without a completed timelock.
3. A queued action whose proposer no longer holds the owner NFT cannot execute.
4. The guardian can only make the vault safer (pause, cancel).
5. The window total never exceeds `period_cap`.
6. The vault never drops below its rent-exempt minimum.

Each invariant has at least one test in TEST_PLAN.md.

## 8. Limits (proposals)

| Limit | Value | Reason |
|---|---|---|
| Allowlist size | 16 | Keeps the account small and `spend` cheap |
| Memo | 256 bytes | Matches NEAR |
| Minimum period | 1,440 s | 24 buckets of 60 s |
| Minimum timelock | 3,600 s | Matches NEAR |
