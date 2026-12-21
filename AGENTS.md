# AGENTS.md — Quick Verification & Run Instructions

## One-Command Start
```bash
npm install
npm start
```
Opens the OrbitGuard x402 API & Live Stellar Testnet Dashboard at `http://localhost:3402`.

## Live Stellar Testnet Verification (No Keys Required)
```bash
npm run verify:testnet
```
Queries live contract `CBMDZLQXGCC5F3Q4OLKDXS37MXQ5CHY7SSOYR3UQ2ITCUHNIIL5N6GUP` on `https://soroban-testnet.stellar.org`, checks vault policy, balance, rolling spend window, and both x402 payment receipts.

## Rust / Soroban Unit Tests
```bash
cargo test
```
Runs 8 unit tests covering compliant payments, per-tx caps, rolling 24h window resets, merchant allowlists, emergency freeze, session expiry, human-in-the-loop approvals/rejections, and owner withdrawals.
