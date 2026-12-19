<!-- SPDX-License-Identifier: CC-BY-SA-4.0 -->
# Pull-request closing keywords: the negation trap

Refs issue 296. This note records a repeated failure and the
guard that now pins it.

## What happened

GitHub auto-closes an issue on merge when a pull-request body
or commit message puts a closing keyword (the close, fix, or
resolve family) immediately before that issue's hash
reference. The parser does not read negation. A sentence
written to say the opposite — that the issue must stay open —
registers the issue for auto-close all the same.

That shape merged three times in two days:

- PR 400 auto-closed issue 309, whose recorded cargo-fuzz
  campaign was still owed. Reopened by the watchdog.
- PR 402 auto-closed issue 334, whose acceptance (green CI
  receipt, remaining mission items, playtest) was unmet.
  Reopened by the watchdog.
- PR 401 auto-closed issue 296, the parent tracker, while
  its children 309, 312, and 315 were still open. Reopened
  by the watchdog.

Each reopening cost a run and left a closed-then-reopened
scar on the issue timeline. The repository setting that
auto-closes issues with merged linked pull requests is a
separate, estate-level decision for Jonathan; this guard
does not change it.

## The rule

- Never put a closing keyword immediately before a hash
  reference unless closing that issue on merge is intended
  and its acceptance evidence is recorded.
- To say an issue stays open, keep the keyword and the
  reference apart: a bare "Refs" hash reference, or the
  keyword before the spelled-out words "issue NNN".
- Check the exact body and commit message before posting:

      bash scripts/check-pr-closing-keywords.sh body.md

  Intentional closure is declared explicitly, one issue at
  a time, with `--allow NNN` (or `--allow owner/repo#NNN`
  across repositories). Anything undeclared fails, negated
  or not. No input, a missing file, or an unknown option
  also fails: the guard never passes vacuously.

## Scope

`tests/pr_closing_keyword_negative_control_test.sh`
(`just pr-closing-keyword-test`, in the offline
`fixture-tests` lane) pins the checker against the trap
shapes above, the colon and cross-repository and URL forms,
declared intentional closure, and the fail-closed routes.
It is offline and structural: it does not read GitHub, and
CI step wiring needs the maintainer workflow patch (the
fixtures-and-must job enumerates steps). The guard only
helps when run over the text actually posted, so running it
is part of preparing a pull request, not an optional extra.
