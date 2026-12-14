# shellcheck shell=bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Sourced by the private-session-check recipe. Run in a subshell to isolate
# its fixture directory, disposable credentials and cleanup trap.
private_session_check() (
  set -euo pipefail
  local protocol=${1:-admission-v1}
  umask 077
  root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
  burble=$(cd "${IDAPTIK_BURBLE_DIR:-$root/../burble}" && pwd)
  bind=${IDAPTIK_PRIVATE_TEST_BIND:-127.0.0.1}
  image=${IDAPTIK_PRIVATE_CLIENT_IMAGE:-}
  tmp=$(mktemp -d)
  clients=()
  pids=()
  cleanup() {
    for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done
    if (( ${#clients[@]} )); then docker rm -f "${clients[@]}" >/dev/null; fi
    rm -rf "$tmp"
  }
  trap cleanup EXIT
  if [[ -n $image && $bind == 127.0.0.1 ]]; then echo 'Set IDAPTIK_PRIVATE_TEST_BIND to a private host address reachable from both containers.' >&2; exit 1; fi
  # Even the authenticated private profile must name one interface in this
  # check; a wildcard bind would expose the disposable-credential host on
  # every network the machine happens to join (issue #211).
  case "$bind" in
    ''|0.0.0.0|'::'|'[::]'|'*') echo 'Refusing wildcard IDAPTIK_PRIVATE_TEST_BIND; name one private interface address.' >&2; exit 1 ;;
  esac
  cd "$root"
  cargo build --locked -p idaptik-net -p idaptik-tui
  bin=$(cd "${CARGO_TARGET_DIR:-target}/debug" && pwd)
  "$bin/idaptik-tui" --headless --script fixtures/session_relay/live_script.json > "$tmp/reference.json"
  cp fixtures/session_relay/live_script.json "$tmp/run.json"
  cd "$tmp"
  openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=fixture-ca -keyout ca.key -out ca.pem 2>/dev/null
  for name in host infiltrator hacker; do
    openssl req -new -newkey rsa:2048 -nodes -subj "/CN=$name" -keyout "$name.key" -out "$name.csr" 2>/dev/null
    if [[ $name == host ]]; then
      echo "subjectAltName=IP:$bind" > ext
      echo extendedKeyUsage=serverAuth >> ext
    else
      echo extendedKeyUsage=clientAuth > ext
    fi
    openssl x509 -req -in "$name.csr" -CA ca.pem -CAkey ca.key -CAcreateserial -days 1 -extfile ext -out "$name.pem" 2>/dev/null
  done
  export MIX_ENV=prod BURBLE_PROFILE=private-game BURBLE_GAME_HOST="$bind" BURBLE_GAME_BIND="$bind"
  export BURBLE_GAME_PORT=${IDAPTIK_PRIVATE_TEST_PORT:-24983}
  export BURBLE_GAME_CERT="$tmp/host.pem" BURBLE_GAME_KEY="$tmp/host.key" BURBLE_GAME_CLIENT_CA="$tmp/ca.pem"
  unset BURBLE_GAME_JOURNAL_DIR
  case "$protocol" in
    admission-v1|paired) lane=voice ;;
    0.8) lane=session; export BURBLE_GAME_JOURNAL_DIR="$tmp/journal" ;;
    *) echo "Unsupported private test protocol: $protocol" >&2; exit 2 ;;
  esac
  url="wss://$bind:$BURBLE_GAME_PORT/$lane/websocket"
  bash "$burble/scripts/private-game-host.sh" prepare
  start_host() {
    local mode=${2:-serve}
    if [[ $protocol == 0.8 && $mode == serve ]]; then
      export BURBLE_GAME_JOURNAL_DIR="$tmp/journal-$1"
      mkdir -m700 "$BURBLE_GAME_JOURNAL_DIR"
    fi
    bash "$burble/scripts/private-game-host.sh" "$mode" "$tmp/$1" fixture idaptik "infiltrator=$tmp/infiltrator.pem" "hacker=$tmp/hacker.pem" >host.log 2>&1 &
    host=$!
    pids+=("$host")
    for ((i=0; i<120; i++)); do
      [[ -s "$1/infiltrator.json" && -s "$1/hacker.json" ]] && return
      if ! kill -0 "$host" 2>/dev/null; then cat host.log >&2; return 1; fi
      sleep 0.25
    done
    echo "Host failed to issue both invitations" >&2
    return 1
  }
  if [[ $protocol == paired ]]; then
    source "$root/scripts/lib/paired-lobby-check.bash"
    paired_lobby_check
    return
  fi
  start_host invites
  jq -e --arg protocol "$protocol" '.protocol == $protocol' invites/hacker.json >/dev/null
  for seat in infiltrator hacker; do
    mkdir "$seat"
    cp "invites/$seat.json" "$seat/invite.json"
    cp "$seat.key" "$seat/key.pem"
    cp "$seat.pem" "$seat/cert.pem"
    cp ca.pem run.json "$seat/"
    if [[ -n $image ]]; then
      id=$(docker run -d --name "idaptik-$seat-$$" "$image" sleep 300)
      clients+=("$id")
      docker cp "$bin/idaptik-netplay" "$id:/usr/local/bin/"
      docker cp "$seat" "$id:/seat"
    fi
  done
  run_seat() {
    local seat=$1
    shift
    local args=(--role "$seat" --session fixture --url "$url" --invite invite.json --tls-ca ca.pem --tls-cert cert.pem --tls-key key.pem --script run.json --tick-ms "${tick_ms:-4}" --join-timeout-ms "${join_timeout_ms:-20000}" --rejoin-window-ms 20000 --out "${result_file:-result.json}")
    if [[ -n $image ]]; then
      docker exec -w /seat "idaptik-$seat-$$" idaptik-netplay "${args[@]}" "$@"
    else
      (cd "$seat" && exec "$bin/idaptik-netplay" "${args[@]}" "$@")
    fi
  }
  run_seat infiltrator >infiltrator.meta &
  survivor=$!
  pids+=("$survivor")
  status=0
  run_seat hacker --die-at-step 8 >hacker-died.meta || status=$?
  [[ $status == 3 ]]
  run_seat hacker --rejoin >hacker.meta
  wait "$survivor"
  for seat in infiltrator hacker; do
    if [[ -n $image ]]; then docker cp "idaptik-$seat-$$:/seat/result.json" "$seat/result.json"; fi
    jq -e '.status == "completed" and .peer_digest_match == true' "$seat.meta" >/dev/null
    cmp "$seat/result.json" reference.json
  done
  echo 'PASS: two private seats, abrupt loss, authenticated rejoin, matching peer digests and byte-identical reference artifacts'
  # A new host has a fresh epoch. Lose it while both players are live and
  # verify that neither process reports a successful game or writes a result.
  kill "$host"; wait "$host" || true
  if [[ $protocol == 0.8 ]]; then
    start_host recovered resume
    if run_seat hacker --rejoin >stale.meta 2>stale.err; then
      echo "A stale epoch was accepted after journal recovery" >&2; exit 1
    fi
    grep -q 'stale_epoch' stale.err
    cp recovered/hacker.json hacker/invite.json
    if [[ -n $image ]]; then docker cp hacker/invite.json "idaptik-hacker-$$:/seat/invite.json"; fi
    if result_file=recovered.json run_seat hacker >recovered.meta 2>recovered.err; then
      echo "Journal recovery was mistaken for a new game" >&2; exit 1
    fi
    grep -q 'recovered transport journal' recovered.err
    echo 'PASS: recovered history cannot be credited as a fresh game'
    kill "$host"; wait "$host" || true
    cp invites/hacker.json hacker/invite.json
    if [[ -n $image ]]; then docker cp hacker/invite.json "idaptik-hacker-$$:/seat/invite.json"; fi
  fi
  start_host replacement
  if run_seat hacker --rejoin >stale.meta 2>stale.err; then
    echo "A rejoin credential was accepted in another epoch" >&2; exit 1
  fi
  for seat in infiltrator hacker; do
    cp "replacement/$seat.json" "$seat/invite.json"
    if [[ -n $image ]]; then docker cp "$seat/invite.json" "idaptik-$seat-$$:/seat/invite.json"; fi
  done
  tick_ms=250 result_file=interrupted.json
  run_seat infiltrator >a.cancel 2>a.status &
  a=$!; pids+=("$a")
  run_seat hacker >b.cancel 2>b.status &
  b=$!; pids+=("$b")
  for ((i=0; i<100; i++)); do
    if grep -qx 'status: Live' a.status && grep -qx 'status: Live' b.status; then break; fi
    sleep 0.1
  done
  grep -qx 'status: Live' a.status && grep -qx 'status: Live' b.status || exit 1
  kill "$host"; wait "$host" || true
  for pid in "$a" "$b"; do
    if wait "$pid"; then echo "Seat reported success after host cancellation" >&2; exit 1; fi
  done
  for seat in infiltrator hacker; do
    if [[ -n $image ]]; then docker exec "idaptik-$seat-$$" test ! -e /seat/interrupted.json
    else [[ ! -e "$seat/interrupted.json" ]]; fi
  done
  echo 'PASS: previous epoch refused, unexpected host cancellation fails both seats without completed artifacts'
  # A real authenticated seat with no partner must fail the verifier even
  # though TLS and admission succeed.
  start_host unpaired
  cp unpaired/hacker.json hacker/invite.json
  if [[ -n $image ]]; then docker cp hacker/invite.json "idaptik-hacker-$$:/seat/invite.json"; fi
  join_timeout_ms=300 result_file=unpaired.json
  if run_seat hacker >unpaired.meta 2>unpaired.err; then
    echo "Unpaired private seat returned success" >&2; exit 1
  fi
  grep -qx 'status: WaitingForPeer' unpaired.err
  grep -q 'timed out waiting for private peer' unpaired.err
  if [[ -n $image ]]; then docker exec "idaptik-hacker-$$" test ! -e /seat/unpaired.json
  else [[ ! -e hacker/unpaired.json ]]; fi
  echo 'PASS: authenticated private seat cannot report success without a peer'
)
