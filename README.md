# AllowanceOrbit

**Give your AI agent a wallet it cannot drain.**

Agent payments are live on Stellar (x402, MPP), but the default setup —
handing an agent a raw secret key — means one prompt injection, one
hallucinated invoice, or one compromised tool can empty the wallet.
AllowanceOrbit flips custody: funds sit in a Soroban vault, and each agent
gets a bounded allowance enforced by the contract, not by the agent's good
behaviour.

## What the owner controls

For each agent address, the owner sets:

- **Per-transaction cap** — a single payment can never exceed this.
- **Daily cap** — total spend per UTC day, with automatic rollover.
- **Expiry** — the allowance dies at a timestamp unless renewed.
- **Recipient allowlist** (optional) — the agent can only pay approved
  service addresses.

Plus an emergency **pause**, instant **revoke**, and **withdraw** of unspent
funds at any time. Re-granting an allowance preserves spend counters, so
raising limits mid-day cannot reset the daily cap.

## What the agent can do

Exactly one thing: call `pay(agent, recipient, amount, service)`. Every
limit is checked on-chain before the transfer. The call returns the
remaining daily allowance, so an agent framework can plan around its budget,
and every payment emits an event with the service tag for accounting.

## Who it is for

- Anyone running an autonomous agent that pays for APIs, data, compute, or
  other agents' services (x402/MPP-style flows).
- Teams that want per-agent budgets with an audit trail instead of shared
  hot wallets.
- Developers who want a small, readable reference for delegated spending on
  Soroban — one contract, no admin backdoors, SEP-41 token agnostic
  (demo uses native XLM via its Stellar Asset Contract; USDC works the
  same way).

## How to run

Prerequisites: Rust, and Stellar CLI 30.x
(`cargo install --locked stellar-cli --version 30.0.1`), plus the
`wasm32v1-none` target (`rustup target add wasm32v1-none`).

One command — unit tests, then a live testnet deployment and demo using
only Friendbot funds:

```bash
bash scripts/demo.sh
```

The demo script:

1. Creates throwaway owner/agent/service identities, funded by Friendbot.
2. Builds and deploys the contract to testnet.
3. Owner deposits 100 testnet XLM and grants the agent 2 XLM/tx,
   5 XLM/day, 7-day expiry, service-address-only.
4. Agent pays the service 1.5 XLM — succeeds.
5. "Hijacked" agent tries to drain 100 XLM — rejected by the per-tx cap.
6. Agent tries paying a non-allowlisted address — rejected.
7. Prints vault balance, remaining allowance, and writes `deployment.json`
   with the contract ID.

## Testnet deployment

Deployment script is ready and the contract builds; testnet deployment
from the build VM was blocked by RPC POST egress/approval timeouts
(14 Dec 2026, retried on SDF, Gateway and Nodies endpoints; Friendbot
funding of the demo accounts succeeded), so no contract ID is claimed yet. Run
`bash scripts/deploy_testnet.sh` to deploy and generate `deployment.json`
with the contract ID, then paste it here and into the submission.

## Contract interface

| Function | Caller | Purpose |
| --- | --- | --- |
| `deposit(from, amount)` | anyone | Fund the vault |
| `set_agent(agent, per_tx_limit, daily_limit, expires_at, recipients)` | owner | Grant/update allowance |
| `revoke_agent(agent)` | owner | Remove allowance |
| `set_paused(paused)` | owner | Emergency stop |
| `pay(agent, recipient, amount, service)` | agent | Pay within limits; returns remaining daily allowance |
| `withdraw(to, amount)` | owner | Withdraw unspent funds |
| `vault_balance()`, `get_agent(agent)`, `remaining_today(agent)` | anyone | Views |

## Honest limitations

- Built during Stellar Hacks: Full Orbit (Dec 2026); not audited. Testnet
  demo only — do not use with real funds without a review.
- Daily window is UTC calendar day, not a rolling 24h window.
- One token per vault deployment; multi-token budgets would deploy one
  vault per asset or extend the contract.
- No frontend yet; the CLI demo is the interface. An agent-framework
  wrapper (e.g. an x402 client that checks `remaining_today` before
  paying) is the natural next step.

## Licence

MIT
