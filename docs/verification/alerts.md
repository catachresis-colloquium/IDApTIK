<!-- SPDX-License-Identifier: CC-BY-SA-4.0 -->
# Alert denominator and enumeration protocol (#296)

Status: **denominator defined, counts not yet recorded.** This document
fixes what counts as an alert for IDApTIK and how the open-alert
denominator required by #296 ("Alert denominator recorded (open by
tool/severity; stale vs real separated)") is to be enumerated. It
records no alert counts: at the time of writing (15/12/2026) the
automation available to this programme has no code-scanning,
Dependabot, or secret-scanning alerts API, so any number written here
would be invented. The first enumeration must come from a maintainer
export (see Protocol) and be appended below with its date and source.

## Denominator: what is in scope

Every open alert on `catachresis-colloquium/IDApTIK` from each of:

1. **Code scanning** — by tool (e.g. CodeQL and any third-party SARIF
   uploaders), rule id, and severity (critical / high / medium / low /
   warning / note, as reported by the tool; do not re-grade silently).
2. **Dependabot alerts** — by ecosystem, package, and severity
   (critical / high / moderate / low), with the vulnerable range and
   first patched version where GitHub reports them.
3. **Secret scanning** — by secret type and validity state where
   GitHub reports it. Secret values are never copied into this
   repository, an issue, or a receipt; type, location path, and alert
   number only.

Out of denominator, named explicitly so the exclusion is visible:
closed/dismissed/fixed alerts (recorded separately as flow, not stock),
alerts on forks, and organisation-level alerts not attached to this
repository. If a category is disabled in repository settings, that is
recorded as "disabled", not as zero — zero and not-measured are
different claims.

## Stale vs real

Each open alert is classified at enumeration time, with the reason
recorded, as exactly one of:

- **Real** — the flagged code/dependency/secret is present on current
  `main` and the finding applies as written.
- **Stale** — the alert refers to a commit, file, dependency version,
  or configuration no longer on `main`, or the producing tool/workflow
  no longer runs, so the alert cannot clear itself. Stale alerts are
  closed by maintainer action with the reason stated, never silently
  dropped from the denominator.
- **Unassessed** — not yet looked at. The denominator reports this
  count honestly; it is not folded into either of the above.

Dismissal as false positive / won't fix / used in tests is a
maintainer decision recorded per alert with a reason; automation does
not dismiss alerts.

## Protocol for each enumeration

1. Export open alerts per category above (GitHub Security tab or
   REST/GraphQL alerts APIs) with date, exporter, and tool versions
   where reported.
2. Append a dated table to this file: category × severity counts for
   real / stale / unassessed, plus the total open denominator. Never
   report a percentage without its denominator.
3. For every real critical/high alert, link or open a tracking issue;
   the alert is not "handled" by being counted.
4. Note drift since the previous enumeration (new, fixed, dismissed
   with reason, reclassified) so flow and stock are not confused.
5. Update the #296 tick-box only when a dated enumeration with the
   full denominator above is recorded here; defining this protocol
   alone does not tick it.

## Enumerations

_None recorded yet. First enumeration pending a maintainer export of
code-scanning, Dependabot, and secret-scanning open alerts._
