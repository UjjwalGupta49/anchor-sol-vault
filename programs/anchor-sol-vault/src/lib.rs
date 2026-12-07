use anchor_lang::prelude::*;
use anchor_lang::system_program::{transfer, Transfer};

declare_id!("EiFF17pHHF7M55RYv9LPkcRFv2VxXuBAAC8JN7L9PyRN");

#[program]
pub mod anchor_sol_vault {
    use super::*;

    pub fn initialize(ctx: Context<Initialize>) -> Result<()> {
        ctx.accounts.state.set_inner(VaultState {
            owner: ctx.accounts.owner.key(),
            state_bump: ctx.bumps.state,
            vault_bump: ctx.bumps.vault,
        });
        Ok(())
    }

    pub fn deposit(ctx: Context<Funds>, amount: u64) -> Result<()> {
        require!(amount > 0, VaultError::ZeroAmount);
        let accounts = Transfer {
            from: ctx.accounts.owner.to_account_info(),
            to: ctx.accounts.vault.to_account_info(),
        };
        transfer(CpiContext::new(System::id(), accounts), amount)
    }

    pub fn withdraw(ctx: Context<Funds>, amount: u64) -> Result<()> {
        require!(amount > 0, VaultError::ZeroAmount);
        let a = ctx.accounts;
        require!(
            amount <= a.vault.lamports(),
            VaultError::InsufficientVaultBalance
        );
        pay_from_vault(&a.vault, &a.owner, &a.state, amount)
    }

    pub fn close(ctx: Context<Close>) -> Result<()> {
        let a = ctx.accounts;
        pay_from_vault(&a.vault, &a.owner, &a.state, a.vault.lamports())
    }
}

fn pay_from_vault<'info>(
    vault: &SystemAccount<'info>,
    owner: &Signer<'info>,
    state: &Account<'info, VaultState>,
    amount: u64,
) -> Result<()> {
    let state_key = state.key();
    let seeds: &[&[u8]] = &[b"vault", state_key.as_ref(), &[state.vault_bump]];
    let accounts = Transfer {
        from: vault.to_account_info(),
        to: owner.to_account_info(),
    };
    transfer(
        CpiContext::new(System::id(), accounts).with_signer(&[seeds]),
        amount,
    )
}

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(
        init,
        payer = owner,
        space = 8 + VaultState::INIT_SPACE,
        seeds = [b"state", owner.key().as_ref()],
        bump
    )]
    pub state: Account<'info, VaultState>,
    #[account(seeds = [b"vault", state.key().as_ref()], bump)]
    pub vault: SystemAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct Funds<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(
        has_one = owner,
        seeds = [b"state", owner.key().as_ref()],
        bump = state.state_bump
    )]
    pub state: Account<'info, VaultState>,
    #[account(mut, seeds = [b"vault", state.key().as_ref()], bump = state.vault_bump)]
    pub vault: SystemAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct Close<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(
        mut,
        close = owner,
        has_one = owner,
        seeds = [b"state", owner.key().as_ref()],
        bump = state.state_bump
    )]
    pub state: Account<'info, VaultState>,
    #[account(mut, seeds = [b"vault", state.key().as_ref()], bump = state.vault_bump)]
    pub vault: SystemAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[account]
#[derive(InitSpace)]
pub struct VaultState {
    pub owner: Pubkey,
    pub state_bump: u8,
    pub vault_bump: u8,
}

#[error_code]
pub enum VaultError {
    #[msg("Amount must be greater than zero")]
    ZeroAmount,
    #[msg("Vault does not hold enough lamports")]
    InsufficientVaultBalance,
}
