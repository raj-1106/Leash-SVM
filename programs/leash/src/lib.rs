pub mod constants;
pub mod error;
pub mod events;
pub mod instructions;
pub mod state;

use anchor_lang::prelude::*;

pub use constants::*;
pub use instructions::*;
pub use state::*;

declare_id!("kyj7w2pZ17uYoBjDcVuezdzdUx5sjXCAcqn9VXSkw91");

#[program]
pub mod leash {
    use super::*;

    pub fn initialize_vault(ctx: Context<InitializeVault>, params: InitParams) -> Result<()> {
        instructions::initialize_vault::handle_initialize_vault(ctx, params)
    }

    pub fn deposit(ctx: Context<Deposit>, amount: u64) -> Result<()> {
        instructions::deposit::handle_deposit(ctx, amount)
    }

    pub fn spend(ctx: Context<Spend>, amount: u64, memo: String) -> Result<()> {
        instructions::spend::handle_spend(ctx, amount, memo)
    }

    pub fn pause(ctx: Context<Pause>) -> Result<()> {
        instructions::pause::handle_pause(ctx)
    }

    pub fn tighten(ctx: Context<OwnerAction>, per_tx_cap: u64, period_cap: u64) -> Result<()> {
        instructions::owner::handle_tighten(ctx, per_tx_cap, period_cap)
    }

    pub fn remove_recipient(ctx: Context<OwnerAction>, recipient: Pubkey) -> Result<()> {
        instructions::owner::handle_remove_recipient(ctx, recipient)
    }

    pub fn revoke_agent(ctx: Context<OwnerAction>) -> Result<()> {
        instructions::owner::handle_revoke_agent(ctx)
    }

    pub fn propose(ctx: Context<OwnerAction>, action: PendingAction) -> Result<()> {
        instructions::owner::handle_propose(ctx, action)
    }

    pub fn execute(ctx: Context<Execute>) -> Result<()> {
        instructions::timelock::handle_execute(ctx)
    }

    pub fn cancel(ctx: Context<Cancel>) -> Result<()> {
        instructions::timelock::handle_cancel(ctx)
    }
}
