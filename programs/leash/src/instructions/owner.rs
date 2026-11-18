//! Owner actions that take effect at once. Each can only make the vault safer,
//! except `propose`, which queues a loosening action behind the timelock.

use anchor_lang::prelude::*;
use anchor_spl::token::TokenAccount;

use crate::{
    constants::*,
    error::LeashError,
    events::{AgentRevoked, Proposed, RecipientRemoved, Tightened},
    state::{Pending, PendingAction, VaultConfig},
};

#[derive(Accounts)]
pub struct OwnerAction<'info> {
    pub owner: Signer<'info>,
    #[account(mut, seeds = [VAULT_SEED, vault.owner_mint.as_ref()], bump = vault.bump)]
    pub vault: Account<'info, VaultConfig>,
    #[account(
        constraint = owner_token.mint == vault.owner_mint
            && owner_token.owner == owner.key()
            && owner_token.amount == 1 @ LeashError::NotOwner
    )]
    pub owner_token: Account<'info, TokenAccount>,
}

pub fn handle_tighten(ctx: Context<OwnerAction>, per_tx_cap: u64, period_cap: u64) -> Result<()> {
    let v = &mut ctx.accounts.vault;
    require!(
        per_tx_cap <= v.per_tx_cap
            && period_cap <= v.period_cap
            && (per_tx_cap < v.per_tx_cap || period_cap < v.period_cap),
        LeashError::NotTighter
    );
    require!(per_tx_cap > 0 && per_tx_cap <= period_cap, LeashError::InvalidConfig);
    v.per_tx_cap = per_tx_cap;
    v.period_cap = period_cap;
    emit!(Tightened { vault: v.key(), per_tx_cap, period_cap });
    Ok(())
}

pub fn handle_remove_recipient(ctx: Context<OwnerAction>, recipient: Pubkey) -> Result<()> {
    let v = &mut ctx.accounts.vault;
    let i = v
        .allowlist
        .iter()
        .position(|r| *r == recipient)
        .ok_or(LeashError::InvalidConfig)?;
    v.allowlist.remove(i);
    emit!(RecipientRemoved { vault: v.key(), recipient });
    Ok(())
}

pub fn handle_revoke_agent(ctx: Context<OwnerAction>) -> Result<()> {
    let v = &mut ctx.accounts.vault;
    v.agent = None;
    emit!(AgentRevoked { vault: v.key() });
    Ok(())
}

pub fn handle_propose(ctx: Context<OwnerAction>, action: PendingAction) -> Result<()> {
    let owner = ctx.accounts.owner.key();
    let v = &mut ctx.accounts.vault;
    require!(v.pending.is_none(), LeashError::PendingExists);
    match &action {
        PendingAction::RaiseCaps { per_tx_cap, period_cap } => {
            require!(*per_tx_cap > 0 && per_tx_cap <= period_cap, LeashError::InvalidConfig);
        }
        PendingAction::AddRecipient { recipient } => {
            require!(
                v.allowlist.len() < MAX_ALLOWLIST && !v.allowlist.contains(recipient),
                LeashError::AllowlistFull
            );
        }
        PendingAction::Withdraw { amount, .. } => require!(*amount > 0, LeashError::ZeroAmount),
        PendingAction::Unpause | PendingAction::SetAgent { .. } => {}
    }
    let now = Clock::get()?.unix_timestamp;
    let executable_at = now
        .checked_add(v.timelock_secs as i64)
        .ok_or(LeashError::Overflow)?;
    v.pending = Some(Pending { action: action.clone(), proposed_at: now, proposer: owner });
    emit!(Proposed { vault: v.key(), action, executable_at });
    Ok(())
}
