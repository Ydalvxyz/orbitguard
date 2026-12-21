# OrbitGuard

**On-Chain Spending-Policy Vault & x402 Payment Guardrail for Autonomous AI Agents on Stellar Soroban**

Built for **Stellar Hacks: Full Orbit (December 2026)**.

## What It Does

Autonomous AI agents are getting wallets and paying APIs via **x402** on Stellar—but handing an agent raw signing access to a funded treasury wallet is an unacceptable operational risk.

**OrbitGuard** separates treasury custody from agent execution using a non-custodial **Soroban smart contract vault**:

- **Deterministic Spending Guardrails**: Enforce `per_tx_limit`, rolling `window_limit` (e.g., 24h budget), `expires_at` session key expiry, and an optional `allowed_merchants` allowlist on-chain for any Stellar Asset Contract (native XLM, USDC, EURC, etc.).
- **Human-in-the-Loop Escalation**: When an agent needs to pay above its cap, it submits an on-chain `request_approval(...)`. The vault owner reviews and calls `approve_request(id)` (atomically settling the transfer) or `reject_request(id)`.
- **Emergency Kill-Switch**: Vault owners can call `set_frozen(true)` at any time to immediately halt all autonomous agent spends.
- **Native x402 Receipt Verification**: Every payment stores a verifiable `Receipt` indexed by `memo_hash` (`BytesN<32>`), allowing any HTTP 402 (`x402`) API server to verify payment finality directly against Stellar Soroban RPC with zero centralized billing intermediary.

## Live Stellar Testnet Deployment

| Item | Value |
| --- | --- |
| **Network** | Stellar Testnet (`https://soroban-testnet.stellar.org`) |
| **Contract ID** | [`CBMDZLQXGCC5F3Q4OLKDXS37MXQ5CHY7SSOYR3UQ2ITCUHNIIL5N6GUP`](https://stellar.expert/explorer/testnet/contract/CBMDZLQXGCC5F3Q4OLKDXS37MXQ5CHY7SSOYR3UQ2ITCUHNIIL5N6GUP) |
| **WASM Hash** | `4b12ef1b153ca67ca962e1fa647c355fc07d994bbb66cc735a6b82a5418d08d6` |
| **Token SAC (Native XLM)** | `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC` |
| **Owner** | `GCQLUQANBYTPOTCMJY456AV5KV43FXA66XZGPGDNNW5TAI64NMSJXIEY` |
| **Agent** | `GCMVGQP4XPWZPKRIBO4PADFZ3SJE7PVORL3MRLCMUMVOVHLDMES5OGRV` |
| **x402 Merchant** | `GBTVJ6UINWFF3DUTBBMS7OGBITPRC7OE4HET2NQDCRXZZ6Z5TKZLU5IZ` |

### Verified Live Testnet Transactions

| Step | Action | Transaction Hash |
| --- | --- | --- |
| 1 | Deploy Contract | [`64bac1139d19...90b5`](https://stellar.expert/explorer/testnet/tx/64bac1139d190f95f9094ae88fac2815e80e3b784a1f2588db261f8744ff90b5) |
| 2 | `init` (10 XLM/tx, 25 XLM/24h, allowlist on) | [`bc3ab60ff198...c1d9`](https://stellar.expert/explorer/testnet/tx/bc3ab60ff198c311277378a5322f9f7759987821541c237de6381ab8ab01c1d9) |
| 3 | `deposit` (50 XLM funded into vault) | [`8ca17b346d1e...72fc`](https://stellar.expert/explorer/testnet/tx/8ca17b346d1e4b05bbe147289f4160a11664e29ab438aff9ee16fbdfae5072fc) |
| 4 | `set_merchant_allowed` (allowlist x402 API) | [`05c1d168f904...ca99`](https://stellar.expert/explorer/testnet/tx/05c1d168f904e419651f2f9bb7c0e66b961a037d15630dedc0895967ffa9ca99) |
| 5 | `agent_pay` (3.5 XLM compliant x402 spend → Receipt #1) | [`7588df263852...0de4`](https://stellar.expert/explorer/testnet/tx/7588df2638528e7d18bcee53c1c06c7b15a8bfbfa77c69320d44bd185c880de4) |
| 6 | `request_approval` (15 XLM over-limit escalation → Req #1) | [`ee104fbaac9c...5099`](https://stellar.expert/explorer/testnet/tx/ee104fbaac9cf451f9e997d14536e0d6c89d2dd7ed39727d41267a8229195099) |
| 7 | `approve_request` (Owner approves #1 → Receipt #2) | [`fadc28bb3ce0...4f16`](https://stellar.expert/explorer/testnet/tx/fadc28bb3ce041f73405624863f2d89407ad8158356cb59c17e2b53e564e4f16) |

## How to Run

### Prerequisites
- Node.js 20+ (no wallet or private keys required to run the verifier or dashboard)
- Optional (to rebuild or test the Soroban contract): Rust + `stellar-cli` v30+

### 1. Verify Live Testnet Contract State
```bash
npm install
npm run verify:testnet
```

### 2. Start the x402 Demo API & Live Dashboard
```bash
npm start
```
Open `http://localhost:3402` in your browser, or test the x402 flow via `curl`:

```bash
# 1. Request without payment -> HTTP 402 Payment Required with Stellar challenge headers
curl -i http://localhost:3402/api/v1/market-intel

# 2. Retry with verified on-chain OrbitGuard receipt memo_hash -> HTTP 200 OK
curl -i -H "X-Payment-Memo: a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90" \
  http://localhost:3402/api/v1/market-intel
```

### 3. Run Soroban Rust Unit Tests & Build WASM
```bash
cargo test
stellar contract build
```

## Repository Structure

```
contracts/orbit_guard/   # Soroban Rust smart contract + 8 unit tests
deployments/testnet.json # Live Stellar Testnet Contract ID & verified tx hashes
sdk/orbitguard.mjs       # Reusable Soroban RPC SDK & x402 receipt verifier
server/index.mjs         # Express x402-protected API & dashboard server
public/index.html        # Interactive live Stellar Testnet dashboard
scripts/verify-testnet.mjs # One-command live Testnet verification script
```

## License

MIT — OrbitGuard Labs
