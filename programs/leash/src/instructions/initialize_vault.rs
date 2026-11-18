use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

use crate::{constants::*, error::LeashError, events::VaultCreated, state::VaultConfig};

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct InitParams {
    pub agent: Pubkey,
    pub guardian: Option<Pubkey>,
    pub per_tx_cap: u64,
    pub period_cap: u64,
    pub period_secs: u32,
    pub timelock_secs: u32,
    pub allowlist: Vec<Pubkey>,
    pub deposit: u64,
}

#[derive(Accounts)]
pub struct InitializeVault<'info> {
    /// Pays for the vault and must hold the owner NFT.
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(
        constraint = owner_mint.supply == 1
            && owner_mint.decimals == 0
            && owner_mint.mint_authority.is_none() @ LeashError::InvalidOwnerMint
    )]
    pub owner_mint: Account<'info, Mint>,
    #[account(
        token::mint = owner_mint,
        token::authority = owner,
        constraint = owner_token.amount == 1 @ LeashError::InvalidOwnerMint
    )]
    pub owner_token: Account<'info, TokenAccount>,
    #[account(
        init,
        payer = owner,
        space = 8 + VaultConfig::INIT_SPACE,
        seeds = [VAULT_SEED, owner_mint.key().as_ref()],
        bump
    )]
    pub vault: Account<'info, VaultConfig>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

pub fn handle_initialize_vault(ctx: Context<InitializeVault>, p: InitParams) -> Result<()> {
    require!(p.per_tx_cap > 0 && p.per_tx_cap <= p.period_cap, LeashError::InvalidConfig);
    require!(p.period_secs >= MIN_PERIOD_SECS, LeashError::InvalidConfig);
    require!(p.timelock_secs >= MIN_TIMELOCK_SECS, LeashError::InvalidConfig);
    require!(
        !p.allowlist.is_empty() && p.allowlist.len() <= MAX_ALLOWLIST,
        LeashError::InvalidConfig
    );

    let v = &mut ctx.accounts.vault;
    v.owner_mint = ctx.accounts.owner_mint.key();
    v.agent = Some(p.agent);
    v.guardian = p.guardian;
    v.per_tx_cap = p.per_tx_cap;
    v.period_cap = p.period_cap;
    v.period_secs = p.period_secs;
    v.timelock_secs = p.timelock_secs;
    v.allowlist = p.allowlist;
    v.paused = false;
    v.bump = ctx.bumps.vault;

    if p.deposit > 0 {
        anchor_lang::system_program::transfer(
            CpiContext::new(
                anchor_lang::system_program::ID,
                anchor_lang::system_program::Transfer {
                    from: ctx.accounts.owner.to_account_info(),
                    to: ctx.accounts.vault.to_account_info(),
                },
            ),
            p.deposit,
        )?;
    }

    emit!(VaultCreated {
        vault: ctx.accounts.vault.key(),
        owner_mint: ctx.accounts.owner_mint.key(),
        agent: p.agent,
        per_tx_cap: p.per_tx_cap,
        period_cap: p.period_cap,
        period_secs: p.period_secs,
        timelock_secs: p.timelock_secs,
    });
    Ok(())
}
