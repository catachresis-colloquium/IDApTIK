#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Guard against GitHub's negation-blind auto-close parser
# (Refs issue 296).
#
# Three times in two days a merged IDApTIK pull request
# auto-closed an issue its body explicitly said must stay
# open: issue 309 on PR 400, issue 334 on PR 402, and
# issue 296 on PR 401. In each case the body contained a
# sentence of the shape "this does not <keyword> issue
# <number>" with the number written as a hash reference.
# GitHub's closing-keyword parser does not read negation:
# a closing keyword immediately before an issue reference
# registers that issue for auto-close on merge, whatever
# the surrounding sentence says. The watchdog then had to
# reopen each issue by hand.
#
# This checker makes that shape fail before the text is
# posted. Run it over a pull-request body, a commit
# message, or any other text that will reach GitHub:
#
#   bash scripts/check-pr-closing-keywords.sh body.md
#   bash scripts/check-pr-closing-keywords.sh - < body.md
#
# Every closing keyword (the close / fix / resolve family,
# all tenses GitHub recognises) immediately before an
# issue reference is a violation, negated or not, unless
# that exact issue is declared intentional with --allow:
#
#   bash scripts/check-pr-closing-keywords.sh \
#     --allow 310 body.md
#   bash scripts/check-pr-closing-keywords.sh \
#     --allow owner/repo#22 body.md
#
# --allow takes a bare number for a same-repository
# reference, or owner/repo#number for a cross-repository
# reference, and may be repeated. Intentional closure is
# therefore an explicit declaration, never an accident of
# prose. The safe way to say an issue stays open is to
# keep the keyword and the hash reference apart, for
# example "Refs issue 296 only; no auto-close intended"
# or a bare "Refs" hash reference with no closing keyword
# before it.
#
# Scope, stated plainly: this checks the text it is given,
# offline. It does not read GitHub, it does not stop a
# merge, and CI step wiring needs the maintainer workflow
# patch (the fixtures-and-must job enumerates steps). It
# is fail-closed: no input, a missing file, or an unknown
# option is an error (exit 2), never a pass. Violations
# exit 1 and name file, line, and the matched text.
set -u

usage() {
  echo "usage: check-pr-closing-keywords.sh [--allow N|owner/repo#N]... <file|->..." >&2
}

allow=""
files=""
while [ $# -gt 0 ]; do
  case "$1" in
    --allow)
      [ $# -ge 2 ] || { usage; exit 2; }
      case "$2" in
        ''|*[!A-Za-z0-9_./#-]*)
          echo "check-pr-closing-keywords: bad --allow value: $2" >&2
          exit 2
          ;;
      esac
      allow="$allow $2"
      shift 2
      ;;
    --)
      shift
      while [ $# -gt 0 ]; do files="$files $1"; shift; done
      ;;
    -*)
      if [ "$1" = "-" ]; then
        files="$files $1"
        shift
      else
        echo "check-pr-closing-keywords: unknown option: $1" >&2
        usage
        exit 2
      fi
      ;;
    *)
      files="$files $1"
      shift
      ;;
  esac
done

if [ -z "$files" ]; then
  echo "check-pr-closing-keywords: no input given; refusing to pass vacuously" >&2
  usage
  exit 2
fi

# A closing keyword, optional colon, then an issue
# reference: hash-number, owner/repo hash-number, or a
# full issue URL. Case-insensitive, word-bounded so that
# words merely containing a keyword do not match.
keyword='(close|closes|closed|fix|fixes|fixed|resolve|resolves|resolved)'
ref='(#[0-9]+|[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+#[0-9]+|https://github\.com/[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+/issues/[0-9]+)'
pattern="\\b${keyword}\\b[[:space:]]*:?[[:space:]]+${ref}"

violations=0
for file in $files; do
  if [ "$file" = "-" ]; then
    input=$(cat) || exit 2
    label="<stdin>"
  else
    [ -f "$file" ] || {
      echo "check-pr-closing-keywords: not a file: $file" >&2
      exit 2
    }
    input=$(cat "$file") || exit 2
    label="$file"
  fi

  matches=$(printf '%s\n' "$input" | grep -n -i -E -o "$pattern" || true)
  [ -n "$matches" ] || continue

  while IFS= read -r match; do
    line=${match%%:*}
    text=${match#*:}
    # Normalise the reference for --allow comparison:
    # strip the keyword and colon, keep owner/repo#N or N.
    ref_text=$(printf '%s' "$text" | sed -E 's/^[A-Za-z]+[[:space:]]*:?[[:space:]]+//')
    case "$ref_text" in
      https://github.com/*/issues/*)
        rest=${ref_text#https://github.com/}
        owner_repo=${rest%%/issues/*}
        number=${rest##*/}
        normalised="$owner_repo#$number"
        ;;
      \#*)
        normalised=${ref_text#\#}
        ;;
      *)
        normalised="$ref_text"
        ;;
    esac
    case " $allow " in
      *" $normalised "*)
        ;;
      *)
        echo "FAIL: $label:$line: closing keyword before issue reference: $text" >&2
        echo "      GitHub auto-closes on merge and does not read negation." >&2
        echo "      Reword, or declare intentional closure with --allow $normalised" >&2
        violations=$((violations + 1))
        ;;
    esac
  done <<EOF
$matches
EOF
done

if [ "$violations" -ne 0 ]; then
  echo "check-pr-closing-keywords: $violations violation(s)" >&2
  exit 1
fi
exit 0
