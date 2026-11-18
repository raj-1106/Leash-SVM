pub const VAULT_SEED: &[u8] = b"vault";

/// Number of buckets in the rolling spend window.
pub const BUCKETS: usize = 24;
/// Shortest allowed window: 24 buckets of 60 seconds.
pub const MIN_PERIOD_SECS: u32 = 1_440;
/// Shortest allowed timelock for loosening actions.
pub const MIN_TIMELOCK_SECS: u32 = 3_600;
pub const MAX_ALLOWLIST: usize = 16;
pub const MAX_MEMO_BYTES: usize = 256;
