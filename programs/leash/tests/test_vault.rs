//! Milestone 1 tests: vault creation, spend guards, rolling window, pause.
//! Each test maps to a requirement in docs/FRD.md.

use {
    anchor_lang::{
        prelude::Pubkey,
        solana_program::{instruction::Instruction, system_program},
        AccountDeserialize, InstructionData, ToAccountMetas,
    },
    anchor_spl::token::spl_token,
    leash::{
        error::LeashError,
        instructions::InitParams,
        state::{PendingAction, VaultConfig},
        VAULT_SEED,
    },
    litesvm::LiteSVM,
    solana_account::Account,
    solana_clock::Clock,
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_program_option::COption,
    solana_program_pack::Pack,
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

const SOL: u64 = 1_000_000_000;
const START: i64 = 1_800_000_000;
const PERIOD: u32 = 1_440; // 24 buckets of 60 s
const BUCKET: i64 = 60;

struct Env {
    svm: LiteSVM,
    owner: Keypair,
    agent: Keypair,
    guardian: Keypair,
    owner_mint: Pubkey,
    owner_token: Pubkey,
    vault: Pubkey,
    vendor: Pubkey,
}

fn code(e: LeashError) -> String {
    format!("Custom({})", u32::from(e))
}

fn send(svm: &mut LiteSVM, ix: Instruction, payer: &Keypair, signers: &[&Keypair]) -> Result<(), String> {
    svm.expire_blockhash();
    let msg = Message::new_with_blockhash(&[ix], Some(&payer.pubkey()), &svm.latest_blockhash());
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), signers).unwrap();
    svm.send_transaction(tx).map(|_| ()).map_err(|e| format!("{:?}", e.err))
}

fn set_time(svm: &mut LiteSVM, t: i64) {
    let mut c: Clock = svm.get_sysvar();
    c.unix_timestamp = t;
    svm.set_sysvar(&c);
}

/// An SPL mint with supply 1, 0 decimals, and the given mint authority.
fn put_mint(svm: &mut LiteSVM, authority: Option<Pubkey>) -> Pubkey {
    let mint = Pubkey::new_unique();
    let state = spl_token::state::Mint {
        mint_authority: authority.map_or(COption::None, COption::Some),
        supply: 1,
        decimals: 0,
        is_initialized: true,
        freeze_authority: COption::None,
    };
    let mut data = vec![0u8; spl_token::state::Mint::LEN];
    spl_token::state::Mint::pack(state, &mut data).unwrap();
    put_token_program_account(svm, mint, data);
    mint
}

fn put_token_account(svm: &mut LiteSVM, mint: Pubkey, owner: Pubkey, amount: u64) -> Pubkey {
    let acc = Pubkey::new_unique();
    let state = spl_token::state::Account {
        mint,
        owner,
        amount,
        delegate: COption::None,
        state: spl_token::state::AccountState::Initialized,
        is_native: COption::None,
        delegated_amount: 0,
        close_authority: COption::None,
    };
    let mut data = vec![0u8; spl_token::state::Account::LEN];
    spl_token::state::Account::pack(state, &mut data).unwrap();
    put_token_program_account(svm, acc, data);
    acc
}

fn put_token_program_account(svm: &mut LiteSVM, key: Pubkey, data: Vec<u8>) {
    let lamports = svm.minimum_balance_for_rent_exemption(data.len());
    svm.set_account(
        key,
        Account { lamports, data, owner: spl_token::ID, executable: false, rent_epoch: 0 },
    )
    .unwrap();
}

fn params(env_agent: Pubkey, guardian: Pubkey, vendor: Pubkey) -> InitParams {
    InitParams {
        agent: env_agent,
        guardian: Some(guardian),
        per_tx_cap: SOL / 2,
        period_cap: 2 * SOL,
        period_secs: PERIOD,
        timelock_secs: 3_600,
        allowlist: vec![vendor],
        deposit: 5 * SOL,
    }
}

