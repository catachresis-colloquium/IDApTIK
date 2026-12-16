#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Negative controls for the session-loopback gate's fail-closed preflight
# (#296, Refs #296).
#
# The session-loopback row in docs/verification/negative-controls.md is
# none-recorded. The gate (scripts/loopback_check.sh, ADR-0006 section 4)
# claims hard requirements: a missing toolchain or burble repo FAILS the
# gate, never skips, and an already-answering listener on the relay port
# is refused rather than trusted as an unverified relay (#211). A gate
# that has never been seen to refuse is not evidence those refusals fire:
# a dropped preflight line would turn "no burble" into a confusing build
# error, or worse, a pass against somebody else's relay.
#
# This suite runs the real gate script with deliberately broken inputs
# and requires each refusal by name, before any build or relay start:
#   1. mix missing          -> FAIL: mix (Elixir) is required
#   2. cargo missing        -> FAIL: cargo (Rust) is required
#   3. capture script missing -> FAIL: script not found
#   4. live script missing  -> FAIL: live script not found
#   5. burble repo missing  -> FAIL: burble not found
#   6. relay port already answering -> FAIL: port 4002 is already
#      answering; refusing to reuse an unverified relay
# Paired positive: with every preflight input present the gate must NOT
# refuse -- it proceeds to the build stage (proved by a cargo stub that
# logs its invocation and exits 42; the gate must surface exactly that,
# having invoked neither mix nor any relay).
#
# How the stubs work, honestly: mix/cargo are replaced by logging stubs
# on a restricted PATH (plus dirname/curl symlinks, the only other tools
# the gate needs before the refusal points). The stubs exist so the
# preflight legs can be exercised on a box without the full toolchain;
# every refusal case also asserts the stubs were never invoked, i.e.
# the gate refused before building or starting anything. This suite
# does NOT evidence the determinism, digest, PeerLost or resync legs --
# those need a real burble + cargo run and their receipt still belongs
# in the inventory. The inventory row is not moved by this suite alone.
#
# Prerequisites are hard failures, not skips: python3 (throwaway HTTP
# listener for case 6) and curl must exist. Not in the offline
# fixture-tests lane; CI wiring is part of the maintainer workflow
# patch (same gate as #309/#312/#315). If port 4002 is already
# answering before case 6, that is the refusal condition itself, so
# the case still runs and must still refuse.
set -u

cd "$(dirname "$0")/.." || exit 1
GATE="scripts/loopback_check.sh"
[ -f "$GATE" ] || { echo "session-loopback control: $GATE not found" >&2; exit 2; }
command -v python3 >/dev/null 2>&1 || { echo "session-loopback control: python3 is required; a missing prerequisite is a hard failure, not a skip" >&2; exit 2; }
command -v curl >/dev/null 2>&1 || { echo "session-loopback control: curl is required; a missing prerequisite is a hard failure, not a skip" >&2; exit 2; }

BASH_BIN=$(command -v bash)
tmp=$(mktemp -d)
listener_pid=""
cleanup() {
  [ -n "$listener_pid" ] && kill "$listener_pid" 2>/dev/null
  rm -rf "$tmp"
}
trap cleanup EXIT

# Inputs that satisfy preflight.
mkdir -p "$tmp/burble/server" "$tmp/bin"
: > "$tmp/burble/server/mix.exs"
echo '{}' > "$tmp/capture.json"
echo '{}' > "$tmp/live.json"
: > "$tmp/invocations.log"

# Restricted PATH for the gate: only what it may use before refusing.
ln -s "$(command -v dirname)" "$tmp/bin/dirname"
ln -s "$(command -v curl)" "$tmp/bin/curl"

make_stub() {
  # $1 = tool name. Logs every invocation; exit code from <TOOL>_STUB_EXIT.
  upper=$(printf '%s' "$1" | tr '[:lower:]' '[:upper:]')
  cat > "$tmp/bin/$1" <<EOF
#!/bin/sh
echo "$1 \$*" >> "$tmp/invocations.log"
exit "\${${upper}_STUB_EXIT:-0}"
EOF
  chmod +x "$tmp/bin/$1"
}

failures=0
cases=0

# run_gate <capture> <live> <burble_dir>; sets out/status. Caller sets
# PATH via GATE_PATH and any stub exit codes in the environment.
run_gate() {
  : > "$tmp/invocations.log"
  out=$(env PATH="$GATE_PATH" IDAPTIK_BURBLE_DIR="$3" \
    CARGO_STUB_EXIT="${CARGO_STUB_EXIT:-0}" MIX_STUB_EXIT="${MIX_STUB_EXIT:-99}" \
    "$BASH_BIN" "$GATE" "$1" "$2" 2>&1)
  status=$?
}

