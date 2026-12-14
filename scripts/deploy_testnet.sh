#!/usr/bin/env bash
# Deploy AllowanceOrbit to Stellar testnet and run the end-to-end demo.
# Uses only testnet Friendbot funds. No real funds, no mainnet.
set -euo pipefail
cd "$(dirname "$0")/.."

export TMPDIR="$HOME/workspace/.tmp"; mkdir -p "$TMPDIR"; export PATH="$HOME/.cargo/bin:$HOME/workspace/tools/stellar-cli-bin/bin:$PATH"
NETWORK=testnet
# Native XLM Stellar Asset Contract on testnet.
XLM_SAC=CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC
XLM=10000000 # stroops per XLM

command -v stellar >/dev/null || { echo "stellar CLI not found. Install: cargo install --locked stellar-cli --version 30.0.1"; exit 1; }
stellar --version

# Fresh throwaway identities for this demo run.
for name in orbit-owner orbit-agent orbit-service; do
  stellar keys generate --overwrite "$name" --network "$NETWORK" --fund >/dev/null 2>&1 || \
    stellar keys generate --overwrite "$name" --network "$NETWORK"
done
OWNER=$(stellar keys address orbit-owner)
AGENT=$(stellar keys address orbit-agent)
SERVICE=$(stellar keys address orbit-service)
echo "owner:   $OWNER"
echo "agent:   $AGENT"
echo "service: $SERVICE"

echo "== building contract =="
stellar contract build
WASM=$(find "${CARGO_TARGET_DIR:-target}" target -name agent_allowance.wasm -path '*wasm32v1-none/release/agent_allowance.wasm' 2>/dev/null | awk '{print length, $0}' | sort -n | head -1 | cut -d' ' -f2- || true)
[ -n "$WASM" ] || { echo "wasm not found after build"; exit 1; }
ls -lh "$WASM"

echo "== deploying =="
CONTRACT_ID=$(stellar contract deploy \
  --wasm "$WASM" \
  --source orbit-owner \
  --network "$NETWORK" \
  -- --owner "$OWNER" --token "$XLM_SAC")
echo "contract: $CONTRACT_ID"

invoke() { # source, fn, args...
  local source=$1; shift
  stellar contract invoke --id "$CONTRACT_ID" --source "$source" --network "$NETWORK" -- "$@"
}

echo "== owner deposits 100 testnet XLM =="
invoke orbit-owner deposit --from "$OWNER" --amount $((100 * XLM))

echo "== owner grants agent: 2 XLM/tx, 5 XLM/day, 7 days, service-only =="
EXPIRY=$(( $(date +%s) + 7 * 86400 ))
invoke orbit-owner set_agent --agent "$AGENT" \
  --per_tx_limit $((2 * XLM)) --daily_limit $((5 * XLM)) \
  --expires_at "$EXPIRY" --recipients "[\"$SERVICE\"]"

echo "== agent pays the API service 1.5 XLM (should succeed) =="
invoke orbit-agent pay --agent "$AGENT" --recipient "$SERVICE" \
  --amount $((15 * XLM / 10)) --service api

echo "== hijacked agent tries to drain 100 XLM (should be rejected) =="
if invoke orbit-agent pay --agent "$AGENT" --recipient "$SERVICE" \
     --amount $((100 * XLM)) --service api; then
  echo "UNEXPECTED: drain succeeded"; exit 1
else
  echo "rejected as designed (per-tx limit)"
fi

echo "== agent tries paying a non-allowlisted address (should be rejected) =="
if invoke orbit-agent pay --agent "$AGENT" --recipient "$OWNER" \
     --amount $XLM --service api; then
  echo "UNEXPECTED: non-allowlisted payment succeeded"; exit 1
else
  echo "rejected as designed (recipient allowlist)"
fi

echo "== state =="
echo -n "vault balance (stroops): "; invoke orbit-owner vault_balance
echo -n "agent remaining today (stroops): "; invoke orbit-owner remaining_today --agent "$AGENT"
echo -n "agent config: "; invoke orbit-owner get_agent --agent "$AGENT"

cat > deployment.json <<JSON
{
  "network": "testnet",
  "contract_id": "$CONTRACT_ID",
  "token_sac": "$XLM_SAC",
  "owner": "$OWNER",
  "agent": "$AGENT",
  "service": "$SERVICE",
  "deployed_at_utc": "$(date -u +%FT%TZ)"
}
JSON
echo "wrote deployment.json"
echo "explorer: https://stellar.expert/explorer/testnet/contract/$CONTRACT_ID"
