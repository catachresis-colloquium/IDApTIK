# Two-client secure run receipt (#211)

Status: **no recorded run is claimed here.** The private-session gate
(`just private-session-check`) exercises both private profiles in CI;
a recorded two-client run on real hosts is still outstanding for #211
acceptance 3. This document is the harness and record shape for that
run, so the evidence, when it exists, is checkable rather than asserted.

## Record a run

1. Provision the secure host profile (runtime secrets, authenticated
   invites, TLS) per `docs/MULTIPLAYER-TROUBLESHOOTING.md`. Never the
   `MIX_ENV=test` loopback profile.
2. Run both seats to completion; keep each seat's `.meta` line and
   `result.json`, plus the headless reference artifact.
3. Validate: `scripts/two_client_receipt_check.sh infiltrator.meta
   hacker.meta infiltrator/result.json hacker/result.json reference.json`
   (self-test: `--self-test`).
4. Record below: date, host profile, Burble rev, IDApTIK commit,
   session id (not credentials), validator output. Do not record
   invite tokens, rejoin credentials or TLS keys.

## Records

| Date | IDApTIK commit | Burble rev | Profile | Validator |
|---|---|---|---|---|
| — | — | — | no recorded run yet | — |
