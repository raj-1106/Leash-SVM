use anchor_lang::prelude::*;

use crate::{constants::*, error::LeashError, events::Spent, state::VaultConfig};

#[derive(Accounts)]
pub struct Spend<'info> {
    pub agent: Signer<'info>,
    #[account(mut, seeds = [VAULT_SEED, vault.owner_mint.as_ref()], bump = vault.bump)]
    pub vault: Account<'info, VaultConfig>,
    /// CHECK: any account; checked against the allowlist in the handler.
    #[account(mut)]
    pub recipient: UncheckedAccount<'info>,
}

/// Move lamports out of the vault, keeping it at or above its rent-exempt floor.
/// The vault is owned by this program, so it can debit its own lamports directly.
pub fn pay_from_vault(vault: &AccountInfo, to: &AccountInfo, amount: u64) -> Result<()> {
    let floor = Rent::get()?.minimum_balance(vault.data_len());
    let after = vault.lamports().checked_sub(amount).ok_or(LeashError::BelowFloor)?;
    require!(after >= floor, LeashError::BelowFloor);
    let credited = to.lamports().checked_add(amount).ok_or(LeashError::Overflow)?;
    **vault.try_borrow_mut_lamports()? = after;
    **to.try_borrow_mut_lamports()? = credited;
    Ok(())
}

/// Guards run cheapest first. Any failure reverts the whole transaction.
pub fn handle_spend(ctx: Context<Spend>, amount: u64, memo: String) -> Result<()> {
    let recipient = ctx.accounts.recipient.key();
    let v = &ctx.accounts.vault;

    require!(!v.paused, LeashError::Paused);
    require!(v.agent == Some(ctx.accounts.agent.key()), LeashError::NotAgent);
    require!(memo.len() <= MAX_MEMO_BYTES, LeashError::MemoTooLong);
    require!(amount > 0, LeashError::ZeroAmount);
    require!(amount <= v.per_tx_cap, LeashError::OverTxCap);
    require!(v.allowlist.contains(&recipient), LeashError::NotAllowlisted);

    let now = Clock::get()?.unix_timestamp;
    let window = v.window_total(now)?;
    let new_window = window.checked_add(amount).ok_or(LeashError::Overflow)?;
    require!(new_window <= v.period_cap, LeashError::OverPeriodCap);

    pay_from_vault(
        &ctx.accounts.vault.to_account_info(),
        &ctx.accounts.recipient.to_account_info(),
        amount,
    )?;
    ctx.accounts.vault.record(now, amount)?;

    emit!(Spent {
        vault: ctx.accounts.vault.key(),
        recipient,
        amount,
        window_total: new_window,
        memo,
    });
    Ok(())
}