expect_refusal() {
  # $1 = label, $2 = text the refusal must name.
  cases=$((cases + 1))
  if [ "$status" -eq 0 ]; then
    echo "FAIL: $1 was accepted by the session-loopback gate"
    failures=$((failures + 1))
    return
  fi
  case "$out" in
    *"$2"*) ;;
    *)
      echo "FAIL: $1 refused, but output does not name '$2'; output: $out"
      failures=$((failures + 1))
      return
      ;;
  esac
  if [ -s "$tmp/invocations.log" ]; then
    echo "FAIL: $1 refused only after invoking: $(cat "$tmp/invocations.log")"
    failures=$((failures + 1))
    return
  fi
  echo "ok: $1 refused before any build/relay start, naming '$2'"
}

# 1. mix missing (cargo stub present, must not be invoked).
make_stub cargo
GATE_PATH="$tmp/bin" run_gate "$tmp/capture.json" "$tmp/live.json" "$tmp/burble"
expect_refusal "missing mix" "FAIL: mix (Elixir) is required"

# 2. cargo missing (mix stub present, must not be invoked).
rm "$tmp/bin/cargo"
make_stub mix
GATE_PATH="$tmp/bin" run_gate "$tmp/capture.json" "$tmp/live.json" "$tmp/burble"
expect_refusal "missing cargo" "FAIL: cargo (Rust) is required"

# Both stubs present for the remaining cases.
make_stub cargo

# 3. Capture script missing.
GATE_PATH="$tmp/bin" run_gate "$tmp/no-capture.json" "$tmp/live.json" "$tmp/burble"
expect_refusal "missing capture script" "FAIL: script not found: $tmp/no-capture.json"

# 4. Live script missing.
GATE_PATH="$tmp/bin" run_gate "$tmp/capture.json" "$tmp/no-live.json" "$tmp/burble"
expect_refusal "missing live script" "FAIL: live script not found: $tmp/no-live.json"

# 5. Burble repo missing.
mkdir -p "$tmp/no-burble"
GATE_PATH="$tmp/bin" run_gate "$tmp/capture.json" "$tmp/live.json" "$tmp/no-burble"
expect_refusal "missing burble repo" "FAIL: burble not found at $tmp/no-burble"

# Paired positive: preflight satisfied, gate proceeds to build. The
# cargo stub exits 42; the gate (set -e) must surface 42, name the
# build stage, invoke cargo build, and never invoke mix.
cases=$((cases + 1))
CARGO_STUB_EXIT=42 GATE_PATH="$tmp/bin" run_gate "$tmp/capture.json" "$tmp/live.json" "$tmp/burble"
if [ "$status" -eq 42 ] \
  && case "$out" in *"== build"*) true ;; *) false ;; esac \
  && grep -q '^cargo build' "$tmp/invocations.log" \
  && ! grep -q '^mix' "$tmp/invocations.log"; then
  echo "ok: satisfied preflight proceeds to the build stage (cargo stub exit 42 surfaced, mix never invoked)"
else
  echo "FAIL: satisfied preflight did not proceed cleanly to build; status=$status output: $out invocations: $(cat "$tmp/invocations.log")"
  failures=$((failures + 1))
fi

# 6. Relay port already answering: an unverified listener must be
# refused, never trusted. Cargo stub succeeds so the gate reaches the
# port check; mix must still never be invoked.
if ! curl --noproxy '*' -fsS --connect-timeout 2 --max-time 3 "http://127.0.0.1:4002/" >/dev/null 2>&1; then
  python3 -m http.server 4002 --bind 127.0.0.1 >/dev/null 2>&1 &
  listener_pid=$!
  tries=0
  until curl --noproxy '*' -fsS --connect-timeout 2 --max-time 3 "http://127.0.0.1:4002/" >/dev/null 2>&1; do
    tries=$((tries + 1))
    if [ "$tries" -ge 50 ]; then
      echo "FAIL: throwaway listener on port 4002 never answered; cannot exercise the refusal"
      failures=$((failures + 1))
      cases=$((cases + 1))
      echo "session-loopback negative controls: $cases checks, $failures failures"
      exit 1
    fi
    sleep 0.1
  done
fi
CARGO_STUB_EXIT=0 GATE_PATH="$tmp/bin" run_gate "$tmp/capture.json" "$tmp/live.json" "$tmp/burble"
# Cargo build legitimately ran before this refusal; only mix (relay
# start) must be absent from the invocation log.
cases=$((cases + 1))
if [ "$status" -ne 0 ] \
  && case "$out" in *"FAIL: port 4002 is already answering; refusing to reuse an unverified relay"*) true ;; *) false ;; esac \
  && ! grep -q '^mix' "$tmp/invocations.log"; then
  echo "ok: already-answering relay port refused as unverified, mix never invoked"
else
  echo "FAIL: already-answering relay port not refused cleanly; status=$status output: $out invocations: $(cat "$tmp/invocations.log")"
  failures=$((failures + 1))
fi
[ -n "$listener_pid" ] && kill "$listener_pid" 2>/dev/null
listener_pid=""

echo "session-loopback negative controls: $cases checks, $failures failures"
[ "$failures" -eq 0 ]
