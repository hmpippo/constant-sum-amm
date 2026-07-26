use borsh::BorshDeserialize;
use solana_program::{
    account_info::{AccountInfo, next_account_info},
    entrypoint::ProgramResult,
    program_error::ProgramError,
    pubkey::Pubkey,
};

use super::lib;
use crate::constants;
use crate::state::Pool;

pub fn swap(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    fee: u16,
    a_for_b: bool,
    amount_in: u64,
    min_amount_out: u64,
    pool_bump: u8,
) -> ProgramResult {
    let accounts_iter = &mut accounts.iter();

    let payer = next_account_info(accounts_iter)?;
    let pool = next_account_info(accounts_iter)?;
    let mint_a = next_account_info(accounts_iter)?;
    let mint_b = next_account_info(accounts_iter)?;
    let pool_a = next_account_info(accounts_iter)?;
    let pool_b = next_account_info(accounts_iter)?;
    let payer_a = next_account_info(accounts_iter)?;
    let payer_b = next_account_info(accounts_iter)?;
    let token_program = next_account_info(accounts_iter)?;

    // Verify payer is signer
    if !payer.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }

    // Verify provided pool PDA matches the one calculated by lib::get_pool_pda
    if lib::get_pool_pda(program_id, mint_a.key, mint_b.key, fee, pool_bump)? != *pool.key {
        return Err(ProgramError::InvalidArgument);
    }

    // Get Pool state
    let pool_state = Pool::try_from_slice(&pool.data.borrow())?;

    // Verify Pool state mint_a = mint_a from accounts_iter
    if pool_state.mint_a != *mint_a.key {
        return Err(ProgramError::InvalidArgument);
    }

    // Verify Pool state mint_b = mint_b from accounts_iter
    if pool_state.mint_b != *mint_b.key {
        return Err(ProgramError::InvalidArgument);
    }

    // Calculate amount out with fee
    let amount_out = amount_in - (fee as u64);

    // Check amount out is >= minimum amount specified by payer
    if amount_out < min_amount_out {
        return Err(ProgramError::InvalidArgument);
    }

    // Determine swap direction
    let (payer_input, payer_output, pool_input, pool_output) = if a_for_b {
        (payer_a, payer_b, pool_b, pool_a)
    } else {
        (payer_b, payer_a, pool_a, pool_b)
    };

    // Transfer token from payer to pool
    lib::transfer(token_program, payer_input, pool_output, payer, amount_in)?;

    // Transfer token from pool to payer
    let signer_seeds = &[
        constants::POOL_AUTH,
        mint_a.key.as_ref(),
        mint_b.key.as_ref(),
        &fee.to_le_bytes(),
        &[pool_bump],
    ];
    lib::transfer_from_pool(token_program, pool_input, payer_output, pool, amount_out, signer_seeds)?;

    Ok(())
}
