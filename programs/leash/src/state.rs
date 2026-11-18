use anchor_lang::prelude::*;

use crate::{constants::*, error::LeashError};

#[account]
#[derive(InitSpace)]
pub struct VaultConfig {
    pub owner_mint: Pubkey,
    pub agent: Option<Pubkey>,
    pub guardian: Option<Pubkey>,
    pub per_tx_cap: u64,
    pub period_cap: u64,
    pub period_secs: u32,
    pub timelock_secs: u32,
    pub buckets: [u64; BUCKETS],
    pub bucket_epoch: [i64; BUCKETS],
    #[max_len(16)]
    pub allowlist: Vec<Pubkey>,
    pub paused: bool,
    pub pending: Option<Pending>,
    pub bump: u8,
}

/// One queued loosening action, waiting out the timelock.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq, Eq, Debug, InitSpace)]
pub struct Pending {
    pub action: PendingAction,
    pub proposed_at: i64,
    /// The owner NFT holder at proposal time. The action is void if this changes.
    pub proposer: Pubkey,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq, Eq, Debug, InitSpace)]
pub enum PendingAction {
    Unpause,
    RaiseCaps { per_tx_cap: u64, period_cap: u64 },
    AddRecipient { recipient: Pubkey },
    SetAgent { agent: Pubkey },
    Withdraw { amount: u64, to: Pubkey },
}

impl VaultConfig {
    fn bucket_secs(&self) -> i64 {
        (self.period_secs / BUCKETS as u32) as i64
    }

    fn epoch_at(&self, now: i64) -> i64 {
        now.div_euclid(self.bucket_secs())
    }

    /// Total spent in the rolling window that ends at `now`.
    pub fn window_total(&self, now: i64) -> Result<u64> {
        let epoch = self.epoch_at(now);
        let mut total: u64 = 0;
        for i in 0..BUCKETS {
            if self.bucket_epoch[i] > epoch - BUCKETS as i64 && self.bucket_epoch[i] <= epoch {
                total = total.checked_add(self.buckets[i]).ok_or(LeashError::Overflow)?;
            }
        }
        Ok(total)
    }

    /// Add `amount` to the bucket for `now`, resetting it if it holds an older epoch.
    pub fn record(&mut self, now: i64, amount: u64) -> Result<()> {
        let epoch = self.epoch_at(now);
        let slot = epoch.rem_euclid(BUCKETS as i64) as usize;
        if self.bucket_epoch[slot] != epoch {
            self.bucket_epoch[slot] = epoch;
            self.buckets[slot] = 0;
        }
        self.buckets[slot] = self.buckets[slot].checked_add(amount).ok_or(LeashError::Overflow)?;
        Ok(())
    }
}
