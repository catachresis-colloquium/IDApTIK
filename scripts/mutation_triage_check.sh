#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Validate survivor triage for a cargo-mutants run on idaptik-core
# (#310): every mutant listed in mutants.out/missed.txt must have
# exactly one triage-ledger entry, and every ledger entry must name a
# mutant in that run. This validates triage evidence; it does not run
# cargo-mutants and it does not create a baseline. A run that was not
# recorded cannot pass by construction -- missing files are a
# failure, never a skip. Counts are reported by outcome only; there
# is deliberately no mutation score or percentage.
#
# Ledger format (tab-separated, '#' comments and blank lines ignored):
#   outcome <TAB> owner <TAB> justification <TAB> mutant
# outcome is one of: kill, equivalent, accepted-debt. Owner and
# justification must be non-empty for every outcome. The mutant field
# is the exact missed.txt line (path:line:col: description), so an
# entry goes stale -- and this check fails -- when code moves and the
# line is not re-triaged against the new run.
#
# Usage:
#   mutation_triage_check.sh mutants.out/missed.txt LEDGER.tsv
#   mutation_triage_check.sh --self-test
set -uo pipefail

fail() { printf 'mutation-triage: FAIL %s\n' "$1" >&2; exit 1; }

check() {
  local missed=$1 ledger=$2
  local f
  for f in "$missed" "$ledger"; do
    [ -f "$f" ] || fail "missing evidence file: $f"
  done

  local t; t="$(mktemp -d)"; trap "rm -rf $t" EXIT

  # Survivors: non-blank lines, exact text, sorted. An empty missed.txt
  # is a real result (zero survivors), not missing evidence -- but the
  # file itself must exist, checked above.
  grep -v '^[[:space:]]*$' "$missed" | sort > "$t/missed.sorted" || true
  if [ -n "$(uniq -d "$t/missed.sorted")" ]; then
    fail "duplicate survivor lines in $missed"
  fi

  # Validate ledger rows and extract the mutant column.
  awk -F '\t' '
    /^[[:space:]]*#/ || /^[[:space:]]*$/ { next }
    NF < 4 { print "row " NR ": expected 4 tab-separated fields" > "/dev/stderr"; bad=1; next }
    $1 != "kill" && $1 != "equivalent" && $1 != "accepted-debt" {
      print "row " NR ": outcome must be kill, equivalent or accepted-debt, got: " $1 > "/dev/stderr"; bad=1; next }
    $2 ~ /^[[:space:]]*$/ { print "row " NR ": owner is empty" > "/dev/stderr"; bad=1; next }
    $3 ~ /^[[:space:]]*$/ { print "row " NR ": justification is empty" > "/dev/stderr"; bad=1; next }
    {
      mutant = $4
      for (i = 5; i <= NF; i++) mutant = mutant "\t" $i
      if (mutant ~ /^[[:space:]]*$/) {
        print "row " NR ": mutant is empty" > "/dev/stderr"; bad=1; next }
      print mutant
      count[$1]++
    }
    END {
      if (bad) exit 1
      printf "%d %d %d\n", count["kill"], count["equivalent"], count["accepted-debt"] > counts_file
    }
  ' counts_file="$t/counts" "$ledger" > "$t/ledger-mutants" \
    || fail "invalid triage ledger: $ledger"

  sort "$t/ledger-mutants" > "$t/ledger.sorted"
  if [ -n "$(uniq -d "$t/ledger.sorted")" ]; then
    fail "duplicate triage entries in $ledger"
  fi

  local untriaged stale
  untriaged="$(comm -23 "$t/missed.sorted" "$t/ledger.sorted")"
  [ -z "$untriaged" ] || fail "untriaged survivor(s) in $missed:
$untriaged"
  stale="$(comm -13 "$t/missed.sorted" "$t/ledger.sorted")"
  [ -z "$stale" ] || fail "stale triage entr(ies) not in this run ($missed):
$stale"

  local survivors kill equivalent debt
  survivors="$(wc -l < "$t/missed.sorted" | tr -d ' ')"
  read -r kill equivalent debt < "$t/counts"
  echo "mutation-triage: ok ($survivors survivor(s) triaged: $kill kill, $equivalent equivalent, $debt accepted-debt)"
}

