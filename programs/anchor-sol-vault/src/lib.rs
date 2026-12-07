use anchor_lang::prelude::*;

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

#[account]
#[derive(InitSpace)]
pub struct VaultState {
    pub owner: Pubkey,
    pub state_bump: u8,
    pub vault_bump: u8,
}
