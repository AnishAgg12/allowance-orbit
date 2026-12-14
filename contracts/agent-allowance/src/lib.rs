#![no_std]
//! AllowanceOrbit — an allowance vault for AI agents on Stellar.
//!
//! The problem: agent payments (x402 / MPP) are live, but handing an agent a
//! raw wallet key means one prompt injection can drain it. AllowanceOrbit
//! flips custody: the owner funds a Soroban vault and grants each agent a
//! bounded allowance — per-transaction cap, daily cap, expiry, and an
//! optional recipient allowlist. The agent can pay for services autonomously,
//! but the contract, not the agent's good behaviour, enforces the limits.
//! The owner can pause or revoke instantly and withdraw unspent funds.

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, symbol_short, token, Address, Env,
    Symbol, Vec,
};

const DAY_SECONDS: u64 = 86_400;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    NotInitialized = 1,
    InvalidAmount = 2,
    InvalidLimit = 3,
    Paused = 4,
    AgentNotFound = 5,
    AgentExpired = 6,
    PerTxLimitExceeded = 7,
    DailyLimitExceeded = 8,
    RecipientNotAllowed = 9,
    InsufficientVaultBalance = 10,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentConfig {
    pub per_tx_limit: i128,
    pub daily_limit: i128,
    /// Unix timestamp after which the agent may no longer pay. 0 = no expiry.
    pub expires_at: u64,
    /// If non-empty, the agent may only pay these addresses.
    pub recipients: Vec<Address>,
    pub spent_today: i128,
    pub last_spent_day: u64,
    pub total_spent: i128,
    pub payments: u64,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Owner,
    Token,
    Paused,
    Agent(Address),
}

#[contract]
pub struct AgentAllowance;

#[contractimpl]
impl AgentAllowance {
    /// Deploy-time initialisation. `token` is any SEP-41 token contract,
    /// e.g. the native XLM Stellar Asset Contract.
    pub fn __constructor(env: Env, owner: Address, token: Address) {
        env.storage().instance().set(&DataKey::Owner, &owner);
        env.storage().instance().set(&DataKey::Token, &token);
        env.storage().instance().set(&DataKey::Paused, &false);
    }

    /// Fund the vault. Anyone may deposit; only the owner can withdraw or
    /// grant allowances, so topping up is safe to delegate.
    pub fn deposit(env: Env, from: Address, amount: i128) -> Result<(), Error> {
        from.require_auth();
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let token = Self::token_client(&env)?;
        token.transfer(&from, &env.current_contract_address(), &amount);
        env.events()
            .publish((symbol_short!("deposit"), from), amount);
        Ok(())
    }

    /// Grant or update an agent's allowance. Owner only.
    /// Re-granting preserves the agent's spend counters, so updating limits
    /// mid-day cannot reset the daily cap.
    pub fn set_agent(
        env: Env,
        agent: Address,
        per_tx_limit: i128,
        daily_limit: i128,
        expires_at: u64,
        recipients: Vec<Address>,
    ) -> Result<(), Error> {
        Self::require_owner(&env)?;
        if per_tx_limit <= 0 || daily_limit <= 0 || per_tx_limit > daily_limit {
            return Err(Error::InvalidLimit);
        }
        let key = DataKey::Agent(agent.clone());
        let (spent_today, last_spent_day, total_spent, payments) =
            match env.storage().persistent().get::<_, AgentConfig>(&key) {
                Some(old) => (
                    old.spent_today,
                    old.last_spent_day,
                    old.total_spent,
                    old.payments,
                ),
                None => (0, 0, 0, 0),
            };
        let config = AgentConfig {
            per_tx_limit,
            daily_limit,
            expires_at,
            recipients,
            spent_today,
            last_spent_day,
            total_spent,
            payments,
        };
        env.storage().persistent().set(&key, &config);
        env.events().publish(
            (symbol_short!("set_agent"), agent),
            (per_tx_limit, daily_limit, expires_at),
        );
        Ok(())
    }

    /// Remove an agent's allowance entirely. Owner only.
    pub fn revoke_agent(env: Env, agent: Address) -> Result<(), Error> {
        Self::require_owner(&env)?;
        env.storage()
            .persistent()
            .remove(&DataKey::Agent(agent.clone()));
        env.events().publish((symbol_short!("revoke"), agent), ());
        Ok(())
    }

