# DoraHacks submission draft — AllowanceOrbit

Fill in contract ID after deployment (repo created 14 Dec 2026; testnet RPC submission from build VM blocked by egress approval timeouts — deploy pending).
Deadline: 29 Dec 2026, 20:00 UTC.

## Project name
AllowanceOrbit

## Tagline
Give your AI agent a wallet it cannot drain.

## Description

Agent payments are live on Stellar (x402, MPP), but the default setup —
handing an agent a raw secret key — means one prompt injection or one
compromised tool can empty the wallet. AllowanceOrbit is a Soroban vault
that flips custody: the owner funds the vault and grants each agent a
bounded allowance enforced by the contract.

For each agent, the owner sets a per-transaction cap, a daily cap with
automatic UTC rollover, an expiry timestamp, and an optional recipient
allowlist. The agent's only fund-moving call is
`pay(agent, recipient, amount, service)`, which checks every limit
on-chain before transferring and returns the remaining daily allowance so
agent frameworks can budget. Every payment emits a service-tagged event
for accounting. The owner can pause all payments, revoke an agent, or
withdraw unspent funds at any time; re-granting limits never resets the
day's spend counter.

The demo deploys to testnet with native XLM (via its Stellar Asset
Contract; the vault is SEP-41 token-agnostic, so USDC works identically),
funds the vault with 100 testnet XLM, grants an agent 2 XLM/tx and
5 XLM/day to one approved service address, pays 1.5 XLM successfully,
then shows a "hijacked" agent's 100 XLM drain attempt and a payment to a
non-allowlisted address both rejected on-chain.

Built during the hackathon with AI assistance (disclosed). Not audited;
testnet demo only.

## Links
- Repo: https://github.com/AnishAgg12/allowance-orbit
- Testnet contract: <CONTRACT_ID>
  https://stellar.expert/explorer/testnet/contract/<CONTRACT_ID>
- Demo video (optional): <VIDEO_URL_OR_OMIT>

## How to run
`bash scripts/demo.sh` — unit tests, then live testnet deploy + demo
(Friendbot funds only). Requires Rust + Stellar CLI 30.x.

## Tech
Soroban Rust SDK 30, Stellar CLI 30, native XLM SAC, Protocol 30 testnet.
