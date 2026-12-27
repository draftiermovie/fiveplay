#!/usr/bin/env bash
# Online smoke test: a real server with a bot and two real game clients
# (headless, software rendering under Xvfb), checking they all play together:
#   - the server answers its status page and the browser query;
#   - both clients join and see each other;
#   - a chat message reaches the server;
#   - the shooting client walks up to an enemy, fires, and the server counts
#     the kill (lag compensation and line of sight included). It gets there
#     by jumping across the map, so the anti-cheat is off here.
#
#   bash tools/online-smoke.sh [game binary] [server binary]
# Defaults: target/debug/fiveplay and server/target/debug/fiveplay-server.
# Needs xvfb-run and a Vulkan driver (Mesa's lavapipe works). Run by CI.
set -uo pipefail

game="$(realpath "${1:-target/debug/fiveplay}")"
server="$(realpath "${2:-server/target/debug/fiveplay-server}")"
work="$(mktemp -d)"
port=17777
status_port=18080
failed=0

fail() {
  echo "FAIL: $*"
  failed=1
}
cleanup() {
  kill "${server_pid:-}" "${victim_pid:-}" 2>/dev/null
  wait 2>/dev/null
}
trap cleanup EXIT

# Software rendering at a small size keeps two clients quick on a CI runner.
client() {
  local name="$1" seconds="$2"
  shift 2
  (cd "$work" && env USER="$name" FIVEPLAY_SAVE="$work/$name.cfg" \
    FIVEPLAY_NO_UPDATE_CHECK=1 FIVEPLAY_TEST_SECONDS="$seconds" \
    FIVEPLAY_TEST_SHOT="$work/$name.png" "$@" \
    timeout 300 xvfb-run -a -s "-screen 0 960x540x24" \
    "$game" --smoke-test --connect "127.0.0.1:$port" >"$work/$name.log" 2>&1)
}

FIVEPLAY_PORT=$port FIVEPLAY_STATUS_PORT=$status_port FIVEPLAY_VOTE=0 \
  FIVEPLAY_ANTICHEAT=off \
  FIVEPLAY_ROTATION=sector05:ffa FIVEPLAY_BOTS=3 FIVEPLAY_NAME="CI SERVER" \
  "$server" >"$work/server.log" 2>&1 &
server_pid=$!
sleep 1

status="$(curl -s --noproxy '*' --max-time 5 "http://127.0.0.1:$status_port/")"
echo "status: $status"
[[ "$status" == *'"game":"fiveplay"'* ]] || fail "the status page did not answer"
FIVEPLAY_STATUS_PORT=$status_port "$server" --health || fail "the health check failed"

# BRAVO joins first and stays; ALPHA joins, chats, and shoots.
client bravo 50 &
victim_pid=$!
sleep 5
client alpha 44 FIVEPLAY_TEST_SHOOT=1 FIVEPLAY_TEST_CHAT="hello from ci" FIVEPLAY_TEST_GRENADE=smoke
alpha_exit=$?
wait "$victim_pid"
bravo_exit=$?
sleep 1

echo "--- server log"
cat "$work/server.log"
for name in alpha bravo; do
  echo "--- $name"
  grep -a "online test\|panicked\|ERROR" "$work/$name.log" |
    sed 's/\x1b\[[0-9;]*m//g' | cut -c1-200
done

[[ $alpha_exit -eq 0 ]] || fail "alpha exited with $alpha_exit"
[[ $bravo_exit -eq 0 ]] || fail "bravo exited with $bravo_exit"
grep -q "ALPHA joined" "$work/server.log" || fail "alpha never joined"
grep -q "BRAVO joined" "$work/server.log" || fail "bravo never joined"
grep -q "BOT .* joined" "$work/server.log" || fail "no bot joined"
grep -q "ALPHA: hello from ci" "$work/server.log" || fail "the chat message never arrived"
grep -q "ALPHA killed" "$work/server.log" || fail "alpha's shot did not kill"
grep -q "ALPHA threw a smoke" "$work/server.log" || fail "alpha's grenade never reached the server"
grep -aq "online test .*sees BRAVO" "$work/alpha.log" || fail "alpha never saw bravo"
grep -aq "online test .*sees ALPHA" "$work/bravo.log" || fail "bravo never saw alpha"
if grep -aq "panicked" "$work/alpha.log" "$work/bravo.log" "$work/server.log"; then
  fail "something panicked"
fi

if [[ $failed -eq 0 ]]; then
  echo "online smoke test passed"
fi
exit $failed
