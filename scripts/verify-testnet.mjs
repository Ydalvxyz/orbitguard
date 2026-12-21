import assert from "node:assert/strict";
import { OrbitGuardClient, loadDeployment, stroopsToXlm } from "../sdk/orbitguard.mjs";

const deployment = loadDeployment();
const client = new OrbitGuardClient();

console.log("=== OrbitGuard Live Stellar Testnet Verification ===");
console.log("Contract ID:", client.contractId);
console.log("RPC URL:    ", client.rpcUrl);

const snapshot = await client.getVaultSnapshot();
assert.equal(snapshot.policy.owner, deployment.accounts.owner, "Owner address matches");
assert.equal(snapshot.policy.agent, deployment.accounts.agent, "Agent address matches");
assert.equal(snapshot.policy.allowlist_enabled, true, "Merchant allowlist enabled");
assert.equal(snapshot.policy.frozen, false, "Vault not frozen");
assert.equal(snapshot.balanceStroops, "315000000", "Vault balance is 31.5 XLM (50 - 3.5 - 15)");
assert.equal(snapshot.counts.receipts, "2", "2 receipts stored on-chain");
assert.equal(snapshot.counts.approvals, "1", "1 escalated approval stored on-chain");

const x402Check = await client.verifyX402Payment({
  memoHex: deployment.verifiedMemoHashes.receipt1_agentPay,
  expectedRecipient: deployment.accounts.merchant,
  minAmountStroops: "35000000",
});
assert.equal(x402Check.valid, true, "x402 receipt #1 verified on Stellar Testnet");
assert.equal(x402Check.receipt.via_approval, false, "Receipt #1 executed autonomously by agent");

const x402Check2 = await client.verifyX402Payment({
  memoHex: deployment.verifiedMemoHashes.receipt2_ownerApproved,
  expectedRecipient: deployment.accounts.merchant,
  minAmountStroops: "150000000",
});
assert.equal(x402Check2.valid, true, "x402 receipt #2 verified on Stellar Testnet");
assert.equal(x402Check2.receipt.via_approval, true, "Receipt #2 settled via owner approval");

console.log("PASS: Policy verified (per-tx cap:", stroopsToXlm(snapshot.policy.per_tx_limit), "XLM, 24h cap:", stroopsToXlm(snapshot.policy.window_limit), "XLM)");
console.log("PASS: Live vault balance:", snapshot.balanceXlm, "XLM");
console.log("PASS: Receipt #1 (3.5 XLM autonomous agent_pay) verified by memo_hash");
console.log("PASS: Receipt #2 (15.0 XLM owner-approved escalation) verified by memo_hash");
console.log("=== ALL STELLAR TESTNET VERIFICATION CHECKS PASSED ===");
