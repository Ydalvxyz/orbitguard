#![cfg(test)]

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{Client as TokenClient, StellarAssetClient},
    Address, BytesN, Env,
};

fn setup(
    allowlist_enabled: bool,
) -> (
    Env,
    OrbitGuardContractClient<'static>,
    Address,
    Address,
    Address,
    Address,
    TokenClient<'static>,
) {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|li| {
        li.timestamp = 1_766_300_000;
    });

    let owner = Address::generate(&env);
    let agent = Address::generate(&env);
    let merchant = Address::generate(&env);
    let token_admin = Address::generate(&env);

    let sac = env.register_stellar_asset_contract_v2(token_admin);
    let token_id = sac.address();
    let stellar_asset = StellarAssetClient::new(&env, &token_id);
    let token_client = TokenClient::new(&env, &token_id);
    stellar_asset.mint(&owner, &1_000_000_000); // 100 XLM in stroops

    let contract_id = env.register(OrbitGuardContract, ());
    let client = OrbitGuardContractClient::new(&env, &contract_id);

    // 10 XLM per tx, 25 XLM per 24h window, expires in 7 days
    client.init(
        &owner,
        &token_id,
        &agent,
        &100_000_000,
        &250_000_000,
        &86_400,
        &(1_766_300_000 + 7 * 86_400),
        &allowlist_enabled,
    );
    client.deposit(&owner, &500_000_000); // 50 XLM funded

    (env, client, owner, agent, merchant, token_id, token_client)
}

#[test]
fn test_compliant_agent_pay_and_x402_receipt_lookup() {
    let (env, client, _owner, _agent, merchant, _token_id, token_client) = setup(true);
    client.set_merchant_allowed(&merchant, &true);

    let memo = BytesN::from_array(&env, &[0x42u8; 32]);
    let receipt_id = client.agent_pay(&merchant, &50_000_000, &memo);
    assert_eq!(receipt_id, 1);
    assert_eq!(token_client.balance(&merchant), 50_000_000);
    assert_eq!(client.get_vault_balance(), 450_000_000);

    let receipt = client.get_receipt_by_memo(&memo).expect("receipt by memo");
    assert_eq!(receipt.id, 1);
    assert_eq!(receipt.amount, 50_000_000);
    assert!(!receipt.via_approval);
}

#[test]
fn test_rejects_over_per_tx_limit() {
    let (env, client, _owner, _agent, merchant, _token_id, _token_client) = setup(false);
    let memo = BytesN::from_array(&env, &[0x11u8; 32]);
    let res = client.try_agent_pay(&merchant, &100_000_001, &memo);
    assert_eq!(res, Err(Ok(OrbitError::ExceedsPerTxLimit)));
}

#[test]
fn test_rolling_window_limit_and_reset() {
    let (env, client, _owner, _agent, merchant, _token_id, _token_client) = setup(false);

    client.agent_pay(&merchant, &100_000_000, &BytesN::from_array(&env, &[1u8; 32]));
    client.agent_pay(&merchant, &100_000_000, &BytesN::from_array(&env, &[2u8; 32]));

    // 200M spent; another 60M exceeds 250M window limit
    let blocked = client.try_agent_pay(&merchant, &60_000_000, &BytesN::from_array(&env, &[3u8; 32]));
    assert_eq!(blocked, Err(Ok(OrbitError::ExceedsWindowLimit)));

    // Advance ledger past 24h window -> window resets
    env.ledger().with_mut(|li| {
        li.timestamp += 86_401;
    });
    let ok_after_reset = client.agent_pay(&merchant, &60_000_000, &BytesN::from_array(&env, &[4u8; 32]));
    assert_eq!(ok_after_reset, 3);
}

#[test]
fn test_merchant_allowlist_enforcement() {
    let (env, client, _owner, _agent, merchant, _token_id, _token_client) = setup(true);
    let memo = BytesN::from_array(&env, &[0x22u8; 32]);
    let blocked = client.try_agent_pay(&merchant, &10_000_000, &memo);
    assert_eq!(blocked, Err(Ok(OrbitError::RecipientNotAllowed)));

    client.set_merchant_allowed(&merchant, &true);
    let id = client.agent_pay(&merchant, &10_000_000, &memo);
    assert_eq!(id, 1);
}

#[test]
fn test_emergency_freeze_kill_switch() {
    let (env, client, _owner, _agent, merchant, _token_id, _token_client) = setup(false);
    client.set_frozen(&true);

    let memo = BytesN::from_array(&env, &[0x33u8; 32]);
    assert_eq!(
        client.try_agent_pay(&merchant, &10_000_000, &memo),
        Err(Ok(OrbitError::VaultFrozen))
    );

    client.set_frozen(&false);
    assert_eq!(client.agent_pay(&merchant, &10_000_000, &memo), 1);
}

#[test]
fn test_session_expiry_blocks_agent() {
    let (env, client, _owner, _agent, merchant, _token_id, _token_client) = setup(false);
    env.ledger().with_mut(|li| {
        li.timestamp += 8 * 86_400; // past 7-day expiry
    });

    let memo = BytesN::from_array(&env, &[0x55u8; 32]);
    assert_eq!(
        client.try_agent_pay(&merchant, &10_000_000, &memo),
        Err(Ok(OrbitError::SessionExpired))
    );
}

#[test]
fn test_human_in_the_loop_approval_and_rejection() {
    let (env, client, _owner, _agent, merchant, _token_id, token_client) = setup(false);
    let memo1 = BytesN::from_array(&env, &[0x66u8; 32]);
    let memo2 = BytesN::from_array(&env, &[0x77u8; 32]);

    // Escalate an over-limit spend (18 XLM > 10 XLM per_tx_limit)
    let req1 = client.request_approval(&merchant, &180_000_000, &memo1);
    assert_eq!(req1, 1);

    let receipt_id = client.approve_request(&req1);
    assert_eq!(receipt_id, 1);
    assert_eq!(token_client.balance(&merchant), 180_000_000);
    let receipt = client.get_receipt(&receipt_id).unwrap();
    assert!(receipt.via_approval);

    // Second request gets rejected by owner
    let req2 = client.request_approval(&merchant, &200_000_000, &memo2);
    client.reject_request(&req2);
    let stored = client.get_approval_request(&req2).unwrap();
    assert_eq!(stored.status, ApprovalStatus::Rejected);
    assert_eq!(
        client.try_approve_request(&req2),
        Err(Ok(OrbitError::RequestNotPending))
    );
}

#[test]
fn test_owner_withdraw() {
    let (_env, client, owner, _agent, _merchant, _token_id, token_client) = setup(false);
    let before = token_client.balance(&owner);
    let remaining = client.withdraw(&owner, &200_000_000);
    assert_eq!(remaining, 300_000_000);
    assert_eq!(token_client.balance(&owner), before + 200_000_000);
}
