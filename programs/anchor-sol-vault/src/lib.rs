use anchor_lang::prelude::*;

declare_id!("EiFF17pHHF7M55RYv9LPkcRFv2VxXuBAAC8JN7L9PyRN");

#[program]
pub mod anchor_sol_vault {}

#[account]
#[derive(InitSpace)]
pub struct VaultState {
    pub owner: Pubkey,
    pub state_bump: u8,
    pub vault_bump: u8,
}
