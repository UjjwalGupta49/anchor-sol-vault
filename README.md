Built December 2026.

# anchor-sol-vault

Each user gets their own SOL vault. The vault is a PDA, so no private key exists for it.
You deposit SOL, withdraw part of it, or close the vault and get everything back.
Only the wallet that created the vault can take SOL out. The program signs for the vault with the PDA's seeds.

## Credits

This builds on three sources:

- Anchor docs, "Cross Program Invocation", section "Cross Program Invocations with PDA Signers": https://www.anchor-lang.com/docs/basics/cpi. It shows a System Program transfer from a PDA, signed with `with_signer()`.
- solana-foundation/program-examples (MIT, Copyright (c) 2026 Solana Foundation):
  - `basics/transfer-sol/anchor`: https://github.com/solana-foundation/program-examples/tree/main/basics/transfer-sol/anchor
  - `basics/pda-rent-payer/anchor`: https://github.com/solana-foundation/program-examples/tree/main/basics/pda-rent-payer/anchor

### What I changed

- One vault per user instead of one global `rent_vault` PDA.
- An owner check. The upstream rent-payer says it "omits a caller authority check for brevity". Here `has_one = owner` plus owner-derived seeds mean only the owner can withdraw or close.
- The canonical bumps are stored in `VaultState` at creation and reused later. They never come from instruction data.
- `withdraw` and `close` instructions.
- Custom errors: `ZeroAmount` and `InsufficientVaultBalance`.
- LiteSVM tests for the happy path and every failure path.
- A TypeScript client.

## Accounts

| Account | Seeds | Why it exists |
|---|---|---|
| `owner` | none (a wallet) | Signs every instruction and pays fees. Receives SOL on withdraw and close. |
| `state` (`VaultState`) | `[b"state", owner]` | Stores `owner`, `state_bump` and `vault_bump`. The owner key in the seeds gives each wallet exactly one vault. Holds data, so the program owns it. |
| `vault` | `[b"vault", state]` | Holds the SOL. It is a plain system account with no data, so the System Program can move lamports out when the program signs for it. |
| `system_program` | none | Does the actual lamport transfers. |

| Instruction | What it does |
|---|---|
| `initialize()` | Creates `state` and saves the owner and both bumps. |
| `deposit(amount)` | Moves `amount` lamports from owner to vault. |
| `withdraw(amount)` | Moves `amount` lamports from vault to owner. The program signs for the vault. |
| `close()` | Sends the whole vault balance to the owner, then closes `state` and refunds its rent. |

## How PDA signing works

A PDA has no private key, so it can't sign a transaction.
Instead, the program that derived it can sign for it during a CPI.
The program passes the seeds and bump to `with_signer`.
The runtime re-derives the address from those seeds and the calling program's ID.
If the address matches the account, that account counts as a signer for the CPI.

```rust
let seeds: &[&[u8]] = &[b"vault", state_key.as_ref(), &[state.vault_bump]];
transfer(
    CpiContext::new(System::id(), accounts).with_signer(&[seeds]),
    amount,
)
```

## Build and test

Versions used:

| Tool | Version |
|---|---|
| anchor-cli / anchor-lang | 1.2.2 |
| solana-cli (Agave) | 4.1.2 |
| rustc (host tests, from `rust-toolchain.toml`) | 1.89.0 |
| litesvm | 0.15.0 |
| Node / pnpm | 22.23.2 / 12.6.0 |

```sh
anchor build
cargo test
```

The tests load `target/deploy/anchor_sol_vault.so`, so run `anchor build` first.
Output from a fresh clone:

```
running 8 tests
test withdraw_more_than_balance_fails_with_insufficient_vault_balance ... ok
test initialize_stores_owner_and_canonical_bumps ... ok
test deposit_moves_exactly_one_sol_into_vault ... ok
test owner_withdraws_part_of_vault ... ok
test zero_amount_fails_with_zero_amount ... ok
test stranger_cannot_withdraw_from_owners_vault ... ok
test withdraw_leaving_vault_below_rent_minimum_is_rejected_by_runtime ... ok
test close_returns_everything_and_deletes_state ... ok
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s
```

On a fresh clone, `anchor build` creates a new program keypair and prints "Program ID mismatch detected". The build and tests still pass, because both use the ID in `declare_id!`. Before you deploy your own copy, run `anchor keys sync` so the source matches your keypair, then build again.

### What the tests check

1. Deposit 1 SOL. The vault gains exactly 1 SOL.
2. The owner withdraws 0.4 SOL. Both balances change by exactly that amount (plus the fee on the owner side).
3. A stranger signs `withdraw` with the owner's `state`. It fails with Anchor's `ConstraintSeeds` (error 2006) on `state`. It is `ConstraintSeeds`, not `ConstraintHasOne`, because the seeds are built from the signer's key. They don't match the owner's `state`, and that check runs first.
4. Withdrawing more than the vault holds fails with `InsufficientVaultBalance` (6001).
5. A withdraw that would leave the vault between 0 and the rent-exempt minimum fails. See below.
6. `close` returns the vault balance and the `state` rent to the owner, and `state` is gone.
7. `amount = 0` fails with `ZeroAmount` (6000) for both deposit and withdraw.

## Rent finding (test 5)

The vault starts with 1 SOL. Withdrawing 1 SOL minus 1 lamport would leave 1 lamport behind.
That is above 0 but below the rent-exempt minimum for a 0-byte account (890,880 lamports).

The program doesn't check this. The System Program transfer succeeds inside the program.
Then the runtime rejects the whole transaction when the instruction ends:

```
TransactionError::InsufficientFundsForRent { account_index: 1 }
```

Account 1 is the vault. Nothing moves. The local validator gives the same result:
"Transaction results in an account (1) with insufficient funds for rent."

Withdrawing down to exactly the rent-exempt minimum works.
Withdrawing everything is what `close` does, and a vault at 0 lamports is allowed.

## Client

The client lives in `client/vault.ts`. It reads the IDL from `target/idl/`, so run `anchor build` first.

```sh
pnpm install
pnpm vault init
pnpm vault deposit 1
pnpm vault withdraw 0.4
pnpm vault close
pnpm vault show
```

- Cluster: devnet by default. Override with `--url <rpc>` or `ANCHOR_PROVIDER_URL`.
- Wallet: `~/.config/solana/id.json` by default. Override with `--keypair <path>` or `ANCHOR_WALLET`.
- After each transaction it prints an Explorer link and the owner, state and vault balances.

I ran every command against a local `solana-test-validator` with the program loaded. Devnet demo pending.

## Disclaimer

Learning project. Unaudited. Not for production.

## Licence

MIT. See [LICENSE](LICENSE).
