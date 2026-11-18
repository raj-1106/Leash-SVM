use anchor_lang::prelude::*;

#[error_code]
pub enum LeashError {
    #[msg("vault is paused")]
    Paused,
    #[msg("signer is not the vault's agent key")]
    NotAgent,
    #[msg("memo exceeds 256 bytes")]
    MemoTooLong,
    #[msg("amount must be above zero")]
    ZeroAmount,
    #[msg("amount exceeds the per-transaction cap")]
    OverTxCap,
    #[msg("recipient is not on the allowlist")]
    NotAllowlisted,
    #[msg("spend would exceed the period cap")]
    OverPeriodCap,
    #[msg("spend would drop the vault below its rent-exempt floor")]
    BelowFloor,
    #[msg("signer is neither the owner nor the guardian")]
    NotOwnerOrGuardian,
    #[msg("owner mint must have supply 1, 0 decimals and no mint authority")]
    InvalidOwnerMint,
    #[msg("invalid vault configuration")]
    InvalidConfig,
    #[msg("arithmetic overflow")]
    Overflow,
    #[msg("signer does not hold the owner NFT")]
    NotOwner,
    #[msg("new caps must be no higher than the current ones, and at least one lower")]
    NotTighter,
    #[msg("an action is already queued")]
    PendingExists,
    #[msg("no action is queued")]
    NoPending,
    #[msg("the timelock has not ended")]
    TimelockActive,
    #[msg("the owner NFT changed hands since the action was proposed")]
    OwnerChanged,
    #[msg("the allowlist is full or already has this recipient")]
    AllowlistFull,
    #[msg("withdraw destination does not match the queued action")]
    WrongDestination,
}
