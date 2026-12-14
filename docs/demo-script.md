# Demo video script (optional, ~90 seconds)

Demo video is optional for Full Orbit; record only if time allows after
submission basics. Screen-record a terminal.

1. (0:00) "Agents can pay on Stellar now. The problem is custody: give an
   agent a key and one prompt injection drains it. AllowanceOrbit gives
   the agent an allowance instead."
2. (0:15) Run `bash scripts/demo.sh`. Point at unit tests passing:
   per-tx cap, daily cap + rollover, allowlist, expiry, pause, revoke.
3. (0:35) Deployment output: contract ID on testnet, owner deposits
   100 XLM, grants agent 2 XLM per transaction, 5 per day, one approved
   service address, 7-day expiry.
4. (0:55) Agent pays the API service 1.5 XLM — success, remaining
   allowance returned.
5. (1:05) "Now the agent is hijacked and tries to drain 100 XLM" —
   rejected on-chain. Tries an attacker's address — rejected.
6. (1:20) "The owner can pause, revoke, or withdraw unspent funds
   anytime. Limits are enforced by the contract, not the agent's good
   behaviour. That's AllowanceOrbit."
