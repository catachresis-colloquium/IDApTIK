#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# evidence_receipt.sh fmt|supply-chain|runtime-smoke   (#296)
#
# Runs one check and reports what it is worth as evidence:
#   items=N         how much the tool itself says it examined
#   control=red     a planted fault, put through the same tool, was refused for
#                   its own reason; `green` if it was accepted
#   revision=SHA    the commit looked at; absent when tracked files are modified
# Lines go to stdout and to $GITHUB_OUTPUT. The verdict job judges them.
#
# It runs the check itself and trusts no earlier step, so a job whose check step
# has been made harmless still reports the truth. Exit: the check's own status,
# or 2 when it could not be run. A missing line is never a pass.
set -uo pipefail

cd "$(dirname "$0")/.." || exit 2
name=${1:-}
tmp=$(mktemp -d) || exit 2
cleanup() { git worktree remove --force "$tmp/tree" >/dev/null 2>&1; rm -rf "$tmp"; }
trap cleanup EXIT

say() { echo "$1"; if [[ -n "${GITHUB_OUTPUT:-}" ]]; then echo "$1" >> "$GITHUB_OUTPUT"; fi; }
stop() { echo "evidence-receipt: $1" >&2; exit "$2"; }
# require STATUS LOG: the check must have passed before anything is claimed
require() { [[ "$1" -eq 0 ]] || { tail -40 "$2" >&2; stop "$name failed (exit $1)" "$1"; }; }

revision=$(git rev-parse --verify HEAD) || stop "not a git checkout" 2
command -v cargo >/dev/null 2>&1 || stop "cargo is missing; the check was not run" 2

items=0 control=
case "$name" in
  fmt)
    cargo fmt --all -- --check -v > "$tmp/log" 2>&1; require $? "$tmp/log"
    items=$(grep '^Formatting ' "$tmp/log" | sort -u | wc -l)
    # The fault goes into a separate checkout of the same commit.
    git worktree add -q --detach "$tmp/tree" "$revision" || stop "no checkout for the planted fault" 2
    planted=crates/idaptik-kernel/src/lib.rs
    printf '\nfn  planted( ){}\n' >> "$tmp/tree/$planted"
    if (cd "$tmp/tree" && cargo fmt --all -- --check) > "$tmp/planted" 2>&1; then control=green
    elif grep -q "^Diff in .*/$planted" "$tmp/planted"; then control=red
    else tail -20 "$tmp/planted" >&2; echo "planted fault: refused, but not for its own reason" >&2; fi
    ;;
  supply-chain)
    cargo deny --version > /dev/null 2>&1 || stop "cargo-deny is missing; the check was not run" 2
    cargo deny check --hide-inclusion-graph > "$tmp/log" 2>&1; require $? "$tmp/log"
    # cargo-deny ends with one word per family: advisories, bans, licenses, sources.
    items=$(tail -1 "$tmp/log" | grep -oE '(advisories|bans|licenses|sources) ok' | wc -l)
    # Banned crates under this repository's own deny.toml. Covers the ban list only.
    bash tests/supply_chain_banned_crate_test.sh > "$tmp/planted" 2>&1
    case $? in 0) control=red ;; 1) control=green ;; esac
    [[ "$control" = red ]] || tail -20 "$tmp/planted" >&2
    ;;
  runtime-smoke)
    cargo test --locked -p idaptik-tui --test runtime_smoke > "$tmp/log" 2>&1; require $? "$tmp/log"
    # Nothing counts unless the real program was driven, not only the stubs.
    if grep -q '^test real_tui_boots_paints_and_quits_cleanly \.\.\. ok$' "$tmp/log"; then
      items=$(sed -n 's/^test result: ok\. \([0-9]*\) passed.*/\1/p' "$tmp/log" | head -1)
    fi
    # Stub programs that each break one rule and must be refused.
    if grep -q '^test rejects_[a-z_]* \.\.\. ok$' "$tmp/log"; then control=red; fi
    ;;
  *) stop "usage: evidence_receipt.sh fmt|supply-chain|runtime-smoke" 2 ;;
esac

say "items=${items:-0}"
if [[ -n "$control" ]]; then say "control=$control"; fi
if git diff --quiet HEAD --; then say "revision=$revision"
else echo "tracked files are modified, so this is not evidence about $revision" >&2; fi
exit 0
