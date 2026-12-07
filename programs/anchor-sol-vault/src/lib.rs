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
        let accounts = Transfer {
            from: ctx.accounts.owner.to_account_info(),
            to: ctx.accounts.vault.to_account_info(),
        };
        transfer(CpiContext::new(System::id(), accounts), amount)
    }

    pub fn withdraw(ctx: Context<Funds>, amount: u64) -> Result<()> {
        let state_key = ctx.accounts.state.key();
        let seeds: &[&[u8]] = &[b"vault", state_key.as_ref(), &[ctx.accounts.state.vault_bump]];
        let accounts = Transfer {
            from: ctx.accounts.vault.to_account_info(),
            to: ctx.accounts.owner.to_account_info(),
        };
        transfer(
            CpiContext::new(System::id(), accounts).with_signer(&[seeds]),
            amount,
        )
    }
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

#[account]
#[derive(InitSpace)]
pub struct VaultState {
    pub owner: Pubkey,
    pub state_bump: u8,
    pub vault_bump: u8,
}
