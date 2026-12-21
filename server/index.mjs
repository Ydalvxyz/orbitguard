import express from "express";
import cors from "cors";
import path from "node:path";
import crypto from "node:crypto";
import { fileURLToPath } from "node:url";
import { OrbitGuardClient, loadDeployment, stroopsToXlm } from "../sdk/orbitguard.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const deployment = loadDeployment();
const client = new OrbitGuardClient();

const PORT = Number(process.env.PORT || 3402);
const API_PRICE_STROOPS = "35000000"; // 3.5 XLM

const app = express();
app.use(cors());
app.use(express.json());
app.use(express.static(path.join(__dirname, "../public")));

app.get("/api/health", (_req, res) => {
  res.json({ ok: true, project: "OrbitGuard", contractId: client.contractId, network: "Stellar Testnet" });
});

app.get("/api/vault", async (_req, res) => {
  try {
    const snapshot = await client.getVaultSnapshot();
    res.json({
      ...snapshot,
      deployment: {
        accounts: deployment.accounts,
        tokenSacId: deployment.tokenSacId,
        wasmHash: deployment.wasmHash,
        verifiedMemoHashes: deployment.verifiedMemoHashes,
        transactions: deployment.transactions,
      },
    });
  } catch (err) {
    res.status(500).json({ error: String(err.message || err) });
  }
});

app.get("/api/receipt/:memoHash", async (req, res) => {
  try {
    const receipt = await client.getReceiptByMemo(req.params.memoHash);
    if (!receipt) {
      return res.status(404).json({ found: false, memoHash: req.params.memoHash });
    }
    res.json({ found: true, receipt });
  } catch (err) {
    res.status(400).json({ error: String(err.message || err) });
  }
});

/**
 * x402-protected AI Data Endpoint:
 * - Without X-Payment-Memo header: responds HTTP 402 Payment Required with Stellar Soroban payment challenge.
 * - With X-Payment-Memo header: verifies the receipt directly against the live OrbitGuard Soroban contract on Stellar Testnet.
 */
app.get("/api/v1/market-intel", async (req, res) => {
  const memoHash = req.header("X-Payment-Memo") || req.query.memo;

  if (!memoHash) {
    const freshChallenge = crypto.randomBytes(32).toString("hex");
    res.set({
      "X-Payment-Protocol": "x402-stellar-soroban",
      "X-Payment-Network": "stellar-testnet",
      "X-Payment-Contract": client.contractId,
      "X-Payment-Token-SAC": deployment.tokenSacId,
      "X-Payment-Recipient": deployment.accounts.merchant,
      "X-Payment-Amount-Stroops": API_PRICE_STROOPS,
      "X-Payment-Challenge-Memo": freshChallenge,
    });
    return res.status(402).json({
      status: 402,
      error: "Payment Required",
      protocol: "x402-stellar-soroban",
      message: "Pay via OrbitGuard Soroban vault (agent_pay) and retry with X-Payment-Memo header.",
      challenge: {
        network: "stellar-testnet",
        contractId: client.contractId,
        tokenSacId: deployment.tokenSacId,
        recipient: deployment.accounts.merchant,
        amountStroops: API_PRICE_STROOPS,
        amountXlm: stroopsToXlm(API_PRICE_STROOPS),
        suggestedMemoHash: freshChallenge,
        demoVerifiedMemoHash: deployment.verifiedMemoHashes.receipt1_agentPay,
      },
    });
  }

  try {
    const verification = await client.verifyX402Payment({
      memoHex: String(memoHash),
      expectedRecipient: deployment.accounts.merchant,
      minAmountStroops: API_PRICE_STROOPS,
    });

    if (!verification.valid) {
      return res.status(402).json({
        status: 402,
        error: "Invalid or insufficient on-chain payment receipt",
        reason: verification.reason,
      });
    }

    return res.status(200).json({
      status: 200,
      unlocked: true,
      verifiedOnChain: true,
      contractId: client.contractId,
      receipt: verification.receipt,
      payload: {
        feed: "stellar-rwa-liquidity-pulse",
        network: "Stellar Mainnet / Testnet Reference",
        summary: "x402 payment verified directly against OrbitGuard Soroban contract state with zero centralized billing intermediary.",
        signals: [
          { asset: "USDC", rail: "Soroban SAC", settlementSeconds: 5, status: "active" },
          { asset: "EURC", rail: "Soroban SAC", settlementSeconds: 5, status: "active" },
          { asset: "XLM", rail: "Native SAC", settlementSeconds: 5, status: "active" }
        ]
      }
    });
  } catch (err) {
    return res.status(400).json({ error: String(err.message || err) });
  }
});

app.listen(PORT, () => {
  console.log(`OrbitGuard x402 Server & Live Stellar Testnet Dashboard running at http://localhost:${PORT}`);
  console.log(`Contract ID: ${client.contractId}`);
});
