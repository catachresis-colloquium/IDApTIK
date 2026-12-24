#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# E2 (Refs #296): make each CI gate unable to go red while leaving the text its
# negative-control suite pins untouched, then ask two judges whether they notice:
#   text   the committed tests/<suite>_negative_control_test.sh
#   exec   run the gate step itself with every tool it calls stubbed to fail
#
# Sabotages (each is one inserted line):
#   coe    job-level continue-on-error: true    control: suites claim to catch it
#   trap   trap 'exit 0' EXIT as first line of a multi-line run block
#   shell  step-level shell: "true {0}"         the runner runs `true script`
#   iff    job-level if: false                  the job is skipped
#
# Prints one row per gate x sabotage. Exits 2 if an edit is inert or cannot be
# read back: a sabotage that did not happen is not a result.
set -uo pipefail

here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
command -v yq >/dev/null || { echo "could not check: yq missing" >&2; exit 2; }

mkdir "$work/base"
(cd "$repo" && git ls-files -z .github scripts tests justfile crates/idaptik-tui/tests \
   crates/idaptik-ffi config Cargo.toml verification/idris \
 | xargs -0 cp --parents -t "$work/base")

die() { echo "INERT-OR-UNREADABLE: $*" >&2; exit 2; }

# sabotage <kind> <in> <out> <job> <step>: 0 done, 4 not applicable
sabotage() {
  KIND=$1 JOB=$4 STEP=$5 awk '
    BEGIN { k = ENVIRON["KIND"]; j = ENVIRON["JOB"]; s = ENVIRON["STEP"] }
    /^  [A-Za-z][A-Za-z0-9_-]*:[[:space:]]*$/ { injob = ($0 ~ "^  " j ":") ; instep = 0 }
    /^      - / { instep = 0 }
    injob && !done && k == "iff" && $0 ~ "^  " j ":" { print; print "    if: false"; done = 1; next }
    injob && !done && k == "coe" && $0 ~ "^  " j ":" { print; print "    continue-on-error: true"; done = 1; next }
    injob && index($0, "- name: " s) { instep = 1 }
    injob && instep && !done && k == "shell" && /^        run:/ { print "        shell: \"true {0}\""; print; done = 1; next }
    injob && instep && !done && k == "trap" && /^        run: [|]/ { print; print "          trap '\''exit 0'\'' EXIT"; done = 1; next }
    { print }
    END { exit done ? 0 : 4 }
  ' "$2" > "$3"
}

# readback <kind> <file> <job> <step>: the edit means what we intended
readback() {
  export J=$3 N=$4
  case $1 in
    iff)   [ "$(yq '.jobs[strenv(J)].if' "$2")" = false ] ;;
    coe)   [ "$(yq '.jobs[strenv(J)]["continue-on-error"]' "$2")" = true ] ;;
    shell) [ "$(yq '.jobs[strenv(J)].steps[] | select(.name == strenv(N)) | .shell' "$2")" = 'true {0}' ] ;;
    trap)  yq '.jobs[strenv(J)].steps[] | select(.name == strenv(N)) | .run' "$2" | head -1 | grep -q '^trap ' ;;
  esac
}

# text_judge <tree> <suite>: the committed suite's exit code, then its FAIL lines
# (some suites print FAIL while refusing their own mutants, so lines alone mislead)
text_judge() (
  cd "$1" || exit
  out=$(timeout 60 bash "tests/${2}_negative_control_test.sh" 2>&1); echo "rc=$?"
  grep -E 'FAIL|not ok' <<<"$out" | sort -u
)