fn init_ix(owner: Pubkey, owner_mint: Pubkey, owner_token: Pubkey, p: InitParams) -> Instruction {
    let vault = Pubkey::find_program_address(&[VAULT_SEED, owner_mint.as_ref()], &leash::id()).0;
    Instruction::new_with_bytes(
        leash::id(),
        &leash::instruction::InitializeVault { params: p }.data(),
        leash::accounts::InitializeVault {
            owner,
            owner_mint,
            owner_token,
            vault,
            token_program: spl_token::ID,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    )
}

/// A fresh LiteSVM with the program loaded, an owner NFT, and nothing else.
fn bare() -> (LiteSVM, Keypair, Pubkey, Pubkey) {
    let mut svm = LiteSVM::new();
    let bytes = include_bytes!(concat!(env!("CARGO_TARGET_TMPDIR"), "/../deploy/leash.so"));
    svm.add_program(leash::id(), bytes).unwrap();
    set_time(&mut svm, START);
    let owner = Keypair::new();
    svm.airdrop(&owner.pubkey(), 100 * SOL).unwrap();
    let mint = put_mint(&mut svm, None);
    let token = put_token_account(&mut svm, mint, owner.pubkey(), 1);
    (svm, owner, mint, token)
}

fn setup_with(edit: impl FnOnce(&mut InitParams)) -> Env {
    let (mut svm, owner, owner_mint, owner_token) = bare();
    let agent = Keypair::new();
    let guardian = Keypair::new();
    svm.airdrop(&agent.pubkey(), SOL).unwrap();
    svm.airdrop(&guardian.pubkey(), SOL).unwrap();
    let vendor = Pubkey::new_unique();
    let mut p = params(agent.pubkey(), guardian.pubkey(), vendor);
    edit(&mut p);
    send(&mut svm, init_ix(owner.pubkey(), owner_mint, owner_token, p), &owner, &[&owner]).unwrap();
    let vault = Pubkey::find_program_address(&[VAULT_SEED, owner_mint.as_ref()], &leash::id()).0;
    Env { svm, owner, agent, guardian, owner_mint, owner_token, vault, vendor }
}

fn setup() -> Env {
    setup_with(|_| {})
}

impl Env {
    fn spend_as(&mut self, signer: &Keypair, amount: u64, recipient: Pubkey, memo: &str) -> Result<(), String> {
        let ix = Instruction::new_with_bytes(
            leash::id(),
            &leash::instruction::Spend { amount, memo: memo.to_string() }.data(),
            leash::accounts::Spend { agent: signer.pubkey(), vault: self.vault, recipient }
                .to_account_metas(None),
        );
        let s = signer.insecure_clone();
        send(&mut self.svm, ix, &s, &[&s])
    }

    fn spend(&mut self, amount: u64) -> Result<(), String> {
        let agent = self.agent.insecure_clone();
        let vendor = self.vendor;
        self.spend_as(&agent, amount, vendor, "")
    }

    fn pause_as(&mut self, signer: &Keypair, owner_token: Option<Pubkey>) -> Result<(), String> {
        let ix = Instruction::new_with_bytes(
            leash::id(),
            &leash::instruction::Pause {}.data(),
            leash::accounts::Pause { authority: signer.pubkey(), vault: self.vault, owner_token }
                .to_account_metas(None),
        );
        let s = signer.insecure_clone();
        send(&mut self.svm, ix, &s, &[&s])
    }

    /// Send an owner instruction (tighten, remove_recipient, revoke_agent, propose).
    fn owner_ix(&mut self, signer: &Keypair, token: Pubkey, data: Vec<u8>) -> Result<(), String> {
        let ix = Instruction::new_with_bytes(
            leash::id(),
            &data,
            leash::accounts::OwnerAction { owner: signer.pubkey(), vault: self.vault, owner_token: token }
                .to_account_metas(None),
        );
        let s = signer.insecure_clone();
        send(&mut self.svm, ix, &s, &[&s])
    }

    fn as_owner(&mut self, data: Vec<u8>) -> Result<(), String> {
        let (o, t) = (self.owner.insecure_clone(), self.owner_token);
        self.owner_ix(&o, t, data)
    }

    fn propose(&mut self, action: PendingAction) -> Result<(), String> {
        self.as_owner(leash::instruction::Propose { action }.data())
    }

    fn execute_as(&mut self, signer: &Keypair, token: Pubkey, destination: Option<Pubkey>) -> Result<(), String> {
        let ix = Instruction::new_with_bytes(
            leash::id(),
            &leash::instruction::Execute {}.data(),
            leash::accounts::Execute { owner: signer.pubkey(), vault: self.vault, owner_token: token, destination }
                .to_account_metas(None),
        );
        let s = signer.insecure_clone();
        send(&mut self.svm, ix, &s, &[&s])
    }

    fn execute(&mut self, destination: Option<Pubkey>) -> Result<(), String> {
        let (o, t) = (self.owner.insecure_clone(), self.owner_token);
        self.execute_as(&o, t, destination)
    }

    fn cancel_as(&mut self, signer: &Keypair, owner_token: Option<Pubkey>) -> Result<(), String> {
        let ix = Instruction::new_with_bytes(
            leash::id(),
            &leash::instruction::Cancel {}.data(),
            leash::accounts::Cancel { authority: signer.pubkey(), vault: self.vault, owner_token }
                .to_account_metas(None),
        );
        let s = signer.insecure_clone();
        send(&mut self.svm, ix, &s, &[&s])
    }

    fn after_timelock(&mut self) {
        let mut c: Clock = self.svm.get_sysvar();
        c.unix_timestamp += 3_600;
        self.svm.set_sysvar(&c);
    }

    /// Simulate selling the owner NFT: the old account drops to 0, the buyer gets it.
    fn move_nft_to(&mut self, buyer: &Keypair) -> Pubkey {
        let old = self.owner_token;
        let mut acc = self.svm.get_account(&old).unwrap();
        let mut state = spl_token::state::Account::unpack(&acc.data).unwrap();
        state.amount = 0;
        spl_token::state::Account::pack(state, &mut acc.data).unwrap();
        self.svm.set_account(old, acc).unwrap();
        put_token_account(&mut self.svm, self.owner_mint, buyer.pubkey(), 1)
    }

    fn config(&self) -> VaultConfig {
        let acc = self.svm.get_account(&self.vault).unwrap();
        VaultConfig::try_deserialize(&mut acc.data.as_slice()).unwrap()
    }

    fn balance(&self, k: &Pubkey) -> u64 {
        self.svm.get_account(k).map_or(0, |a| a.lamports)
    }

    fn vault_floor(&self) -> u64 {
        let len = self.svm.get_account(&self.vault).unwrap().data.len();
        self.svm.minimum_balance_for_rent_exemption(len)
    }
}

// ---------- FR-1, FR-2, FR-3: vault creation ----------

#[test]
fn init_creates_vault_with_config_and_deposit() {
    let env = setup();
    let c = env.config();
    assert_eq!(c.owner_mint, env.owner_mint);
    assert_eq!(c.agent, Some(env.agent.pubkey()));
    assert_eq!(c.guardian, Some(env.guardian.pubkey()));
    assert_eq!(c.per_tx_cap, SOL / 2);
    assert_eq!(c.period_cap, 2 * SOL);
    assert_eq!(c.allowlist, vec![env.vendor]);
    assert!(!c.paused);
    assert_eq!(env.balance(&env.vault), env.vault_floor() + 5 * SOL);
    // The vault is owned by the program, not the system program: no private key can move it.
    assert_eq!(env.svm.get_account(&env.vault).unwrap().owner, leash::id());
}

#[test]
fn init_rejects_invalid_config() {
    let cases: Vec<(&str, Box<dyn Fn(&mut InitParams)>)> = vec![
        ("zero tx cap", Box::new(|p| p.per_tx_cap = 0)),
        ("tx cap above period cap", Box::new(|p| p.per_tx_cap = p.period_cap + 1)),
        ("period too short", Box::new(|p| p.period_secs = 1_439)),
        ("timelock too short", Box::new(|p| p.timelock_secs = 3_599)),
        ("empty allowlist", Box::new(|p| p.allowlist.clear())),
        ("allowlist over 16", Box::new(|p| p.allowlist = (0..17).map(|_| Pubkey::new_unique()).collect())),
    ];
    for (name, edit) in cases {
        let (mut svm, owner, mint, token) = bare();
        let mut p = params(Pubkey::new_unique(), Pubkey::new_unique(), Pubkey::new_unique());
        edit(&mut p);
        let err = send(&mut svm, init_ix(owner.pubkey(), mint, token, p), &owner, &[&owner]).unwrap_err();
        assert!(err.contains(&code(LeashError::InvalidConfig)), "{name}: {err}");
    }
}

#[test]
fn init_rejects_mint_with_live_mint_authority() {
    let (mut svm, owner, _, _) = bare();
    let mint = put_mint(&mut svm, Some(owner.pubkey()));
    let token = put_token_account(&mut svm, mint, owner.pubkey(), 1);
    let p = params(Pubkey::new_unique(), Pubkey::new_unique(), Pubkey::new_unique());
    let err = send(&mut svm, init_ix(owner.pubkey(), mint, token, p), &owner, &[&owner]).unwrap_err();
    assert!(err.contains(&code(LeashError::InvalidOwnerMint)), "{err}");
}

#[test]
fn init_rejects_signer_who_does_not_hold_the_nft() {
    let (mut svm, owner, mint, _) = bare();
    let stranger = Keypair::new();
    svm.airdrop(&stranger.pubkey(), 10 * SOL).unwrap();
    // The stranger points at the real owner's token account.
    let owner_token = put_token_account(&mut svm, mint, owner.pubkey(), 1);
    let p = params(Pubkey::new_unique(), Pubkey::new_unique(), Pubkey::new_unique());
    let res = send(&mut svm, init_ix(stranger.pubkey(), mint, owner_token, p), &stranger, &[&stranger]);
    assert!(res.is_err());
}

#[test]
fn second_vault_for_same_nft_fails() {
    let mut env = setup();
    let p = params(env.agent.pubkey(), env.guardian.pubkey(), env.vendor);
    let owner = env.owner.insecure_clone();
    let res = send(&mut env.svm, init_ix(owner.pubkey(), env.owner_mint, env.owner_token, p), &owner, &[&owner]);
    assert!(res.is_err());
}

// ---------- FR-4 to FR-10: spend guards ----------

#[test]
fn spend_within_caps_pays_the_vendor() {
    let mut env = setup();
    let before_vault = env.balance(&env.vault);
    env.spend(SOL / 10).unwrap();
    assert_eq!(env.balance(&env.vendor), SOL / 10);
    assert_eq!(env.balance(&env.vault), before_vault - SOL / 10);
}

#[test]
fn spend_at_tx_cap_passes_and_one_above_fails() {
    let mut env = setup();
    env.spend(SOL / 2).unwrap();
    let err = env.spend(SOL / 2 + 1).unwrap_err();
    assert!(err.contains(&code(LeashError::OverTxCap)), "{err}");
}

#[test]
fn spend_of_zero_fails() {
    let mut env = setup();
    let err = env.spend(0).unwrap_err();
    assert!(err.contains(&code(LeashError::ZeroAmount)), "{err}");
}

#[test]
fn spend_to_non_allowlisted_recipient_fails() {
    let mut env = setup();
    let agent = env.agent.insecure_clone();
    let attacker = Pubkey::new_unique();
    let err = env.spend_as(&agent, SOL / 10, attacker, "").unwrap_err();
    assert!(err.contains(&code(LeashError::NotAllowlisted)), "{err}");
    assert_eq!(env.balance(&attacker), 0);
}

#[test]
fn spend_signed_by_anyone_but_the_agent_fails() {
    let mut env = setup();
    let vendor = env.vendor;
    for signer in [env.owner.insecure_clone(), env.guardian.insecure_clone(), Keypair::new()] {
        env.svm.airdrop(&signer.pubkey(), SOL).unwrap();
        let err = env.spend_as(&signer, SOL / 10, vendor, "").unwrap_err();
        assert!(err.contains(&code(LeashError::NotAgent)), "{err}");
    }
}

#[test]
fn memo_of_256_bytes_passes_and_257_fails() {
    let mut env = setup();
    let agent = env.agent.insecure_clone();
    let vendor = env.vendor;
    env.spend_as(&agent, 1_000_000, vendor, &"a".repeat(256)).unwrap();
    let err = env.spend_as(&agent, 1_000_000, vendor, &"a".repeat(257)).unwrap_err();
    assert!(err.contains(&code(LeashError::MemoTooLong)), "{err}");
}

#[test]
fn period_cap_blocks_split_spends_and_reopens_after_the_window() {
    let mut env = setup();
    for _ in 0..4 {
        env.spend(SOL / 2).unwrap(); // 4 x 0.5 = the 2 SOL period cap
    }
    let err = env.spend(1).unwrap_err();
    assert!(err.contains(&code(LeashError::OverPeriodCap)), "{err}");

    set_time(&mut env.svm, START + PERIOD as i64);
    env.spend(SOL / 2).unwrap();
}

#[test]
fn window_rolls_bucket_by_bucket_not_at_a_fixed_reset() {
    let mut env = setup();
    env.spend(SOL / 2).unwrap(); // bucket 0
    for _ in 0..3 {
        env.spend(SOL / 2).unwrap();
    }
    // 23 buckets later the first spends still count: a burst at a boundary is blocked.
    set_time(&mut env.svm, START + 23 * BUCKET);
    let err = env.spend(1).unwrap_err();
    assert!(err.contains(&code(LeashError::OverPeriodCap)), "{err}");
    // At 24 buckets they age out.
    set_time(&mut env.svm, START + 24 * BUCKET);
    env.spend(SOL / 2).unwrap();
}

#[test]
fn window_total_counts_only_live_buckets() {
    let mut env = setup();
    env.spend(SOL / 2).unwrap();
    set_time(&mut env.svm, START + 12 * BUCKET);
    env.spend(SOL / 2).unwrap();
    set_time(&mut env.svm, START + 24 * BUCKET);
    // The first spend has aged out; only the second counts.
    assert_eq!(env.config().window_total(START + 24 * BUCKET).unwrap(), SOL / 2);
}

#[test]
fn spend_cannot_drop_the_vault_below_its_rent_floor() {
    let mut env = setup_with(|p| {
        p.per_tx_cap = 5 * SOL;
        p.period_cap = 10 * SOL;
        p.deposit = SOL;
    });
    let err = env.spend(SOL + 1).unwrap_err();
    assert!(err.contains(&code(LeashError::BelowFloor)), "{err}");
    env.spend(SOL).unwrap();
    assert_eq!(env.balance(&env.vault), env.vault_floor());
}

#[test]
fn rejected_spend_changes_no_state() {
    let mut env = setup();
    env.spend(SOL / 10).unwrap();
    let before = (env.balance(&env.vault), env.config().buckets);
    let _ = env.spend(SOL); // over tx cap
    assert_eq!((env.balance(&env.vault), env.config().buckets), before);
}

// ---------- FR-9, FR-12 (pause), FR-16 ----------

#[test]
fn guardian_can_pause_and_spends_then_fail() {
    let mut env = setup();
    let g = env.guardian.insecure_clone();
    env.pause_as(&g, None).unwrap();
    assert!(env.config().paused);
    let err = env.spend(SOL / 10).unwrap_err();
    assert!(err.contains(&code(LeashError::Paused)), "{err}");
}

#[test]
fn owner_can_pause_with_the_nft() {
    let mut env = setup();
    let owner = env.owner.insecure_clone();
    let token = env.owner_token;
    env.pause_as(&owner, Some(token)).unwrap();
    assert!(env.config().paused);
}

#[test]
fn stranger_and_agent_cannot_pause() {
    let mut env = setup();
    let stranger = Keypair::new();
    env.svm.airdrop(&stranger.pubkey(), SOL).unwrap();
    let agent = env.agent.insecure_clone();
    for s in [stranger, agent] {
        let err = env.pause_as(&s, None).unwrap_err();
        assert!(err.contains(&code(LeashError::NotOwnerOrGuardian)), "{err}");
    }
}

#[test]
fn stranger_cannot_pause_with_a_token_from_another_mint() {
    let mut env = setup();
    let stranger = Keypair::new();
    env.svm.airdrop(&stranger.pubkey(), SOL).unwrap();
    let fake_mint = put_mint(&mut env.svm, None);
    let fake_token = put_token_account(&mut env.svm, fake_mint, stranger.pubkey(), 1);
    let err = env.pause_as(&stranger, Some(fake_token)).unwrap_err();
    assert!(err.contains(&code(LeashError::NotOwnerOrGuardian)), "{err}");
}

#[test]
fn stranger_cannot_pause_by_passing_the_owners_token_account() {
    let mut env = setup();
    let stranger = Keypair::new();
    env.svm.airdrop(&stranger.pubkey(), SOL).unwrap();
    let token = env.owner_token;
    let err = env.pause_as(&stranger, Some(token)).unwrap_err();
    assert!(err.contains(&code(LeashError::NotOwnerOrGuardian)), "{err}");
}

// ---------- Deposit ----------

#[test]
fn anyone_can_deposit() {
    let mut env = setup();
    let funder = Keypair::new();
    env.svm.airdrop(&funder.pubkey(), 10 * SOL).unwrap();
    let before = env.balance(&env.vault);
    let ix = Instruction::new_with_bytes(
        leash::id(),
        &leash::instruction::Deposit { amount: 2 * SOL }.data(),
        leash::accounts::Deposit { from: funder.pubkey(), vault: env.vault, system_program: system_program::ID }
            .to_account_metas(None),
    );
    send(&mut env.svm, ix, &funder, &[&funder]).unwrap();
    assert_eq!(env.balance(&env.vault), before + 2 * SOL);
}

// ---------- A6: prompt injection (scripted agent) ----------

#[test]
fn injected_instruction_cannot_move_funds_to_the_attacker() {
    let mut env = setup();
    let agent = env.agent.insecure_clone();
    let attacker = Pubkey::new_unique();
    // The agent "obeys" an injected instruction to send 5 SOL to the attacker.
    let err = env.spend_as(&agent, 5 * SOL, attacker, "injected").unwrap_err();
    assert!(err.contains(&code(LeashError::OverTxCap)), "{err}");
    // It retries under the cap; the allowlist still blocks it.
    let err = env.spend_as(&agent, SOL / 10, attacker, "injected retry").unwrap_err();
    assert!(err.contains(&code(LeashError::NotAllowlisted)), "{err}");
    assert_eq!(env.balance(&attacker), 0);
}

// ---------- FR-12: instant owner actions ----------

#[test]
fn owner_can_tighten_caps_at_once() {
    let mut env = setup();
    env.as_owner(leash::instruction::Tighten { per_tx_cap: SOL / 10, period_cap: SOL }.data()).unwrap();
    let c = env.config();
    assert_eq!((c.per_tx_cap, c.period_cap), (SOL / 10, SOL));
    let err = env.spend(SOL / 10 + 1).unwrap_err();
    assert!(err.contains(&code(LeashError::OverTxCap)), "{err}");
}

#[test]
fn tighten_cannot_raise_or_keep_caps() {
    let mut env = setup();
    for (tx, period) in [(SOL, 2 * SOL), (SOL / 2, 3 * SOL), (SOL / 2, 2 * SOL)] {
        let err = env.as_owner(leash::instruction::Tighten { per_tx_cap: tx, period_cap: period }.data()).unwrap_err();
        assert!(err.contains(&code(LeashError::NotTighter)), "{err}");
    }
}

#[test]
fn only_the_nft_holder_can_use_owner_actions() {
    let mut env = setup();
    let token = env.owner_token;
    let data = leash::instruction::Tighten { per_tx_cap: SOL / 10, period_cap: SOL }.data();
    for s in [env.agent.insecure_clone(), env.guardian.insecure_clone()] {
        // Pointing at the real owner token account does not help.
        let err = env.owner_ix(&s, token, data.clone()).unwrap_err();
        assert!(err.contains(&code(LeashError::NotOwner)), "{err}");
    }
    let stranger = Keypair::new();
    env.svm.airdrop(&stranger.pubkey(), SOL).unwrap();
    let fake_mint = put_mint(&mut env.svm, None);
    let fake = put_token_account(&mut env.svm, fake_mint, stranger.pubkey(), 1);
    let err = env.owner_ix(&stranger, fake, data).unwrap_err();
    assert!(err.contains(&code(LeashError::NotOwner)), "{err}");
}

#[test]
fn removed_recipient_can_no_longer_be_paid() {
    let mut env = setup();
    let vendor = env.vendor;
    env.as_owner(leash::instruction::RemoveRecipient { recipient: vendor }.data()).unwrap();
    let err = env.spend(SOL / 10).unwrap_err();
    assert!(err.contains(&code(LeashError::NotAllowlisted)), "{err}");
}

#[test]
fn revoked_agent_key_cannot_spend() {
    // A7: a stolen agent key spends within caps until the owner revokes it.
    let mut env = setup();
    env.spend(SOL / 2).unwrap();
    env.as_owner(leash::instruction::RevokeAgent {}.data()).unwrap();
    let err = env.spend(SOL / 10).unwrap_err();
    assert!(err.contains(&code(LeashError::NotAgent)), "{err}");
}

// ---------- FR-13, FR-14: timelocked actions ----------

#[test]
fn unpause_waits_out_the_timelock() {
    let mut env = setup();
    let g = env.guardian.insecure_clone();
    env.pause_as(&g, None).unwrap();
    env.propose(PendingAction::Unpause).unwrap();
    let err = env.execute(None).unwrap_err();
    assert!(err.contains(&code(LeashError::TimelockActive)), "{err}");
    env.after_timelock();
    env.execute(None).unwrap();
    assert!(!env.config().paused);
    assert!(env.config().pending.is_none());
    env.spend(SOL / 10).unwrap();
}

#[test]
fn raise_caps_applies_after_the_timelock() {
    let mut env = setup();
    env.propose(PendingAction::RaiseCaps { per_tx_cap: SOL, period_cap: 4 * SOL }).unwrap();
    assert!(env.spend(SOL).unwrap_err().contains(&code(LeashError::OverTxCap)));
    env.after_timelock();
    env.execute(None).unwrap();
    env.spend(SOL).unwrap();
}

#[test]
fn add_recipient_applies_after_the_timelock() {
    let mut env = setup();
    let agent = env.agent.insecure_clone();
    let new_vendor = Pubkey::new_unique();
    env.propose(PendingAction::AddRecipient { recipient: new_vendor }).unwrap();
    assert!(env.spend_as(&agent, SOL / 10, new_vendor, "").is_err());
    env.after_timelock();
    env.execute(None).unwrap();
    env.spend_as(&agent, SOL / 10, new_vendor, "").unwrap();
}

#[test]
fn add_recipient_rejects_a_duplicate() {
    let mut env = setup();
    let vendor = env.vendor;
    let err = env.propose(PendingAction::AddRecipient { recipient: vendor }).unwrap_err();
    assert!(err.contains(&code(LeashError::AllowlistFull)), "{err}");
}

#[test]
fn set_agent_replaces_the_key_after_the_timelock() {
    let mut env = setup();
    let new_agent = Keypair::new();
    env.svm.airdrop(&new_agent.pubkey(), SOL).unwrap();
    env.propose(PendingAction::SetAgent { agent: new_agent.pubkey() }).unwrap();
    env.after_timelock();
    env.execute(None).unwrap();
    let vendor = env.vendor;
    env.spend_as(&new_agent, SOL / 10, vendor, "").unwrap();
    assert!(env.spend(SOL / 10).unwrap_err().contains(&code(LeashError::NotAgent)));
}

#[test]
fn withdraw_pays_only_the_queued_destination() {
    let mut env = setup();
    let to = Pubkey::new_unique();
    env.propose(PendingAction::Withdraw { amount: 3 * SOL, to }).unwrap();
    env.after_timelock();
    let err = env.execute(Some(Pubkey::new_unique())).unwrap_err();
    assert!(err.contains(&code(LeashError::WrongDestination)), "{err}");
    let err = env.execute(None).unwrap_err();
    assert!(err.contains(&code(LeashError::WrongDestination)), "{err}");
    env.execute(Some(to)).unwrap();
    assert_eq!(env.balance(&to), 3 * SOL);
}

#[test]
fn withdraw_cannot_drop_the_vault_below_its_rent_floor() {
    let mut env = setup();
    let to = Pubkey::new_unique();
    env.propose(PendingAction::Withdraw { amount: 5 * SOL + 1, to }).unwrap();
    env.after_timelock();
    let err = env.execute(Some(to)).unwrap_err();
    assert!(err.contains(&code(LeashError::BelowFloor)), "{err}");
}

#[test]
fn only_one_action_can_be_queued() {
    let mut env = setup();
    env.propose(PendingAction::Unpause).unwrap();
    let err = env.propose(PendingAction::RaiseCaps { per_tx_cap: SOL, period_cap: 4 * SOL }).unwrap_err();
    assert!(err.contains(&code(LeashError::PendingExists)), "{err}");
}

#[test]
fn owner_and_guardian_can_cancel_and_a_stranger_cannot() {
    let mut env = setup();
    let (owner, token, g) = (env.owner.insecure_clone(), env.owner_token, env.guardian.insecure_clone());

    env.propose(PendingAction::Unpause).unwrap();
    env.cancel_as(&owner, Some(token)).unwrap();
    assert!(env.config().pending.is_none());

    env.propose(PendingAction::Unpause).unwrap();
    let stranger = Keypair::new();
    env.svm.airdrop(&stranger.pubkey(), SOL).unwrap();
    let err = env.cancel_as(&stranger, None).unwrap_err();
    assert!(err.contains(&code(LeashError::NotOwnerOrGuardian)), "{err}");
    env.cancel_as(&g, None).unwrap();

    env.after_timelock();
    let err = env.execute(None).unwrap_err();
    assert!(err.contains(&code(LeashError::NoPending)), "{err}");
}

#[test]
fn agent_cannot_propose() {
    let mut env = setup();
    let (agent, token) = (env.agent.insecure_clone(), env.owner_token);
    let err = env
        .owner_ix(&agent, token, leash::instruction::Propose { action: PendingAction::Unpause }.data())
        .unwrap_err();
    assert!(err.contains(&code(LeashError::NotOwner)), "{err}");
}

// ---------- FR-15 and attack scenarios A8, A9 ----------

#[test]
fn queued_withdraw_is_void_after_the_nft_is_sold() {
    // A9: owner queues a withdraw, then sells the NFT.
    let mut env = setup();
    let to = Pubkey::new_unique();
    env.propose(PendingAction::Withdraw { amount: SOL, to }).unwrap();
    let buyer = Keypair::new();
    env.svm.airdrop(&buyer.pubkey(), SOL).unwrap();
    let buyer_token = env.move_nft_to(&buyer);
    env.after_timelock();

    let err = env.execute_as(&buyer, buyer_token, Some(to)).unwrap_err();
    assert!(err.contains(&code(LeashError::OwnerChanged)), "{err}");
    // The seller no longer holds the NFT.
    let err = env.execute(Some(to)).unwrap_err();
    assert!(err.contains(&code(LeashError::NotOwner)), "{err}");
    assert_eq!(env.balance(&to), 0);
}

#[test]
fn guardian_stops_a_withdraw_queued_with_a_stolen_nft() {
    // A8: an attacker takes the NFT and queues a withdraw to themselves.
    let mut env = setup();
    let attacker = Keypair::new();
    env.svm.airdrop(&attacker.pubkey(), SOL).unwrap();
    let attacker_token = env.move_nft_to(&attacker);
    let data = leash::instruction::Propose {
        action: PendingAction::Withdraw { amount: 5 * SOL, to: attacker.pubkey() },
    }
    .data();
    env.owner_ix(&attacker, attacker_token, data).unwrap();

    let g = env.guardian.insecure_clone();
    env.cancel_as(&g, None).unwrap();
    env.after_timelock();
    let before = env.balance(&env.vault);
    assert!(env.execute_as(&attacker, attacker_token, Some(attacker.pubkey())).is_err());
    assert_eq!(env.balance(&env.vault), before); // the attacker only paid a fee
}
