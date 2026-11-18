use anchor_lang::prelude::*;
use anchor_spl::token::TokenAccount;

use crate::{
    constants::*,
    error::LeashError,
    events::{Cancelled, Executed},
    instructions::spend::pay_from_vault,
    state::{PendingAction, VaultConfig},
};

#[derive(Accounts)]
pub struct Execute<'info> {
    pub owner: Signer<'info>,
    #[account(mut, seeds = [VAULT_SEED, vault.owner_mint.as_ref()], bump = vault.bump)]
    pub vault: Account<'info, VaultConfig>,
    #[account(
        constraint = owner_token.mint == vault.owner_mint
            && owner_token.owner == owner.key()
            && owner_token.amount == 1 @ LeashError::NotOwner
    )]
    pub owner_token: Account<'info, TokenAccount>,
    /// CHECK: only used for `Withdraw`; must equal the queued `to`.
    #[account(mut)]
    pub destination: Option<UncheckedAccount<'info>>,
}

pub fn handle_execute(ctx: Context<Execute>) -> Result<()> {
    let pending = ctx.accounts.vault.pending.clone().ok_or(LeashError::NoPending)?;
    let now = Clock::get()?.unix_timestamp;
    let ready_at = pending
        .proposed_at
        .checked_add(ctx.accounts.vault.timelock_secs as i64)
        .ok_or(LeashError::Overflow)?;
    require!(now >= ready_at, LeashError::TimelockActive);
    require!(pending.proposer == ctx.accounts.owner.key(), LeashError::OwnerChanged);

    match pending.action.clone() {
        PendingAction::Unpause => ctx.accounts.vault.paused = false,
        PendingAction::RaiseCaps { per_tx_cap, period_cap } => {
            ctx.accounts.vault.per_tx_cap = per_tx_cap;
            ctx.accounts.vault.period_cap = period_cap;
        }
        PendingAction::AddRecipient { recipient } => {
            let list = &mut ctx.accounts.vault.allowlist;
            require!(
                list.len() < MAX_ALLOWLIST && !list.contains(&recipient),
                LeashError::AllowlistFull
            );
            list.push(recipient);
        }
        PendingAction::SetAgent { agent } => ctx.accounts.vault.agent = Some(agent),
        PendingAction::Withdraw { amount, to } => {
            let dest = ctx
                .accounts
                .destination
                .as_ref()
                .ok_or(LeashError::WrongDestination)?;
            require_keys_eq!(dest.key(), to, LeashError::WrongDestination);
            pay_from_vault(&ctx.accounts.vault.to_account_info(), &dest.to_account_info(), amount)?;
        }
    }
    ctx.accounts.vault.pending = None;
    emit!(Executed { vault: ctx.accounts.vault.key(), action: pending.action });
    Ok(())
}

#[derive(Accounts)]
pub struct Cancel<'info> {
    pub authority: Signer<'info>,
    #[account(mut, seeds = [VAULT_SEED, vault.owner_mint.as_ref()], bump = vault.bump)]
    pub vault: Account<'info, VaultConfig>,
    /// The authority's token account for the owner NFT. Omit when cancelling as guardian.
    pub owner_token: Option<Account<'info, TokenAccount>>,
}

pub fn handle_cancel(ctx: Context<Cancel>) -> Result<()> {
    let who = ctx.accounts.authority.key();
    let v = &ctx.accounts.vault;
    let is_guardian = v.guardian == Some(who);
    let is_owner = ctx
        .accounts
        .owner_token
        .as_ref()
        .is_some_and(|t| t.mint == v.owner_mint && t.owner == who && t.amount == 1);
    require!(is_guardian || is_owner, LeashError::NotOwnerOrGuardian);
    require!(v.pending.is_some(), LeashError::NoPending);

    ctx.accounts.vault.pending = None;
    emit!(Cancelled { vault: ctx.accounts.vault.key(), by: who });
    Ok(())
}
