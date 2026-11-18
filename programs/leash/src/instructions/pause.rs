use anchor_lang::prelude::*;
use anchor_spl::token::TokenAccount;

use crate::{constants::*, error::LeashError, events::Paused, state::VaultConfig};

#[derive(Accounts)]
pub struct Pause<'info> {
    pub authority: Signer<'info>,
    #[account(mut, seeds = [VAULT_SEED, vault.owner_mint.as_ref()], bump = vault.bump)]
    pub vault: Account<'info, VaultConfig>,
    /// The authority's token account for the owner NFT. Omit when pausing as guardian.
    pub owner_token: Option<Account<'info, TokenAccount>>,
}

pub fn handle_pause(ctx: Context<Pause>) -> Result<()> {
    let who = ctx.accounts.authority.key();
    let v = &ctx.accounts.vault;
    let is_guardian = v.guardian == Some(who);
    let is_owner = ctx
        .accounts
        .owner_token
        .as_ref()
        .is_some_and(|t| t.mint == v.owner_mint && t.owner == who && t.amount == 1);
    require!(is_guardian || is_owner, LeashError::NotOwnerOrGuardian);

    ctx.accounts.vault.paused = true;
    emit!(Paused {
        vault: ctx.accounts.vault.key(),
        by: who,
    });
    Ok(())
}
