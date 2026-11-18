use anchor_lang::prelude::*;

use crate::state::PendingAction;

#[event]
pub struct VaultCreated {
    pub vault: Pubkey,
    pub owner_mint: Pubkey,
    pub agent: Pubkey,
    pub per_tx_cap: u64,
    pub period_cap: u64,
    pub period_secs: u32,
    pub timelock_secs: u32,
}

#[event]
pub struct Deposited {
    pub vault: Pubkey,
    pub from: Pubkey,
    pub amount: u64,
}

#[event]
pub struct Spent {
    pub vault: Pubkey,
    pub recipient: Pubkey,
    pub amount: u64,
    pub window_total: u64,
    pub memo: String,
}

#[event]
pub struct Paused {
    pub vault: Pubkey,
    pub by: Pubkey,
}

#[event]
pub struct Tightened {
    pub vault: Pubkey,
    pub per_tx_cap: u64,
    pub period_cap: u64,
}

#[event]
pub struct RecipientRemoved {
    pub vault: Pubkey,
    pub recipient: Pubkey,
}

#[event]
pub struct AgentRevoked {
    pub vault: Pubkey,
}

#[event]
pub struct Proposed {
    pub vault: Pubkey,
    pub action: PendingAction,
    pub executable_at: i64,
}

#[event]
pub struct Executed {
    pub vault: Pubkey,
    pub action: PendingAction,
}

#[event]
pub struct Cancelled {
    pub vault: Pubkey,
    pub by: Pubkey,
}