self_test() {
  local t; t="$(mktemp -d)"; trap "rm -rf $t" EXIT
  local m1='crates/idaptik-core/src/sim.rs:10:5: replace tick -> u64 with 0'
  local m2='crates/idaptik-core/src/sim.rs:20:5: replace ready -> bool with true'
  printf '%s\n%s\n' "$m1" "$m2" > "$t/missed.txt"
  printf '# ledger\nkill\towner-a\ttest added for tick bound\t%s\nequivalent\towner-b\tbranch is unreachable by construction\t%s\n' \
    "$m1" "$m2" > "$t/ledger.tsv"

  (check "$t/missed.txt" "$t/ledger.tsv") >/dev/null \
    || fail "self-test: fully triaged run rejected"

  # Zero survivors with an empty (comments-only) ledger is a pass.
  : > "$t/missed-empty.txt"
  printf '# no survivors\n' > "$t/ledger-empty.tsv"
  (check "$t/missed-empty.txt" "$t/ledger-empty.tsv") >/dev/null \
    || fail "self-test: zero-survivor run rejected"

  printf 'kill\towner-a\ttest added for tick bound\t%s\n' "$m1" > "$t/ledger-short.tsv"
  (check "$t/missed.txt" "$t/ledger-short.tsv") 2>/dev/null \
    && fail "self-test: untriaged survivor accepted"

  printf 'kill\towner-a\tjustification\t%s\nequivalent\towner-b\tjustification\t%s\naccepted-debt\towner-c\tjustification\tcrates/idaptik-core/src/gone.rs:1:1: replace f -> bool with true\n' \
    "$m1" "$m2" > "$t/ledger-stale.tsv"
  (check "$t/missed.txt" "$t/ledger-stale.tsv") 2>/dev/null \
    && fail "self-test: stale ledger entry accepted"

  printf 'ignore\towner-a\tjustification\t%s\nequivalent\towner-b\tjustification\t%s\n' \
    "$m1" "$m2" > "$t/ledger-bad-outcome.tsv"
  (check "$t/missed.txt" "$t/ledger-bad-outcome.tsv") 2>/dev/null \
    && fail "self-test: invalid outcome accepted"

  printf 'accepted-debt\t\tjustification\t%s\nequivalent\towner-b\tjustification\t%s\n' \
    "$m1" "$m2" > "$t/ledger-no-owner.tsv"
  (check "$t/missed.txt" "$t/ledger-no-owner.tsv") 2>/dev/null \
    && fail "self-test: accepted-debt without owner accepted"

  printf 'kill\towner-a\t\t%s\nequivalent\towner-b\tjustification\t%s\n' \
    "$m1" "$m2" > "$t/ledger-no-justification.tsv"
  (check "$t/missed.txt" "$t/ledger-no-justification.tsv") 2>/dev/null \
    && fail "self-test: entry without justification accepted"

  printf 'kill\towner-a\tjustification\t%s\nkill\towner-a\tjustification\t%s\nequivalent\towner-b\tjustification\t%s\n' \
    "$m1" "$m1" "$m2" > "$t/ledger-duplicate.tsv"
  (check "$t/missed.txt" "$t/ledger-duplicate.tsv") 2>/dev/null \
    && fail "self-test: duplicate triage entry accepted"

  (check "$t/missing-missed.txt" "$t/ledger.tsv") 2>/dev/null \
    && fail "self-test: missing missed.txt accepted"
  (check "$t/missed.txt" "$t/missing-ledger.tsv") 2>/dev/null \
    && fail "self-test: missing ledger accepted"

  echo "mutation-triage: self-test ok (triaged and zero-survivor runs pass; untriaged, stale, bad outcome, missing owner, missing justification, duplicate and missing evidence all fail)"
}

if [ "${1:-}" = "--self-test" ]; then self_test; exit 0; fi
[ $# -eq 2 ] || fail "usage: $0 mutants.out/missed.txt LEDGER.tsv"
check "$1" "$2"