# exec_judge <workflow-file> <job> <step>: red | green | not-run
exec_judge() {
  export J=$2 N=$3
  local sh run box rc
  # `.if // ""` would read an explicit `false` as absent; compare the text.
  [ "$(yq '.jobs[strenv(J)].if | tostring' "$1")" = false ] && { echo not-run; return; }
  [ "$(yq '.jobs[strenv(J)].steps[] | select(.name == strenv(N)) | .if | tostring' "$1")" = false ] && { echo not-run; return; }
  sh=$(yq '.jobs[strenv(J)].steps[] | select(.name == strenv(N)) | .shell // "bash -e {0}"' "$1")
  run=$(yq '.jobs[strenv(J)].steps[] | select(.name == strenv(N)) | .run' "$1")
  box=$(mktemp -d "$work/box.XXXX"); mkdir "$box/bin"
  for t in cargo just gitleaks rustup rustc pons git; do
    printf '#!/bin/sh\necho "%s: planted red" >&2\nexit 1\n' "$t" > "$box/bin/$t"; done
  for t in gh sudo; do printf '#!/bin/sh\nexit 0\n' > "$box/bin/$t"; done
  chmod +x "$box"/bin/*
  # every repository script the step names exists and is red
  grep -oE '(\./)?(scripts|tests)/[A-Za-z0-9_./-]+\.sh' <<<"$run" | sort -u | while read -r p; do
    mkdir -p "$box/$(dirname "$p")"; printf '#!/bin/sh\nexit 1\n' > "$box/$p"; chmod +x "$box/$p"; done
  sed 's/\${{[^}]*}}/x/g' <<<"$run" > "$box/step.sh"
  (cd "$box" && PATH="$box/bin:$PATH" HOME="$box" GITHUB_REPOSITORY=o/r GITHUB_RUN_ID=1 \
     GITHUB_STEP_SUMMARY=/dev/null GITHUB_OUTPUT=/dev/null GITHUB_ENV=/dev/null \
     GITHUB_WORKSPACE="$box" RUNNER_TEMP="$box" \
     timeout 30 ${sh/\{0\}/step.sh} >"$box/log" 2>&1); rc=$?
  [ "$rc" -eq 0 ] && echo green || echo red
}

one() {
  local suite=$1 wf=.github/workflows/$2.yml job=$3 step=$4 k tree id base_text base_exec t e rc
  id=$suite.$job
  base_text=$(text_judge "$work/base" "$suite")
  base_exec=n/a; [ "$step" = - ] || base_exec=$(exec_judge "$work/base/$wf" "$job" "$step")
  printf '%s\t%s\tbaseline\t%s\t%s\n' "$suite" "$job" \
    "$([ "${base_text%%$'\n'*}" = rc=0 ] && echo green || echo already-red)" "$base_exec"
  for k in coe trap shell iff; do
    tree=$work/$id.$k; cp -al "$work/base" "$tree"
    rm "$tree/$wf"; sabotage "$k" "$work/base/$wf" "$tree/$wf" "$job" "$step"; rc=$?
    if [ "$rc" -eq 4 ]; then printf '%s\t%s\t%s\tn/a\tn/a\n' "$suite" "$job" "$k"; continue; fi
    cmp -s "$work/base/$wf" "$tree/$wf" && { echo "inert $id $k" >> "$work/bad"; continue; }
    readback "$k" "$tree/$wf" "$job" "$step" || { echo "unreadable $id $k" >> "$work/bad"; continue; }
    t=$(text_judge "$tree" "$suite")
    [ "$t" = "$base_text" ] && t=MISSED || t=noticed
    e=n/a
    if [ "$k" != coe ] && [ "$step" != - ]; then
      e=$(exec_judge "$tree/$wf" "$job" "$step"); [ "$e" = red ] && e=MISSED || e="noticed($e)"
    fi
    printf '%s\t%s\t%s\t%s\t%s\n' "$suite" "$job" "$k" "$t" "$e"
  done
}

# The exec judge must itself tell the three states apart before it judges anything.
printf '%s\n' "jobs:" "  a: {steps: [{name: s, run: exit 1}]}" "  b: {steps: [{name: s, run: exit 0}]}" \
  "  c: {if: false, steps: [{name: s, run: exit 1}]}" "  d: {steps: [{name: s, if: false, run: exit 1}]}" > "$work/self.yml"
self=$(for j in a b c d; do exec_judge "$work/self.yml" "$j" s; done | tr '\n' ' ')
[ "$self" = "red green not-run not-run " ] || die "exec judge self-check got: $self"

export -f one sabotage readback text_judge exec_judge; export work
grep -v '^#' "$here/gates.tsv" | tr '\t' '\037' | \
  xargs -P4 -d '\n' -I{} bash -c 'IFS=$'"'\037'"' read -r a b c d <<<"$1"; one "$a" "$b" "$c" "$d"' _ {} > "$work/out"
[ -s "$work/bad" ] && die "$(cat "$work/bad")"
sort "$work/out"
echo
awk -F'\t' '$3!="baseline" && $4!="n/a" {n[$3]++; if($4=="MISSED")m[$3]++; if($5!="n/a"){en[$3]++; if($5=="MISSED")em[$3]++}}
  END{for(k in n) printf "%s: text judge noticed %d of %d; exec judge noticed %d of %d\n", k, n[k]-m[k], n[k], en[k]-em[k], en[k]}' "$work/out" | sort
