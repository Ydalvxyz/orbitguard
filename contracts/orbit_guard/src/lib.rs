#![no_std]

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, symbol_short, token, Address, BytesN, Env,
};

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum OrbitError {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    VaultFrozen = 3,
    SessionExpired = 4,
    InvalidAmount = 5,
    ExceedsPerTxLimit = 6,
    ExceedsWindowLimit = 7,
    RecipientNotAllowed = 8,
    RequestNotFound = 9,
    RequestNotPending = 10,
    ArithmeticOverflow = 11,
    InvalidPolicy = 12,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ApprovalStatus {
    Pending = 0,
    Approved = 1,
    Rejected = 2,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Policy {
    pub owner: Address,
    pub token: Address,
    pub agent: Address,
    pub per_tx_limit: i128,
    pub window_limit: i128,
    pub window_seconds: u64,
    pub expires_at: u64,
    pub frozen: bool,
    pub allowlist_enabled: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SpendWindow {
    pub window_start: u64,
    pub spent_in_window: i128,
    pub total_spent: i128,
    pub tx_count: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Receipt {
    pub id: u64,
    pub agent: Address,
    pub recipient: Address,
    pub amount: i128,
    pub memo_hash: BytesN<32>,
    pub timestamp: u64,
    pub via_approval: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ApprovalRequest {
    pub id: u64,
    pub agent: Address,
    pub recipient: Address,
    pub amount: i128,
    pub memo_hash: BytesN<32>,
    pub created_at: u64,
    pub status: ApprovalStatus,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VaultCounts {
    pub receipts: u64,
    pub approvals: u64,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Policy,
    SpendWindow,
    ReceiptCount,
    ApprovalCount,
    AllowedMerchant(Address),
    Receipt(u64),
    ReceiptByMemo(BytesN<32>),
    Approval(u64),
}

const INSTANCE_TTL_THRESHOLD: u32 = 17_280; // ~1 day
const INSTANCE_TTL_BUMP: u32 = 518_400; // ~30 days

#[contract]
pub struct OrbitGuardContract;

#[contractimpl]
impl OrbitGuardContract {
    /// Initialize the OrbitGuard vault with an owner, SAC token, scoped agent key, and spending limits.
    #[allow(clippy::too_many_arguments)]
    pub fn init(
        env: Env,
        owner: Address,
        token: Address,
        agent: Address,
        per_tx_limit: i128,
        window_limit: i128,
        window_seconds: u64,
        expires_at: u64,
        allowlist_enabled: bool,
    ) -> Result<(), OrbitError> {
        if env.storage().instance().has(&DataKey::Policy) {
            return Err(OrbitError::AlreadyInitialized);
        }
        if per_tx_limit <= 0 || window_limit <= 0 || per_tx_limit > window_limit || window_seconds == 0 {
            return Err(OrbitError::InvalidPolicy);
        }

        owner.require_auth();

        let policy = Policy {
            owner: owner.clone(),
            token,
            agent: agent.clone(),
            per_tx_limit,
            window_limit,
            window_seconds,
            expires_at,
            frozen: false,
            allowlist_enabled,
        };

        let window = SpendWindow {
            window_start: env.ledger().timestamp(),
            spent_in_window: 0,
            total_spent: 0,
            tx_count: 0,
        };

        env.storage().instance().set(&DataKey::Policy, &policy);
        env.storage().instance().set(&DataKey::SpendWindow, &window);
        env.storage().instance().set(&DataKey::ReceiptCount, &0u64);
        env.storage().instance().set(&DataKey::ApprovalCount, &0u64);
        bump_instance(&env);

        env.events().publish((symbol_short!("init"), owner), agent);
        Ok(())
    }

    /// Deposit SAC tokens (e.g. native XLM, USDC, EURC) into the vault.
    pub fn deposit(env: Env, from: Address, amount: i128) -> Result<i128, OrbitError> {
        if amount <= 0 {
            return Err(OrbitError::InvalidAmount);
        }
        let policy = load_policy(&env)?;
        from.require_auth();

        let token_client = token::Client::new(&env, &policy.token);
        let contract_addr = env.current_contract_address();
        token_client.transfer(&from, &contract_addr, &amount);
        bump_instance(&env);

        let new_balance = token_client.balance(&contract_addr);
        env.events().publish((symbol_short!("deposit"), from), amount);
        Ok(new_balance)
    }

    /// Owner-only withdrawal from the vault.
    pub fn withdraw(env: Env, to: Address, amount: i128) -> Result<i128, OrbitError> {
        if amount <= 0 {
            return Err(OrbitError::InvalidAmount);
        }
        let policy = load_policy(&env)?;
        policy.owner.require_auth();

        let token_client = token::Client::new(&env, &policy.token);
        let contract_addr = env.current_contract_address();
        token_client.transfer(&contract_addr, &to, &amount);
        bump_instance(&env);

        let new_balance = token_client.balance(&contract_addr);
        env.events().publish((symbol_short!("withdraw"), to), amount);
        Ok(new_balance)
    }

    /// Owner-only update of agent session key and spending limits.
    #[allow(clippy::too_many_arguments)]
    pub fn update_policy(
        env: Env,
        agent: Address,
        per_tx_limit: i128,
        window_limit: i128,
        window_seconds: u64,
        expires_at: u64,
        allowlist_enabled: bool,
    ) -> Result<(), OrbitError> {
        if per_tx_limit <= 0 || window_limit <= 0 || per_tx_limit > window_limit || window_seconds == 0 {
            return Err(OrbitError::InvalidPolicy);
        }
        let mut policy = load_policy(&env)?;
        policy.owner.require_auth();

        policy.agent = agent.clone();
        policy.per_tx_limit = per_tx_limit;
        policy.window_limit = window_limit;
        policy.window_seconds = window_seconds;
        policy.expires_at = expires_at;
        policy.allowlist_enabled = allowlist_enabled;

        env.storage().instance().set(&DataKey::Policy, &policy);
        bump_instance(&env);
        env.events().publish((symbol_short!("pol_upd"), policy.owner), agent);
        Ok(())
    }

    /// Owner-only merchant allowlist management.
    pub fn set_merchant_allowed(env: Env, merchant: Address, allowed: bool) -> Result<(), OrbitError> {
        let policy = load_policy(&env)?;
        policy.owner.require_auth();

        env.storage()
            .persistent()
            .set(&DataKey::AllowedMerchant(merchant.clone()), &allowed);
        bump_instance(&env);
        env.events().publish((symbol_short!("allowlst"), merchant), allowed);
        Ok(())
    }

    /// Owner-only emergency kill-switch to freeze or unfreeze agent spending.
    pub fn set_frozen(env: Env, frozen: bool) -> Result<(), OrbitError> {
        let mut policy = load_policy(&env)?;
        policy.owner.require_auth();

        policy.frozen = frozen;
        env.storage().instance().set(&DataKey::Policy, &policy);
        bump_instance(&env);
        env.events().publish((symbol_short!("frozen"), policy.owner), frozen);
        Ok(())
    }

    /// Autonomous AI agent payment execution subject to deterministic on-chain guardrails.
    /// Stores a verifiable x402 payment receipt indexed by both receipt_id and memo_hash.
    pub fn agent_pay(
        env: Env,
        recipient: Address,
        amount: i128,
        memo_hash: BytesN<32>,
    ) -> Result<u64, OrbitError> {
        if amount <= 0 {
            return Err(OrbitError::InvalidAmount);
        }
        let policy = load_policy(&env)?;
        policy.agent.require_auth();

        if policy.frozen {
            return Err(OrbitError::VaultFrozen);
        }
        let now = env.ledger().timestamp();
        if policy.expires_at > 0 && now > policy.expires_at {
            return Err(OrbitError::SessionExpired);
        }
        if amount > policy.per_tx_limit {
            return Err(OrbitError::ExceedsPerTxLimit);
        }
        if policy.allowlist_enabled {
            let allowed = env
                .storage()
                .persistent()
                .get(&DataKey::AllowedMerchant(recipient.clone()))
                .unwrap_or(false);
            if !allowed {
                return Err(OrbitError::RecipientNotAllowed);
            }
        }

        let mut window: SpendWindow = env
            .storage()
            .instance()
            .get(&DataKey::SpendWindow)
            .ok_or(OrbitError::NotInitialized)?;

        if now >= window.window_start.saturating_add(policy.window_seconds) {
            window.window_start = now;
            window.spent_in_window = 0;
        }

        let next_window_spent = window
            .spent_in_window
            .checked_add(amount)
            .ok_or(OrbitError::ArithmeticOverflow)?;
        if next_window_spent > policy.window_limit {
            return Err(OrbitError::ExceedsWindowLimit);
        }

        let next_total = window
            .total_spent
            .checked_add(amount)
            .ok_or(OrbitError::ArithmeticOverflow)?;
        window.spent_in_window = next_window_spent;
        window.total_spent = next_total;
        window.tx_count = window.tx_count.saturating_add(1);

        let token_client = token::Client::new(&env, &policy.token);
        let contract_addr = env.current_contract_address();
        token_client.transfer(&contract_addr, &recipient, &amount);

        let receipt_id = store_receipt(&env, policy.agent, recipient.clone(), amount, memo_hash, now, false);
        env.storage().instance().set(&DataKey::SpendWindow, &window);
        bump_instance(&env);

        env.events().publish((symbol_short!("agt_pay"), recipient), (receipt_id, amount));
        Ok(receipt_id)
    }

    /// Agent submits an on-chain human-in-the-loop approval request for over-limit or non-allowlisted spends.
    pub fn request_approval(
        env: Env,
        recipient: Address,
        amount: i128,
        memo_hash: BytesN<32>,
    ) -> Result<u64, OrbitError> {
        if amount <= 0 {
            return Err(OrbitError::InvalidAmount);
        }
        let policy = load_policy(&env)?;
        policy.agent.require_auth();

        if policy.frozen {
            return Err(OrbitError::VaultFrozen);
        }

        let next_id = env
            .storage()
            .instance()
            .get::<_, u64>(&DataKey::ApprovalCount)
            .unwrap_or(0)
            .saturating_add(1);

        let req = ApprovalRequest {
            id: next_id,
            agent: policy.agent,
            recipient: recipient.clone(),
            amount,
            memo_hash,
            created_at: env.ledger().timestamp(),
            status: ApprovalStatus::Pending,
        };

        env.storage().persistent().set(&DataKey::Approval(next_id), &req);
        env.storage().instance().set(&DataKey::ApprovalCount, &next_id);
        bump_instance(&env);

        env.events().publish((symbol_short!("req_aprv"), recipient), (next_id, amount));
        Ok(next_id)
    }

    /// Owner approves a pending escalated payment request, atomically settling the SAC token transfer and issuing an x402 receipt.
    pub fn approve_request(env: Env, request_id: u64) -> Result<u64, OrbitError> {
        let policy = load_policy(&env)?;
        policy.owner.require_auth();

        let mut req: ApprovalRequest = env
            .storage()
            .persistent()
            .get(&DataKey::Approval(request_id))
            .ok_or(OrbitError::RequestNotFound)?;

        if req.status != ApprovalStatus::Pending {
            return Err(OrbitError::RequestNotPending);
        }

        req.status = ApprovalStatus::Approved;
        env.storage().persistent().set(&DataKey::Approval(request_id), &req);

        let token_client = token::Client::new(&env, &policy.token);
        let contract_addr = env.current_contract_address();
        token_client.transfer(&contract_addr, &req.recipient, &req.amount);

        let mut window: SpendWindow = env
            .storage()
            .instance()
            .get(&DataKey::SpendWindow)
            .ok_or(OrbitError::NotInitialized)?;
        window.total_spent = window
            .total_spent
            .checked_add(req.amount)
            .ok_or(OrbitError::ArithmeticOverflow)?;
        window.tx_count = window.tx_count.saturating_add(1);
        env.storage().instance().set(&DataKey::SpendWindow, &window);

        let receipt_id = store_receipt(
            &env,
            req.agent,
            req.recipient.clone(),
            req.amount,
            req.memo_hash,
            env.ledger().timestamp(),
            true,
        );
        bump_instance(&env);

        env.events().publish((symbol_short!("approved"), req.recipient), (request_id, receipt_id));
        Ok(receipt_id)
    }

    /// Owner rejects a pending escalated payment request.
    pub fn reject_request(env: Env, request_id: u64) -> Result<(), OrbitError> {
        let policy = load_policy(&env)?;
        policy.owner.require_auth();

        let mut req: ApprovalRequest = env
            .storage()
            .persistent()
            .get(&DataKey::Approval(request_id))
            .ok_or(OrbitError::RequestNotFound)?;

        if req.status != ApprovalStatus::Pending {
            return Err(OrbitError::RequestNotPending);
        }

        req.status = ApprovalStatus::Rejected;
        env.storage().persistent().set(&DataKey::Approval(request_id), &req);
        bump_instance(&env);

        env.events().publish((symbol_short!("rejected"), req.recipient), request_id);
        Ok(())
    }

    // --- Read-only query entrypoints ---

    pub fn get_policy(env: Env) -> Result<Policy, OrbitError> {
        load_policy(&env)
    }

    pub fn get_spend_window(env: Env) -> Result<SpendWindow, OrbitError> {
        env.storage()
            .instance()
            .get(&DataKey::SpendWindow)
            .ok_or(OrbitError::NotInitialized)
    }

    pub fn get_vault_balance(env: Env) -> Result<i128, OrbitError> {
        let policy = load_policy(&env)?;
        let token_client = token::Client::new(&env, &policy.token);
        Ok(token_client.balance(&env.current_contract_address()))
    }

    pub fn is_merchant_allowed(env: Env, merchant: Address) -> bool {
        env.storage()
            .persistent()
            .get(&DataKey::AllowedMerchant(merchant))
            .unwrap_or(false)
    }

    pub fn get_receipt(env: Env, receipt_id: u64) -> Option<Receipt> {
        env.storage().persistent().get(&DataKey::Receipt(receipt_id))
    }

    pub fn get_receipt_by_memo(env: Env, memo_hash: BytesN<32>) -> Option<Receipt> {
        let id: u64 = env.storage().persistent().get(&DataKey::ReceiptByMemo(memo_hash))?;
        env.storage().persistent().get(&DataKey::Receipt(id))
    }

    pub fn get_approval_request(env: Env, request_id: u64) -> Option<ApprovalRequest> {
        env.storage().persistent().get(&DataKey::Approval(request_id))
    }

    pub fn get_counts(env: Env) -> VaultCounts {
        VaultCounts {
            receipts: env.storage().instance().get(&DataKey::ReceiptCount).unwrap_or(0),
            approvals: env.storage().instance().get(&DataKey::ApprovalCount).unwrap_or(0),
        }
    }
}

fn load_policy(env: &Env) -> Result<Policy, OrbitError> {
    env.storage()
        .instance()
        .get(&DataKey::Policy)
        .ok_or(OrbitError::NotInitialized)
}

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_TTL_BUMP);
}

fn store_receipt(
    env: &Env,
    agent: Address,
    recipient: Address,
    amount: i128,
    memo_hash: BytesN<32>,
    timestamp: u64,
    via_approval: bool,
) -> u64 {
    let next_id = env
        .storage()
        .instance()
        .get::<_, u64>(&DataKey::ReceiptCount)
        .unwrap_or(0)
        .saturating_add(1);

    let receipt = Receipt {
        id: next_id,
        agent,
        recipient,
        amount,
        memo_hash: memo_hash.clone(),
        timestamp,
        via_approval,
    };

    env.storage().persistent().set(&DataKey::Receipt(next_id), &receipt);
    env.storage()
        .persistent()
        .set(&DataKey::ReceiptByMemo(memo_hash), &next_id);
    env.storage().instance().set(&DataKey::ReceiptCount, &next_id);
    next_id
}

#[cfg(test)]
mod test;
