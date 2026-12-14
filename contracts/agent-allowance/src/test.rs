#![cfg(test)]

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{StellarAssetClient, TokenClient},
    Address, Env, Vec,
};

const XLM: i128 = 10_000_000; // 1 XLM in stroops

struct Fixture {
    env: Env,
    owner: Address,
    agent: Address,
    service: Address,
    token: Address,
    vault: AgentAllowanceClient<'static>,
}

fn setup() -> Fixture {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1_700_000_000);

    let owner = Address::generate(&env);
    let agent = Address::generate(&env);
    let service = Address::generate(&env);

    let token_admin = Address::generate(&env);
    let token = env
        .register_stellar_asset_contract_v2(token_admin.clone())
        .address();
    StellarAssetClient::new(&env, &token).mint(&owner, &(1_000 * XLM));

    let vault_id = env.register(AgentAllowance, (owner.clone(), token.clone()));
    let vault = AgentAllowanceClient::new(&env, &vault_id);

    vault.deposit(&owner, &(100 * XLM));
    // Agent may spend at most 2 XLM per payment, 5 XLM per day, only to
    // the approved service address, for the next 7 days.
    let mut recipients = Vec::new(&env);
    recipients.push_back(service.clone());
    vault.set_agent(
        &agent,
        &(2 * XLM),
        &(5 * XLM),
        &(1_700_000_000 + 7 * DAY_SECONDS),
        &recipients,
    );

    Fixture {
        env,
        owner,
        agent,
        service,
        token,
        vault,
    }
}

#[test]
fn agent_pays_within_limits() {
    let f = setup();
    let remaining = f.vault.pay(
        &f.agent,
        &f.service,
        &(15 * XLM / 10),
        &symbol_short!("api"),
    );
    assert_eq!(remaining, 35 * XLM / 10);
    assert_eq!(
        TokenClient::new(&f.env, &f.token).balance(&f.service),
        15 * XLM / 10
    );
    assert_eq!(f.vault.vault_balance(), 100 * XLM - 15 * XLM / 10);
}

#[test]
fn per_tx_limit_blocks_prompt_injection_drain() {
    let f = setup();
    // A hijacked agent tries to send the whole vault in one payment.
    let result = f.vault.try_pay(
        &f.agent,
        &f.service,
        &(100 * XLM),
        &symbol_short!("api"),
    );
    assert_eq!(result, Err(Ok(Error::PerTxLimitExceeded)));
}

#[test]
fn daily_limit_and_rollover() {
    let f = setup();
    f.vault.pay(&f.agent, &f.service, &(2 * XLM), &symbol_short!("api"));
    f.vault.pay(&f.agent, &f.service, &(2 * XLM), &symbol_short!("api"));
    // 4 of 5 XLM spent; another 2 XLM would exceed the daily cap.
    let result = f.vault.try_pay(&f.agent, &f.service, &(2 * XLM), &symbol_short!("api"));
    assert_eq!(result, Err(Ok(Error::DailyLimitExceeded)));
    assert_eq!(f.vault.remaining_today(&f.agent), XLM);

    // Next day the allowance resets.
    f.env.ledger().set_timestamp(1_700_000_000 + DAY_SECONDS);
    assert_eq!(f.vault.remaining_today(&f.agent), 5 * XLM);
    f.vault.pay(&f.agent, &f.service, &(2 * XLM), &symbol_short!("api"));
}

#[test]
fn recipient_allowlist_enforced() {
    let f = setup();
    let attacker = Address::generate(&f.env);
    let result = f.vault.try_pay(&f.agent, &attacker, &XLM, &symbol_short!("api"));
    assert_eq!(result, Err(Ok(Error::RecipientNotAllowed)));
}

#[test]
fn expiry_pause_and_revoke() {
    let f = setup();
    f.vault.set_paused(&true);
    let result = f.vault.try_pay(&f.agent, &f.service, &XLM, &symbol_short!("api"));
    assert_eq!(result, Err(Ok(Error::Paused)));
    f.vault.set_paused(&false);

    f.env
        .ledger()
        .set_timestamp(1_700_000_000 + 8 * DAY_SECONDS);
    let result = f.vault.try_pay(&f.agent, &f.service, &XLM, &symbol_short!("api"));
    assert_eq!(result, Err(Ok(Error::AgentExpired)));

    f.vault.revoke_agent(&f.agent);
    assert_eq!(f.vault.get_agent(&f.agent), None);
}

#[test]
fn regrant_does_not_reset_daily_spend() {
    let f = setup();
    f.vault.pay(&f.agent, &f.service, &(2 * XLM), &symbol_short!("api"));
    // Owner raises limits mid-day; spent_today must be preserved.
    let mut recipients = Vec::new(&f.env);
    recipients.push_back(f.service.clone());
    f.vault.set_agent(
        &f.agent,
        &(3 * XLM),
        &(6 * XLM),
        &(1_700_000_000 + 7 * DAY_SECONDS),
        &recipients,
    );
    assert_eq!(f.vault.remaining_today(&f.agent), 4 * XLM);
}

#[test]
fn owner_withdraws_unspent() {
    let f = setup();
    f.vault.pay(&f.agent, &f.service, &XLM, &symbol_short!("api"));
    f.vault.withdraw(&f.owner, &(99 * XLM));
    assert_eq!(f.vault.vault_balance(), 0);
}
