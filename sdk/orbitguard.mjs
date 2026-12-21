import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  Account,
  Address,
  Contract,
  Networks,
  TransactionBuilder,
  nativeToScVal,
  scValToNative,
  rpc as SorobanRpc,
} from "@stellar/stellar-sdk";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const DEFAULT_DEPLOYMENT = JSON.parse(
  fs.readFileSync(path.join(__dirname, "../deployments/testnet.json"), "utf8")
);

export function loadDeployment() {
  return DEFAULT_DEPLOYMENT;
}

export function stroopsToXlm(stroops) {
  return Number(BigInt(stroops)) / 1e7;
}

function serializeBigInt(val) {
  if (typeof val === "bigint") return val.toString();
  if (val instanceof Uint8Array || Buffer.isBuffer(val)) {
    return Buffer.from(val).toString("hex");
  }
  if (Array.isArray(val)) return val.map(serializeBigInt);
  if (val && typeof val === "object") {
    const out = {};
    for (const [k, v] of Object.entries(val)) {
      out[k] = serializeBigInt(v);
    }
    return out;
  }
  return val;
}

export class OrbitGuardClient {
  constructor(options = {}) {
    const dep = loadDeployment();
    this.contractId = options.contractId || process.env.ORBITGUARD_CONTRACT_ID || dep.contractId;
    this.rpcUrl = options.rpcUrl || process.env.STELLAR_RPC_URL || dep.rpcUrl;
    this.networkPassphrase =
      options.networkPassphrase || process.env.STELLAR_NETWORK_PASSPHRASE || Networks.TESTNET;
    this.sourceAccount = options.sourceAccount || dep.accounts.owner;
    this.server = new SorobanRpc.Server(this.rpcUrl);
    this.contract = new Contract(this.contractId);
  }

  async simulateRead(method, ...args) {
    const dummy = new Account(this.sourceAccount, "0");
    const tx = new TransactionBuilder(dummy, {
      fee: "100",
      networkPassphrase: this.networkPassphrase,
    })
      .addOperation(this.contract.call(method, ...args))
      .setTimeout(30)
      .build();

    const sim = await this.server.simulateTransaction(tx);
    if (SorobanRpc.Api.isSimulationError(sim)) {
      throw new Error(`Soroban simulation error (${method}): ${sim.error}`);
    }
    if (!sim.result || !sim.result.retval) {
      return null;
    }
    return serializeBigInt(scValToNative(sim.result.retval));
  }

  async getPolicy() {
    return this.simulateRead("get_policy");
  }

  async getSpendWindow() {
    return this.simulateRead("get_spend_window");
  }

  async getVaultBalance() {
    return this.simulateRead("get_vault_balance");
  }

  async getCounts() {
    return this.simulateRead("get_counts");
  }

  async isMerchantAllowed(merchantAddress) {
    return this.simulateRead("is_merchant_allowed", new Address(merchantAddress).toScVal());
  }

  async getReceipt(receiptId) {
    return this.simulateRead("get_receipt", nativeToScVal(BigInt(receiptId), { type: "u64" }));
  }

  async getReceiptByMemo(memoHex) {
    const clean = memoHex.replace(/^0x/, "");
    if (!/^[0-9a-fA-F]{64}$/.test(clean)) {
      throw new Error("memo_hash must be a 32-byte (64-char) hex string");
    }
    const buf = Buffer.from(clean, "hex");
    return this.simulateRead("get_receipt_by_memo", nativeToScVal(buf, { type: "bytes" }));
  }

  async getApprovalRequest(requestId) {
    return this.simulateRead(
      "get_approval_request",
      nativeToScVal(BigInt(requestId), { type: "u64" })
    );
  }

  async getVaultSnapshot() {
    const [policy, spendWindow, balance, counts] = await Promise.all([
      this.getPolicy(),
      this.getSpendWindow(),
      this.getVaultBalance(),
      this.getCounts(),
    ]);

    const receiptIds = Array.from({ length: Number(counts.receipts || 0) }, (_, i) => i + 1);
    const approvalIds = Array.from({ length: Number(counts.approvals || 0) }, (_, i) => i + 1);

    const [receipts, approvals] = await Promise.all([
      Promise.all(receiptIds.map((id) => this.getReceipt(id))),
      Promise.all(approvalIds.map((id) => this.getApprovalRequest(id))),
    ]);

    return {
      contractId: this.contractId,
      network: "Stellar Testnet",
      rpcUrl: this.rpcUrl,
      policy,
      spendWindow,
      balanceStroops: balance,
      balanceXlm: stroopsToXlm(balance),
      counts,
      receipts: receipts.filter(Boolean),
      approvals: approvals.filter(Boolean),
    };
  }

  async verifyX402Payment({ memoHex, expectedRecipient, minAmountStroops }) {
    const receipt = await this.getReceiptByMemo(memoHex);
    if (!receipt) {
      return { valid: false, reason: "No on-chain OrbitGuard receipt found for memo_hash" };
    }
    if (expectedRecipient && receipt.recipient !== expectedRecipient) {
      return { valid: false, reason: "Receipt recipient does not match API merchant", receipt };
    }
    if (BigInt(receipt.amount) < BigInt(minAmountStroops)) {
      return { valid: false, reason: "Receipt amount is below required x402 price", receipt };
    }
    return { valid: true, receipt };
  }
}
