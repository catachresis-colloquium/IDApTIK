# shellcheck shell=bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Runs inside private_session_check, with disposable credentials, bin and start_host.
paired_lobby_check() (
  set -euo pipefail
  local hacker_screen launched i
  local workers=() host='' protocol role round left right started elapsed
  cleanup_paired() {
    local pid
    for pid in "${workers[@]}"; do kill -TERM -- "-$pid" 2>/dev/null || true; done
    if [[ -n $host ]]; then kill "$host" 2>/dev/null || true; wait "$host" || true; fi
  }
  trap cleanup_paired EXIT
  export BURBLE_GAME_SETTINGS_FILE="$tmp/paired-mission.json"
  echo '{"seed":987654,"difficulty":"standard","max_ticks":360}' > "$BURBLE_GAME_SETTINGS_FILE"
  for role in hacker infiltrator; do
    "$bin/idaptik-netplay" pair "$role.profile" --role "$role" \
      --url "wss://$bind:$BURBLE_GAME_PORT/voice/websocket" --tls-ca ca.pem --tls-cert "$role.pem" --tls-key "$role.key"
  done

  launch_terminal() {
    local role=$1 label=$2 input=$3 cmd
    printf -v cmd 'stty rows 30 cols 120; exec %q play %q --out %q' \
      "$bin/idaptik-netplay" "$role.profile" "$round-$role.json"
    TERM=xterm SHELL=/bin/bash setsid script -qefc "$cmd" /dev/null <&"$input" > "$label.tty" 2>&1 &
    launched=$!
    workers+=("$launched")
  }
  await_screen() {
    local screen=$1 pid=$2 label=$3 i
    # Ratatui's incremental paint splits words with cursor moves.
    for ((i=0; i<500; i++)); do
      if grep -aqF "$label" "$screen"; then return; fi
      kill -0 "$pid" 2>/dev/null || break
      sleep 0.08
    done
    echo "Seat did not display $label in $screen" >&2
    return 1
  }
  require_stopped() {
    local screen
    for screen in "$@"; do
      if grep -aqF 'vantage' "$screen"; then echo "Mission advanced before both Ready in $screen" >&2; return 1; fi
    done
  }
  for round in admission-v1 0.8; do
    protocol=$round
    start_host "paired-$round"
    mkfifo "$round-left" "$round-right"
    exec 3<>"$round-left" 4<>"$round-right"
    launch_terminal infiltrator "$round-a" 3; left=$launched
    launch_terminal hacker "$round-b" 4; right=$launched
    await_screen "$round-a.tty" "$left" "Partner:"
    await_screen "$round-b.tty" "$right" "Partner:"
    printf '\r' >&4
    if [[ $round == admission-v1 ]]; then
      sleep 31
      require_stopped "$round-a.tty" "$round-b.tty"
      kill -TERM -- "-$right"; wait "$right" || true
      launch_terminal hacker "$round-return" 4; right=$launched
      await_screen "$round-return.tty" "$right" "Partner:"
      printf '\r' >&3
      sleep 2
      require_stopped "$round-a.tty" "$round-return.tty"
    else
      sleep 2
      require_stopped "$round-a.tty" "$round-b.tty"
    fi
    # Both admitted processes disappear before any gameplay. Neither has a
    # running snapshot. Re-form this epoch's lobby with two fresh decisions.
    kill -TERM -- "-$left" "-$right"
    wait "$left" || true
    wait "$right" || true
    launch_terminal infiltrator "$round-both-a" 3; left=$launched
    launch_terminal hacker "$round-both-b" 4; right=$launched
    await_screen "$round-both-a.tty" "$left" 'Partner:'
    await_screen "$round-both-b.tty" "$right" 'Partner:'
    printf '\r' >&3
    sleep 1
    require_stopped "$round-both-a.tty" "$round-both-b.tty"
    started=$(date +%s%3N)
    printf '\r' >&4
    hacker_screen=$round-both-b.tty
    # Pause from the field seat, resume from the hacker seat, then use genuine
    # hacker controls after the shared pause. The run budget counts paused steps.
    await_screen "$hacker_screen" "$right" 'vantage'
    printf '\t' >&3
    await_screen "$hacker_screen" "$right" 'PAUSED'
    kill -TERM -- "-$right"; wait "$right" || true
    launch_terminal hacker "$round-midgame" 4; right=$launched
    await_screen "$round-midgame.tty" "$right" 'PAUSED'
    printf 'p2' >&4
    await_screen "$round-midgame.tty" "$right" 'received'
    printf '\t' >&4
    await_screen "$round-midgame.tty" "$right" 'resumed'
    printf 'p2' >&4
    for ((i=0; i<500; i++)); do
      [[ -s "$round-infiltrator.json" && -s "$round-hacker.json" ]] && break
      sleep 0.1
    done
    test -s "$round-infiltrator.json" && test -s "$round-hacker.json" || return 1
    elapsed=$(( $(date +%s%3N) - started ))
    if (( elapsed < 5600 )); then echo "360 lockstep steps finished in only ${elapsed}ms" >&2; return 1; fi
    cmp "$round-infiltrator.json" "$round-hacker.json"
    jq -e '
      [.event_log[].event] as $e |
      .final_snapshot.tick > 0 and .final_snapshot.tick <= 360 and .debrief == null and
      (["Paused","HackerInputPaused","Resumed","PivotOpened","DoorRouted","DoorHoldActive"] - $e == [])
    ' "$round-hacker.json" >/dev/null
    wait "$left"; wait "$right"; workers=()
    echo "PASS $round: fresh readiness, 360 lockstep steps in ${elapsed}ms, byte-identical results from the same profiles"
    # Both lost live state must fail promptly, without silently restarting.
    launch_terminal infiltrator "$round-ended-a" 3; left=$launched
    launch_terminal hacker "$round-ended-b" 4; right=$launched
    for ((i=0; i<150; i++)); do
      grep -aqF 'checkpoint' "$round-ended-a.tty" && grep -aqF 'checkpoint' "$round-ended-b.tty" && break
      sleep 0.1
    done
    grep -aqF 'checkpoint' "$round-ended-a.tty"
    grep -aqF 'checkpoint' "$round-ended-b.tty"
    if wait "$left"; then return 1; fi
    if wait "$right"; then return 1; fi
    workers=()
    kill "$host"; wait "$host" || true; host=''
    exec 3>&- 4>&-
  done
)
