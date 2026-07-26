use borsh::BorshDeserialize;
use solana_program::{
    account_info::{AccountInfo, next_account_info},
    entrypoint::ProgramResult,
    program_error::ProgramError,
    pubkey::Pubkey,
};
use solana_program_pack::Pack;
use spl_token_interface;

use super::lib;
use crate::constants;
use crate::state::Pool;

pub fn remove_liquidity(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    fee: u16,
    shares: u64,
    min_amount_a: u64,
    min_amount_b: u64,
    pool_bump: u8,
    mint_pool_bump: u8,
) -> ProgramResult {
    let accounts_iter = &mut accounts.iter();

    let payer = next_account_info(accounts_iter)?;
    let pool = next_account_info(accounts_iter)?;
    let mint_a = next_account_info(accounts_iter)?;
    let mint_b = next_account_info(accounts_iter)?;
    let pool_a = next_account_info(accounts_iter)?;
    let pool_b = next_account_info(accounts_iter)?;
    let mint_pool = next_account_info(accounts_iter)?;
    let payer_a = next_account_info(accounts_iter)?;
    let payer_b = next_account_info(accounts_iter)?;
    let payer_liq = next_account_info(accounts_iter)?;
    let token_program = next_account_info(accounts_iter)?;

    // Verify payer is signer
    if !payer.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }

    // Verify provided pool PDA matches the one calculated by lib::get_pool_pda
    if lib::get_pool_pda(program_id, mint_a.key, mint_b.key, fee, pool_bump)? != *pool.key {
        return Err(ProgramError::InvalidAccountData);
    }

    // Verify provided mint_pool PDA matches the one calculated by lib::get_mint_pool_pda
    if lib::get_mint_pool_pda(program_id, mint_a.key, mint_b.key, fee, mint_pool_bump)? != *mint_pool.key {
        return Err(ProgramError::InvalidAccountData);
    }

    // Get Pool state
    let pool_state = Pool::try_from_slice(&pool.data.borrow())?;

    // Verify Pool state mint_a = mint_a from accounts_iter
    if pool_state.mint_a != *mint_a.key {
        return Err(ProgramError::InvalidAccountData);
    }

    // Verify Pool state mint_b = mint_b from accounts_iter
    if pool_state.mint_b != *mint_b.key {
        return Err(ProgramError::InvalidAccountData);
    }

    // Get pool_a and pool_b amounts
    let pool_a_amount = lib::get_token_balance(pool_a)?;
    let pool_b_amount = lib::get_token_balance(pool_b)?;

    // Get mint_pool supply
    let mint_pool_supply = lib::get_supply(mint_pool)?;

    // Calculate amounts of token A and B to withdraw
    let amount_a_withdraw = shares * pool_a_amount / mint_pool_supply;
    let amount_b_withdraw = shares * pool_b_amount / mint_pool_supply;

    // Check amounts to withdraw are greater or equal to minimum specified by user
    if amount_a_withdraw < min_amount_a || amount_b_withdraw < min_amount_b {
        return Err(ProgramError::InvalidAccountData);
    }

    // Burn LP tokens from payer
    lib::burn(token_program, mint_pool, payer_liq, payer, shares)?;

    // get pda pool signer seeds for transfer_from_pool
    let signer_seeds = &[
        constants::POOL_AUTH,
        mint_a.key.as_ref(),
        mint_b.key.as_ref(),
        &fee.to_le_bytes(),
        &[pool_bump],
    ];
    // Transfer token A from pool to payer
    lib::transfer_from_pool(
        token_program,
        pool_a,
        payer_a,
        pool,
        amount_a_withdraw,
        signer_seeds,
    )?;

    // Transfer token B from pool to payer
    lib::transfer_from_pool(
        token_program,
        pool_b,
        payer_b,
        pool,
        amount_b_withdraw,
        signer_seeds,
    )?;

    Ok(())
}
