#!/usr/bin/env bash
# Run SniParInject as a proxy between ManaPlus and the game server.
#
# An iptables rule redirects the game connections of this user to the proxy
# and the script removes it when the proxy stops (Ctrl+C). The proxy runs as
# root so it can read the keyboard for the `Inject` keys.
#
# SERVER_IP, SERVER_PORT and PROXY_PORT must match `Server` and
# `Proxy.listen` in settings.yml.
set -euo pipefail

SERVER_IP="${SERVER_IP:-52.174.196.146}"
SERVER_PORT="${SERVER_PORT:-5122}"
PROXY_PORT="${PROXY_PORT:-15122}"

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
settings="${script_dir}/../settings.yml"

# The vEnv of setup-dev.bash first, even when it is not active.
sniparinject="${script_dir}/../venv/bin/sniparinject"
if [[ ! -x "${sniparinject}" ]]; then
  sniparinject="$(command -v sniparinject || true)"
fi
if [[ -z "${sniparinject}" ]]; then
  echo "The sniparinject command was not found: run" \
    "'./src/script/setup-dev.bash' or 'python3 -m pip install sniparinject'." >&2
  exit 1
fi

rule=(OUTPUT -p tcp -d "${SERVER_IP}" --dport "${SERVER_PORT}"
  -m owner --uid-owner "$(id -u)" -j REDIRECT --to-ports "${PROXY_PORT}")

remove_rule() {
  sudo iptables -t nat -D "${rule[@]}"
  echo "The iptables rule was removed."
}

sudo iptables -t nat -A "${rule[@]}"
trap remove_rule EXIT

sudo "${sniparinject}" "${settings}"
