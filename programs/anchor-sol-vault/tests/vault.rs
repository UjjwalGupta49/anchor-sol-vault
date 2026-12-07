use {
    anchor_lang::{
        prelude::Pubkey,
        solana_program::{instruction::Instruction, system_program},
        AccountDeserialize, InstructionData, ToAccountMetas,
    },
    anchor_sol_vault::VaultState,
    litesvm::{types::TransactionResult, LiteSVM},
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::{versioned::VersionedTransaction, InstructionError, TransactionError},
};

const LAMPORTS_PER_SOL: u64 = 1_000_000_000;

struct Ctx {
    svm: LiteSVM,
    owner: Keypair,
    state: Pubkey,
    vault: Pubkey,
}

fn pdas(owner: &Pubkey) -> (Pubkey, u8, Pubkey, u8) {
    let program_id = anchor_sol_vault::id();
    let (state, state_bump) =
        Pubkey::find_program_address(&[b"state", owner.as_ref()], &program_id);
    let (vault, vault_bump) =
        Pubkey::find_program_address(&[b"vault", state.as_ref()], &program_id);
    (state, state_bump, vault, vault_bump)
}

fn send(svm: &mut LiteSVM, ix: Instruction, signer: &Keypair) -> TransactionResult {
    let blockhash = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[ix], Some(&signer.pubkey()), &blockhash);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[signer]).unwrap();
    let res = svm.send_transaction(tx);
    svm.expire_blockhash();
    res
}

fn setup() -> Ctx {
    let mut svm = LiteSVM::new();
    let bytes = include_bytes!(concat!(
        env!("CARGO_TARGET_TMPDIR"),
        "/../deploy/anchor_sol_vault.so"
    ));
    svm.add_program(anchor_sol_vault::id(), bytes).unwrap();
    let owner = Keypair::new();
    svm.airdrop(&owner.pubkey(), 10 * LAMPORTS_PER_SOL).unwrap();
    let (state, _, vault, _) = pdas(&owner.pubkey());
    Ctx { svm, owner, state, vault }
}

