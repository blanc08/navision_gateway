#!/usr/bin/env bash
set -euo pipefail

if [ -f .env ]; then
    eval "$(grep -E '^NAVISION_(SSH_|LOCAL_PORT|REMOTE_)' .env)"
fi

SSH_USER="${NAVISION_SSH_USER:-admin-vendor}"
SSH_HOST="${NAVISION_SSH_HOST:-36.91.92.17}"
SSH_PORT="${NAVISION_SSH_PORT:-2022}"
LOCAL_PORT="${NAVISION_LOCAL_PORT:-14330}"
REMOTE_HOST="${NAVISION_REMOTE_HOST:-192.168.3.221}"
REMOTE_PORT="${NAVISION_REMOTE_PORT:-1433}"

SSH_FLAGS=(-N -o "ServerAliveInterval=30" -o "ServerAliveCountMax=3" -o "ExitOnForwardFailure=yes")
if [ "${NAVISION_SSH_COMPRESS:-1}" = "1" ]; then
    SSH_FLAGS+=(-C)
fi
if [ "${NAVISION_SSH_VERBOSE:-0}" = "1" ]; then
    SSH_FLAGS+=(-v)
fi

if [ -n "${NAVISION_SSH_PASSWORD:-}" ]; then
    ASKPASS_SCRIPT="$(mktemp)"
    trap 'rm -f "$ASKPASS_SCRIPT"' EXIT INT TERM
    cat <<'EOF' > "$ASKPASS_SCRIPT"
#!/usr/bin/env sh
printf '%s\n' "$NAVISION_SSH_PASSWORD"
EOF
    chmod 700 "$ASKPASS_SCRIPT"
    export NAVISION_SSH_PASSWORD
    export SSH_ASKPASS="$ASKPASS_SCRIPT"
    export SSH_ASKPASS_REQUIRE=force
    export DISPLAY="${DISPLAY:-none:0}"
fi

echo "Opening Navision SSH tunnel: 127.0.0.1:${LOCAL_PORT} -> ${REMOTE_HOST}:${REMOTE_PORT} via ${SSH_USER}@${SSH_HOST}:${SSH_PORT}"

ssh "${SSH_FLAGS[@]}" \
    -p "$SSH_PORT" \
    -L "127.0.0.1:${LOCAL_PORT}:${REMOTE_HOST}:${REMOTE_PORT}" \
    "${SSH_USER}@${SSH_HOST}"
