# DoraHacks Submission Draft — Stellar Hacks: Full Orbit

**Hackathon**: Stellar Hacks: Full Orbit (https://dorahacks.io/hackathon/stellar-hacks-full-orbit)
**Deadline**: Tuesday, Dec 29, 2026 at 20:00 UTC (21:00 CET)
**Project / Team Name**: OrbitGuard (OrbitGuard Labs) — *neutral brand identity*

## One-Liner
On-chain spending-policy vault and x402 payment guardrail for autonomous AI agents on Stellar Soroban.

## Project Description (Ready to Paste)
Autonomous AI agents are getting wallets and paying APIs via x402 on Stellar—but giving an AI agent raw signing access to a funded treasury wallet creates unbounded financial risk.

**OrbitGuard** solves this with a non-custodial **Soroban smart contract vault** (`soroban-sdk v30.1.0`) that separates treasury custody from agent execution:
- **Deterministic On-Chain Guardrails**: Per-transaction caps (`per_tx_limit`), rolling time-window budgets (`window_limit` / `window_seconds`), session-key expiry (`expires_at`), and optional merchant allowlists (`allowed_merchants`) enforced across any Stellar Asset Contract (native XLM, USDC, EURC, etc.).
- **Human-in-the-Loop Escalation**: Over-limit spends can be submitted on-chain via `request_approval(...)`, letting the vault owner atomically settle (`approve_request`) or reject (`reject_request`) escalated payments.
- **Emergency Kill-Switch**: Instant `set_frozen(true)` halts all autonomous agent spending.
- **Native x402 Receipt Verification**: Every payment stores an on-chain `Receipt` indexed by `memo_hash` (`BytesN<32>`), enabling any HTTP 402 (`x402`) API server to verify payment finality directly against Stellar Soroban RPC with zero centralized billing intermediary.

## Live Stellar Testnet Verification
- **Contract ID**: `CBMDZLQXGCC5F3Q4OLKDXS37MXQ5CHY7SSOYR3UQ2ITCUHNIIL5N6GUP`
  - Explorer: https://stellar.expert/explorer/testnet/contract/CBMDZLQXGCC5F3Q4OLKDXS37MXQ5CHY7SSOYR3UQ2ITCUHNIIL5N6GUP
- **Deploy Tx**: `64bac1139d190f95f9094ae88fac2815e80e3b784a1f2588db261f8744ff90b5`
- **Autonomous x402 `agent_pay` (3.5 XLM, Receipt #1)**: `7588df2638528e7d18bcee53c1c06c7b15a8bfbfa77c69320d44bd185c880de4`
- **Escalated `request_approval` (15 XLM, Req #1)**: `ee104fbaac9cf451f9e997d14536e0d6c89d2dd7ed39727d41267a8229195099`
- **Owner `approve_request` (atomic 15 XLM settlement, Receipt #2)**: `fadc28bb3ce041f73405624863f2d89407ad8158356cb59c17e2b53e564e4f16`

## How Judges Run & Verify
```bash
npm install
npm run verify:testnet   # Verifies live Stellar Testnet contract & x402 receipts (no keys needed)
npm start                # Launches x402 API + Live Stellar Testnet Dashboard at http://localhost:3402
cargo test               # Runs 8 Soroban Rust unit tests
```