fn initialize_ix(owner: &Pubkey) -> Instruction {
    let (state, _, vault, _) = pdas(owner);
    Instruction::new_with_bytes(
        anchor_sol_vault::id(),
        &anchor_sol_vault::instruction::Initialize {}.data(),
        anchor_sol_vault::accounts::Initialize {
            owner: *owner,
            state,
            vault,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    )
}

#[test]
fn initialize_stores_owner_and_canonical_bumps() {
    let mut c = setup();
    send(&mut c.svm, initialize_ix(&c.owner.pubkey()), &c.owner).unwrap();

    let (_, state_bump, _, vault_bump) = pdas(&c.owner.pubkey());
    let account = c.svm.get_account(&c.state).unwrap();
    let state = VaultState::try_deserialize(&mut account.data.as_slice()).unwrap();
    assert_eq!(state.owner, c.owner.pubkey());
    assert_eq!(state.state_bump, state_bump);
    assert_eq!(state.vault_bump, vault_bump);
    assert_eq!(c.svm.get_balance(&c.vault).unwrap_or(0), 0);
}

fn deposit_ix(owner: &Pubkey, amount: u64) -> Instruction {
    let (state, _, vault, _) = pdas(owner);
    Instruction::new_with_bytes(
        anchor_sol_vault::id(),
        &anchor_sol_vault::instruction::Deposit { amount }.data(),
        anchor_sol_vault::accounts::Funds {
            owner: *owner,
            state,
            vault,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    )
}

fn initialized() -> Ctx {
    let mut c = setup();
    send(&mut c.svm, initialize_ix(&c.owner.pubkey()), &c.owner).unwrap();
    c
}

#[test]
fn deposit_moves_exactly_one_sol_into_vault() {
    let mut c = initialized();
    let owner_before = c.svm.get_balance(&c.owner.pubkey()).unwrap();

    let res = send(&mut c.svm, deposit_ix(&c.owner.pubkey(), LAMPORTS_PER_SOL), &c.owner).unwrap();

    assert_eq!(c.svm.get_balance(&c.vault).unwrap(), LAMPORTS_PER_SOL);
    assert_eq!(
        c.svm.get_balance(&c.owner.pubkey()).unwrap(),
        owner_before - LAMPORTS_PER_SOL - res.fee
    );
}

fn withdraw_ix(signer: &Pubkey, state_owner: &Pubkey, amount: u64) -> Instruction {
    let (state, _, vault, _) = pdas(state_owner);
    Instruction::new_with_bytes(
        anchor_sol_vault::id(),
        &anchor_sol_vault::instruction::Withdraw { amount }.data(),
        anchor_sol_vault::accounts::Funds {
            owner: *signer,
            state,
            vault,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    )
}

fn funded() -> Ctx {
    let mut c = initialized();
    send(&mut c.svm, deposit_ix(&c.owner.pubkey(), LAMPORTS_PER_SOL), &c.owner).unwrap();
    c
}

#[test]
fn owner_withdraws_part_of_vault() {
    let mut c = funded();
    let owner_before = c.svm.get_balance(&c.owner.pubkey()).unwrap();
    let amount = 400_000_000;

    let ix = withdraw_ix(&c.owner.pubkey(), &c.owner.pubkey(), amount);
    let res = send(&mut c.svm, ix, &c.owner).unwrap();

    assert_eq!(c.svm.get_balance(&c.vault).unwrap(), LAMPORTS_PER_SOL - amount);
    assert_eq!(
        c.svm.get_balance(&c.owner.pubkey()).unwrap(),
        owner_before + amount - res.fee
    );
}

fn close_ix(owner: &Pubkey) -> Instruction {
    let (state, _, vault, _) = pdas(owner);
    Instruction::new_with_bytes(
        anchor_sol_vault::id(),
        &anchor_sol_vault::instruction::Close {}.data(),
        anchor_sol_vault::accounts::Close {
            owner: *owner,
            state,
            vault,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    )
}

#[test]
fn close_returns_everything_and_deletes_state() {
    let mut c = funded();
    let owner_before = c.svm.get_balance(&c.owner.pubkey()).unwrap();
    let state_rent = c.svm.get_balance(&c.state).unwrap();

    let res = send(&mut c.svm, close_ix(&c.owner.pubkey()), &c.owner).unwrap();

    assert_eq!(
        c.svm.get_balance(&c.owner.pubkey()).unwrap(),
        owner_before + LAMPORTS_PER_SOL + state_rent - res.fee
    );
    assert_eq!(c.svm.get_balance(&c.vault).unwrap_or(0), 0);
    assert!(c.svm.get_account(&c.state).map_or(true, |a| a.lamports == 0));
}

fn custom_error(res: TransactionResult) -> (u32, Vec<String>, u64) {
    let failed = res.unwrap_err();
    match failed.err {
        TransactionError::InstructionError(0, InstructionError::Custom(code)) => {
            (code, failed.meta.logs, failed.meta.fee)
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

fn assert_logged(logs: &[String], needle: &str) {
    assert!(logs.iter().any(|l| l.contains(needle)), "{needle} not in {logs:#?}");
}

#[test]
fn withdraw_more_than_balance_fails_with_insufficient_vault_balance() {
    let mut c = funded();
    let ix = withdraw_ix(&c.owner.pubkey(), &c.owner.pubkey(), LAMPORTS_PER_SOL + 1);

    let (code, logs, _) = custom_error(send(&mut c.svm, ix, &c.owner));

    assert_eq!(code, 6001);
    assert_logged(&logs, "Error Code: InsufficientVaultBalance");
    assert_eq!(c.svm.get_balance(&c.vault).unwrap(), LAMPORTS_PER_SOL);
}

#[test]
fn zero_amount_fails_with_zero_amount() {
    let mut c = funded();
    let owner = c.owner.pubkey();

    for ix in [deposit_ix(&owner, 0), withdraw_ix(&owner, &owner, 0)] {
        let (code, logs, _) = custom_error(send(&mut c.svm, ix, &c.owner));
        assert_eq!(code, 6000);
        assert_logged(&logs, "Error Code: ZeroAmount");
    }
    assert_eq!(c.svm.get_balance(&c.vault).unwrap(), LAMPORTS_PER_SOL);
}


#[test]
fn stranger_cannot_withdraw_from_owners_vault() {
    let mut c = funded();
    let stranger = Keypair::new();
    c.svm.airdrop(&stranger.pubkey(), LAMPORTS_PER_SOL).unwrap();
    let ix = withdraw_ix(&stranger.pubkey(), &c.owner.pubkey(), 1);

    let (code, logs, fee) = custom_error(send(&mut c.svm, ix, &stranger));

    assert_eq!(code, 2006);
    assert_logged(&logs, "caused by account: state. Error Code: ConstraintSeeds");
    assert_eq!(c.svm.get_balance(&c.vault).unwrap(), LAMPORTS_PER_SOL);
    assert_eq!(
        c.svm.get_balance(&stranger.pubkey()).unwrap(),
        LAMPORTS_PER_SOL - fee
    );
}

#[test]
fn withdraw_leaving_vault_below_rent_minimum_is_rejected_by_runtime() {
    let mut c = funded();
    let rent_min = c.svm.minimum_balance_for_rent_exemption(0);
    let ix = withdraw_ix(&c.owner.pubkey(), &c.owner.pubkey(), LAMPORTS_PER_SOL - 1);

    let failed = send(&mut c.svm, ix, &c.owner).unwrap_err();

    assert_eq!(failed.err, TransactionError::InsufficientFundsForRent { account_index: 1 });
    assert_eq!(c.svm.get_balance(&c.vault).unwrap(), LAMPORTS_PER_SOL);

    let ix = withdraw_ix(&c.owner.pubkey(), &c.owner.pubkey(), LAMPORTS_PER_SOL - rent_min);
    send(&mut c.svm, ix, &c.owner).unwrap();
    assert_eq!(c.svm.get_balance(&c.vault).unwrap(), rent_min);
}