    /// Emergency stop: blocks all agent payments until unpaused. Owner only.
    pub fn set_paused(env: Env, paused: bool) -> Result<(), Error> {
        Self::require_owner(&env)?;
        env.storage().instance().set(&DataKey::Paused, &paused);
        env.events().publish((symbol_short!("paused"),), paused);
        Ok(())
    }

    /// The agent pays a service. This is the only function an agent can call
    /// to move funds, and every limit is checked before the transfer.
    /// Returns the agent's remaining daily allowance after this payment.
    pub fn pay(
        env: Env,
        agent: Address,
        recipient: Address,
        amount: i128,
        service: Symbol,
    ) -> Result<i128, Error> {
        agent.require_auth();
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        if Self::paused(env.clone()) {
            return Err(Error::Paused);
        }
        let key = DataKey::Agent(agent.clone());
        let mut config = env
            .storage()
            .persistent()
            .get::<_, AgentConfig>(&key)
            .ok_or(Error::AgentNotFound)?;

        let now = env.ledger().timestamp();
        if config.expires_at != 0 && now > config.expires_at {
            return Err(Error::AgentExpired);
        }
        if amount > config.per_tx_limit {
            return Err(Error::PerTxLimitExceeded);
        }
        if !config.recipients.is_empty() && !config.recipients.contains(&recipient) {
            return Err(Error::RecipientNotAllowed);
        }

        let today = now / DAY_SECONDS;
        if config.last_spent_day != today {
            config.last_spent_day = today;
            config.spent_today = 0;
        }
        if config.spent_today + amount > config.daily_limit {
            return Err(Error::DailyLimitExceeded);
        }

        let token = Self::token_client(&env)?;
        if token.balance(&env.current_contract_address()) < amount {
            return Err(Error::InsufficientVaultBalance);
        }

        config.spent_today += amount;
        config.total_spent += amount;
        config.payments += 1;
        let remaining = config.daily_limit - config.spent_today;
        env.storage().persistent().set(&key, &config);

        token.transfer(&env.current_contract_address(), &recipient, &amount);
        env.events().publish(
            (symbol_short!("pay"), agent, service),
            (recipient, amount, remaining),
        );
        Ok(remaining)
    }

    /// Withdraw unspent funds. Owner only.
    pub fn withdraw(env: Env, to: Address, amount: i128) -> Result<(), Error> {
        Self::require_owner(&env)?;
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let token = Self::token_client(&env)?;
        if token.balance(&env.current_contract_address()) < amount {
            return Err(Error::InsufficientVaultBalance);
        }
        token.transfer(&env.current_contract_address(), &to, &amount);
        env.events()
            .publish((symbol_short!("withdraw"), to), amount);
        Ok(())
    }

    pub fn owner(env: Env) -> Result<Address, Error> {
        env.storage()
            .instance()
            .get(&DataKey::Owner)
            .ok_or(Error::NotInitialized)
    }

    pub fn token(env: Env) -> Result<Address, Error> {
        env.storage()
            .instance()
            .get(&DataKey::Token)
            .ok_or(Error::NotInitialized)
    }

    pub fn paused(env: Env) -> bool {
        env.storage()
            .instance()
            .get(&DataKey::Paused)
            .unwrap_or(false)
    }

    pub fn vault_balance(env: Env) -> Result<i128, Error> {
        Ok(Self::token_client(&env)?.balance(&env.current_contract_address()))
    }

    pub fn get_agent(env: Env, agent: Address) -> Option<AgentConfig> {
        env.storage().persistent().get(&DataKey::Agent(agent))
    }

    /// Remaining daily allowance right now (accounts for day rollover).
    pub fn remaining_today(env: Env, agent: Address) -> Result<i128, Error> {
        let config = Self::get_agent(env.clone(), agent).ok_or(Error::AgentNotFound)?;
        let today = env.ledger().timestamp() / DAY_SECONDS;
        if config.last_spent_day != today {
            Ok(config.daily_limit)
        } else {
            Ok(config.daily_limit - config.spent_today)
        }
    }

    fn require_owner(env: &Env) -> Result<Address, Error> {
        let owner: Address = env
            .storage()
            .instance()
            .get(&DataKey::Owner)
            .ok_or(Error::NotInitialized)?;
        owner.require_auth();
        Ok(owner)
    }

    fn token_client(env: &Env) -> Result<token::Client<'_>, Error> {
        let token: Address = env
            .storage()
            .instance()
            .get(&DataKey::Token)
            .ok_or(Error::NotInitialized)?;
        Ok(token::Client::new(env, &token))
    }
}

#[cfg(test)]
mod test;
