#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# E3 (Refs #296): do the proofs check, does weakening the judge break the proof
# that names the weakness, and is the estate kernel blind to a lost receipt?
#
# ESTATE_KERNEL=<clone of hyperpolymath/proven-cicd-and-workflows> enables the
# last probe. Exit 0 all as predicted, 1 a prediction failed, 2 could not check.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
for t in idris2 agda; do command -v $t >/dev/null || { echo "could not check: $t missing" >&2; exit 2; }; done
idris2 --version; agda --version | head -1
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
n=0 bad=0
note() { n=$((n + 1)); if [ "$1" = ok ]; then echo "ok   $2"; else echo "FAIL $2"; bad=$((bad + 1)); fi; }
idr() { (cd "$1" && idris2 --check "$2" 2>&1); }

cp "$here/Evidence.idr" "$here/ReceiptLoss.agda" "$tmp/"
if idr "$tmp" Evidence.idr >"$tmp/log"; then note ok "Evidence.idr checks"; else cat "$tmp/log"; exit 1; fi
if (cd "$tmp" && agda ReceiptLoss.agda) >"$tmp/log" 2>&1; then note ok "ReceiptLoss.agda checks (--safe --without-K)"; else cat "$tmp/log"; exit 1; fi
if sed 's/--.*//; s/|||.*//' "$tmp/Evidence.idr" | grep -nE 'believe_me|assert_|postulate|partial|covering|%unsafe'; then note no "no escapes"; else note ok "no escapes in Evidence.idr"; fi

# mutant <label> <theorem that must break> <sed script>
mutant() {
  local d; d=$(mktemp -d "$tmp/m.XXXX")
  sed "$3" "$here/Evidence.idr" > "$d/Evidence.idr"
  if cmp -s "$here/Evidence.idr" "$d/Evidence.idr"; then note no "$1: INERT mutant"; return; fi
  if idr "$d" Evidence.idr >"$d/log"; then note no "$1: survived"
  elif grep -q "$2" "$d/log"; then note ok "$1: killed by $2"
  else note no "$1: broke for another reason"; head -5 "$d/log"; fi
}
mutant "zero items accepted"          zeroItemsCannotPass    's/^ok (MkReceipt _ (Green (S _)) True) = True/ok (MkReceipt _ (Green _) True) = True/'
mutant "control witness ignored"      uncontrolledCannotPass 's/^ok (MkReceipt _ (Green (S _)) True) = True/ok (MkReceipt _ (Green (S _)) _) = True/'
mutant "could-not-check accepted"     couldNotCheckCannotPass 's/^ok _ = False/ok (MkReceipt _ CouldNotCheck _) = True\nok _ = False/'
mutant "missing receipt accepted"     missingCannotPass      's/^settled \[r\] = ok r/settled [] = True\nsettled [r] = ok r/'
mutant "empty registry accepted"      emptyRegistryCannotPass 's/^passes \[\] rs = False/passes [] rs = True/'
mutant "judge always says no"         positiveControl        's/^ok (MkReceipt _ (Green (S _)) True) = True/ok (MkReceipt _ (Green (S _)) True) = False/'

if [ -z "${ESTATE_KERNEL:-}" ]; then
  echo "could not check: estate kernel probe (ESTATE_KERNEL unset)"; exit $((bad ? 1 : 2))
fi
mkdir "$tmp/k"; cp -R "$ESTATE_KERNEL/src/Assurance" "$tmp/k/Assurance" || exit 2
cat > "$tmp/k/Probe.idr" <<'I'
module Probe
import Assurance.Verdict
Good, Bad : Observation
Good = MkObservation Mandatory Applies CompletedSuccess CurrentRevision AdmissionVerified
Bad  = MkObservation Mandatory Applies CompletedFailure CurrentRevision AdmissionVerified
-- The failing check blocks while its observation is present ...
present : decide [Good, Bad] = Blocked
present = Refl
-- ... and the same run passes once that observation goes missing.
lost : decide [Good] = Passed
lost = Refl
I
if idr "$tmp/k" Probe.idr >"$tmp/log"; then note ok "estate kernel @ $(git -C "$ESTATE_KERNEL" rev-parse --short HEAD): losing a failing observation turns Blocked into Passed"
else note no "estate kernel probe"; head "$tmp/log"; fi
echo "$n predictions, $bad failed"; [ "$bad" -eq 0 ]
