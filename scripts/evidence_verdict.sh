#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# evidence_verdict.sh NEEDS_JSON     judge a verdict job's `needs` context (CI)
# evidence_verdict.sh --local        run every declared check here, then judge
#
# The judge is hyperpolymath/proven-cicd-and-workflows at the commit below,
# built from the C it ships (gcc and libgmp). What is proved is that a declared
# check which is missing, empty, uncontrolled or reported twice cannot pass. Not
# proved: that the registry is complete, or that receipts are honest.
#
# Exit: 0 every declared check counts, 1 one does not, 2 no verdict.
set -euo pipefail

JUDGE_REPO=https://github.com/hyperpolymath/proven-cicd-and-workflows
JUDGE_REF=a2bcc77b6408c59687dbba4c95a27ee1df585050

here=$(cd "$(dirname "$0")/.." && pwd)
registry=$here/config/evidence-registry.txt
notrun() { echo "evidence-verdict: $1; NO VERDICT" >&2; exit 2; }
[[ $# -eq 1 ]] || notrun "usage: evidence_verdict.sh NEEDS_JSON | --local"
for tool in git gcc jq; do command -v "$tool" >/dev/null 2>&1 || notrun "$tool is missing"; done
subject=$(git -C "$here" rev-parse --verify HEAD) || notrun "not a git checkout"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

suite=${EVIDENCE_JUDGE_DIR:-$tmp/suite}
if [[ ! -d "$suite/.git" ]]; then
  git init -q "$suite"
  git -C "$suite" fetch -q --no-tags --depth=1 "$JUDGE_REPO" "$JUDGE_REF" || notrun "the judge could not be fetched"
  git -C "$suite" checkout -q --detach FETCH_HEAD
fi
[[ "$(git -C "$suite" rev-parse HEAD)" = "$JUDGE_REF" ]] || notrun "the judge is not at its pinned commit"
[[ -z "$(git -C "$suite" status --porcelain)" ]] || notrun "the judge's checkout has been modified"
bash "$suite/scripts/build-registry-judge.sh" "$tmp/judge" || notrun "the judge did not build"

# A judge that cannot say no is not used. One set must pass, and switching off
# any single declared check must block it.
names=$(grep -vE '^[[:space:]]*(#|$)' "$registry") || notrun "the registry declares nothing"
jq -Rn --arg sha "$subject" \
  '[inputs | {key: ., value: {result: "success", outputs: {items: "1", control: "red", revision: $sha}}}] | from_entries' \
  <<<"$names" > "$tmp/good.json"
"$tmp/judge" "$registry" "$tmp/good.json" "$subject" > "$tmp/said" || { cat "$tmp/said" >&2; notrun "the judge refused a sound set"; }
while read -r check; do
  jq --arg c "$check" '.[$c].result = "skipped"' "$tmp/good.json" > "$tmp/bad.json"
  rc=0; "$tmp/judge" "$registry" "$tmp/bad.json" "$subject" > "$tmp/said" || rc=$?
  { [[ "$rc" -eq 1 ]] && grep -q "^BLOCK $check: the job was skipped" "$tmp/said"; } ||
    { cat "$tmp/said" >&2; notrun "the judge did not block a skipped $check"; }
done <<<"$names"
echo "judge self-test: passes a sound set, blocks each of $(wc -l <<<"$names") checks when it is switched off"

if [[ "$1" = --local ]]; then
  echo '{}' > "$tmp/needs.json"
  while read -r check; do
    echo "== $check"; result=success
    env -u GITHUB_OUTPUT bash "$here/scripts/evidence_receipt.sh" "$check" < /dev/null > "$tmp/receipt" || result=failure
    cat "$tmp/receipt"
    outputs=$(jq -Rn '[inputs | capture("^(?<key>[a-z]+)=(?<value>.*)$")] | from_entries' < "$tmp/receipt")
    jq --arg c "$check" --arg r "$result" --argjson o "$outputs" '.[$c] = {result: $r, outputs: $o}' \
      "$tmp/needs.json" > "$tmp/next.json"
    mv "$tmp/next.json" "$tmp/needs.json"
  done <<<"$names"
  needs=$tmp/needs.json
else
  needs=$1
fi
echo "== verdict for $subject"
"$tmp/judge" "$registry" "$needs" "$subject"
