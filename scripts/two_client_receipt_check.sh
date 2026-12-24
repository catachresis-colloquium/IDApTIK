#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Validate a recorded two-client private-session run (#211): both seats
# completed, both confirmed the peer event-log digest, and both result
# artifacts are byte-identical (and equal to the headless reference,
# when given). This validates evidence; it does not create it. A run
# that was not recorded cannot pass by construction -- missing files
# are a failure, never a skip.
#
# Usage:
#   two_client_receipt_check.sh INFILTRATOR.meta HACKER.meta \
#       INFILTRATOR/result.json HACKER/result.json [reference.json]
#   two_client_receipt_check.sh --self-test
set -uo pipefail

fail() { printf 'two-client-receipt: FAIL %s\n' "$1" >&2; exit 1; }

check() {
  local i_meta=$1 h_meta=$2 i_result=$3 h_result=$4 reference=${5:-}
  command -v jq >/dev/null || fail "jq is required"
  local f
  for f in "$i_meta" "$h_meta" "$i_result" "$h_result" ${reference:+"$reference"}; do
    [ -s "$f" ] || fail "missing or empty evidence file: $f"
  done
  jq -e '.status == "completed" and .peer_digest_match == true' "$i_meta" >/dev/null \
    || fail "infiltrator seat did not complete with matching peer digest: $i_meta"
  jq -e '.status == "completed" and .peer_digest_match == true' "$h_meta" >/dev/null \
    || fail "hacker seat did not complete with matching peer digest: $h_meta"
  cmp -s "$i_result" "$h_result" \
    || fail "seat result artifacts differ: $i_result vs $h_result"
  if [ -n "$reference" ]; then
    cmp -s "$i_result" "$reference" \
      || fail "seat result differs from headless reference: $reference"
  fi
  echo "two-client-receipt: ok (both seats completed, peer digests matched, artifacts byte-identical)"
}

self_test() {
  local t; t="$(mktemp -d)"; trap "rm -rf $t" EXIT
  printf '{"status":"completed","peer_digest_match":true}\n' > "$t/i.meta"
  cp "$t/i.meta" "$t/h.meta"
  printf '{"debrief":"same"}\n' > "$t/i.json"; cp "$t/i.json" "$t/h.json"; cp "$t/i.json" "$t/ref.json"
  (check "$t/i.meta" "$t/h.meta" "$t/i.json" "$t/h.json" "$t/ref.json") >/dev/null \
    || fail "self-test: clean evidence rejected"
  printf '{"status":"completed","peer_digest_match":false}\n' > "$t/h.meta"
  (check "$t/i.meta" "$t/h.meta" "$t/i.json" "$t/h.json") 2>/dev/null \
    && fail "self-test: digest mismatch accepted"
  cp "$t/i.meta" "$t/h.meta"; printf '{"debrief":"different"}\n' > "$t/h.json"
  (check "$t/i.meta" "$t/h.meta" "$t/i.json" "$t/h.json") 2>/dev/null \
    && fail "self-test: differing artifacts accepted"
  (check "$t/i.meta" "$t/h.meta" "$t/i.json" "$t/missing.json") 2>/dev/null \
    && fail "self-test: missing evidence accepted"
  echo "two-client-receipt: self-test ok (clean passes; digest mismatch, differing artifacts, missing evidence all fail)"
}

if [ "${1:-}" = "--self-test" ]; then self_test; exit 0; fi
[ $# -ge 4 ] || fail "usage: $0 INFILTRATOR.meta HACKER.meta INFILTRATOR/result.json HACKER/result.json [reference.json]"
check "$@"
