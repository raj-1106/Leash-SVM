use anchor_lang::prelude::*;

use crate::{constants::*, events::Deposited, state::VaultConfig};

#[derive(Accounts)]
pub struct Deposit<'info> {
    #[account(mut)]
    pub from: Signer<'info>,
    #[account(mut, seeds = [VAULT_SEED, vault.owner_mint.as_ref()], bump = vault.bump)]
    pub vault: Account<'info, VaultConfig>,
    pub system_program: Program<'info, System>,
}

pub fn handle_deposit(ctx: Context<Deposit>, amount: u64) -> Result<()> {
    anchor_lang::system_program::transfer(
        CpiContext::new(
            anchor_lang::system_program::ID,
            anchor_lang::system_program::Transfer {
                from: ctx.accounts.from.to_account_info(),
                to: ctx.accounts.vault.to_account_info(),
            },
        ),
        amount,
    )?;
    emit!(Deposited {
        vault: ctx.accounts.vault.key(),
        from: ctx.accounts.from.key(),
        amount,
    });
    Ok(())
}
