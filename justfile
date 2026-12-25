# IDApTIK task runner. Run `just` (no args) to list recipes.
#
# Toolchains are pinned in mise.toml (+ rust-toolchain.toml for Rust).
# Recipes that build application code activate as the crates/server land; the
# environment recipes (setup/doctor/versions) work today.

set shell := ["bash", "-euo", "pipefail", "-c"]

# List available recipes.
default:
    @just --list

# --- Environment ---------------------------------------------------------------

# On a machine without `just` yet, run `./install.sh` directly. Flags pass
# through, e.g. `just install --no-build` or `just install --full`.
# One-shot fresh-clone install (Debian/Ubuntu/WSL2): rustup, Rust, mise tools, Bevy libs (sudo), build, doctor.
install *ARGS:
    bash install.sh {{ARGS}}

# Install the pinned toolchains (mise) + Rust targets. Erlang/Elixir build from
# source on first run and take a while; subsequent runs are cached.
setup:
    mise trust
    mise install
    rustup target add wasm32-unknown-unknown
    bash scripts/install-git-hooks.sh
    @echo "Base toolchains and Git hooks ready. On Linux also run 'just bevy-linux-deps'; for Idris2 'just install-idris2'."

# Activate the tracked, fail-closed pre-push secret scan for an existing clone.
install-git-hooks:
    bash scripts/install-git-hooks.sh

# Scan the complete local Git history for verified or unverifiable secrets.
secret-scan:
    trufflehog git --no-update --fail --results=verified,unknown file://.

# Install Bevy's Linux system libraries (Debian/Ubuntu). Bevy needs these to
# build/run on Linux (audio, input, windowing); not needed on macOS/Windows.
bevy-linux-deps:
    sudo apt-get update
    sudo apt-get install -y pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev

# WSL2 fallback client, used by launcher.sh when WSLg Copy Mode is broken: the
# Windows Rust target plus the MinGW cross-linker (Debian/Ubuntu).
windows-client-deps:
    rustup target add x86_64-pc-windows-gnu
    sudo apt-get update
    sudo apt-get install -y gcc-mingw-w64-x86-64

# Fast bootstrap for ephemeral/web sessions: mise + prebuilt tools only
# (skips the slow Erlang/Elixir source builds). Called by the SessionStart hook.
bootstrap:
    bash scripts/bootstrap.sh

# Provision Idris2 (+ Chez Scheme) via idris2-pack. Separate because it compiles
# a Scheme backend and is not needed for day-to-day gameplay work.
install-idris2:
    bash scripts/install-idris2.sh

# Print the version of every toolchain we depend on; flags anything missing.
doctor:
    @bash scripts/doctor.sh

# --- Environment ---------------------------------------------------------------

# Enter the Guix development environment. Guix is the environment policy (nix is
# retired); tool VERSIONS still come from mise.toml + rust-toolchain.toml. See
# docs/dev-notes/toolchain-authority.md.
guix-shell:
    @command -v guix >/dev/null 2>&1 || { echo "guix is not installed: https://guix.gnu.org/guix-install.sh" >&2; exit 1; }
    guix shell -D -f guix.scm -- bash scripts/doctor.sh

# The same environment in a rootless container (Podman or Docker).
guix-container:
    @command -v guix >/dev/null 2>&1 || { echo "guix is not installed" >&2; exit 1; }
    guix shell -D -f guix.scm -C --network -- bash scripts/doctor.sh

# Provision rustup. Guix has no rustup package, so this is the step that makes
# rust-toolchain.toml real inside a Guix shell.
install-rustup:
    bash scripts/install-rustup.sh

# Prove guix.scm, mise.toml and rust-toolchain.toml still describe one plan.
# --self-test plants ten defects and requires the check to catch each.
toolchain-parity *ARGS:
    bash scripts/toolchain-parity.sh {{ARGS}}

# Build the dev container. Runtime-agnostic: Podman is the estate default.
devcontainer-build:
    @rt=$$(command -v podman || command -v docker) || { echo "neither podman nor docker is installed" >&2; exit 1; }
    $$rt build -t idaptik-dev -f .devcontainer/Containerfile .

# Diagnose only what players need to launch; unlike `just doctor`, this does
# not require optional FFI/config development toolchains.
runtime-doctor:
    @bash scripts/runtime-doctor.sh report all

# Install pinned repository dependencies and guide host/display recovery.
repair:
    @bash scripts/runtime-doctor.sh repair all

# Deterministic fixture coverage for fatal/warning runtime diagnosis.
runtime-doctor-test:
    @bash tests/runtime_doctor_test.sh

# Launcher/multiplayer-runtime fixture coverage: host/join URL formation,
# spaces in checkout paths, environment overrides, readiness timeout, stale
# PID, relay early exit, and cleanup (issue #102); plus Windows-interop
# discovery without cmd.exe on PATH, the --windows-client route, and renderer
# evidence from the client log (software adapters must be named as such).
launcher-fixture-test:
    bash tests/launcher_fixture_test.sh

# Real PowerShell helper with a simulated process API; native Windows/WSL
# end-to-end behaviour remains a distinct platform validation.
windows-client-contract-test:
    pwsh -NoProfile -NonInteractive -File tests/windows_client_test.ps1

# Fixture coverage for the bevy_winit vendor gate (issue #105).
vendor-winit-test:
    bash tests/vendor_winit_check_test.sh

# Negative controls for the vendor-parity gate denominator (#296):
# the ci.yml job must declare fixture, parity and graph legs in
# order under its exact check name, with rc capture/re-exit and
# only the three declared best-effort `|| true` publishing steps,
# and the fixture suite must keep its full case denominator.
# Structural and offline; it does not fetch the published crate
# or resolve the graph. CI step wiring needs the maintainer
# workflow patch (fixtures-and-must enumerates its steps).
vendor-parity-gate-test:
    bash tests/vendor_parity_gate_negative_control_test.sh

# Offline fixture coverage for the Evil Weevil replay-artifact requirement
# (issue #191): a missing EW-06 result.json must fail the offline gate.
evil-weevil-artifact-test:
    bash tests/evil_weevil_check_test.sh

# Offline fixture coverage for the ABI authority pins and the wire table
# (issues #139, #141). Runs the workflow's own pin block against stubbed
# curl/sha256sum, then checks the document independently. Was committed by
# PR #140 at mode 100755 and invoked by nothing for five days; this recipe and
# the `fixtures-and-must` CI job are what make it a gate rather than a file.
abi-authority-pin-test:
    bash tests/abi_authority_pin_test.sh

# Offline fixture coverage for the CI/CD security configuration: the dependabot
# pull-request cap, that no ecosystem points at a directory that does not exist,
# the CodeQL entry points and their actions.lock pin, issue #142's concurrency
# scoping, per-job timeouts, and that no suite under tests/ is invoked by
# nothing. Added by PR #143 and, like the above, wired by nothing until now.
ci-security-config-test:
    bash tests/ci_security_config_test.sh

# Prove .github/workflows/actions.lock agrees with the workflow YAML before
# GitHub proves it by refusing to start the run. Self-test first: a gate that
# cannot fail is worse than no gate.
lock-sync-check:
    ./scripts/check-lock-sync.sh --self-test
    ./scripts/check-lock-sync.sh

# Negative controls for the actions.lock gate denominator (#296): the
# dedicated lock-sync gate must keep its exact check name, no `uses:` ref
# of its own, no paths filter, self-test before the real check, and the
# lockfile/self-test denominators must not shrink. Structural and
# offline; it does not run the checker. CI step wiring needs the
# maintainer workflow patch (fixtures-and-must enumerates steps).
actions-lock-gate-test:
    bash tests/actions_lock_gate_negative_control_test.sh

# Offline fixture coverage for the .well-known/ publish step in pages.yml.
# Extracts the real step text from the real workflow and runs it under dash with
# a PATH containing only mkdir, cp and cat -- the three external commands the
# pre-#147 version of that step already proved exist in the idris2-pack
# container. PR #147 widened the step and reached for basename(1) and head(1);
# it failed on main with exit code 1 and no retrievable log, taking the deployed
# website with it. This recipe is why the next revision cannot do that quietly.
pages-wellknown-test:
    bash tests/pages_wellknown_test.sh

# Prove guix.scm, mise.toml and rust-toolchain.toml still describe one plan.
# The self-test plants ten defects and requires the check to catch each.
toolchain-parity-test:
    bash scripts/toolchain-parity.sh --self-test

# Negative controls for the Creusot ledgers gate denominator (#296):
# the ledgers job must keep its exact check name, no paths filter,
# self-test before the real both-arms check, and the ledger script
# its bidirectional compare, zero-denominator refusal and 12-probe
# self-test denominator. Structural and offline; it does not run
# the ledger checker. CI step wiring needs the maintainer workflow
# patch (fixtures-and-must enumerates steps).
creusot-ledgers-gate-test:
    bash tests/creusot_ledgers_gate_negative_control_test.sh

# Negative controls for the abi-model gate denominator (#296):
# the ci.yml job and scripts/abi_model_check.sh must declare
# exactly their legs (escape scan, fail-closed toolchain,
# clean-build --total typecheck, smoke comparator, header and
# format parity, proof mutants, verification packages), in
# order, under the exact check name, with bootstrap pins and
# no exit-code swallowing. Structural and offline; it does
# not run Idris2. CI step wiring needs the maintainer
# workflow patch (the fixtures-and-must job enumerates steps).
abi-model-test:
    bash tests/abi_model_negative_control_test.sh

# Negative controls for the fmt gate denominator (#296): the
# ci.yml fmt job must declare exactly its legs (pinned-toolchain
# provisioning, `cargo fmt --all -- --check`, rc capture and
# re-exit), in order, under the exact check name, with no
# exit-code swallowing; justfile fmt-check/fmt-test recipes
# must stay wired. Structural and offline; it does not run
# rustfmt -- the real-rustfmt receipt (fmt-test) remains owed.
# CI step wiring needs the maintainer workflow patch (the
# fixtures-and-must job enumerates steps).
fmt-gate-test:
    bash tests/fmt_gate_negative_control_test.sh

# Negative controls for the config-scenario-check gate denominator
# (#296): the ci.yml job must declare its scenario, brand and
# proof-ledger legs, each once, under its exact check name, with the
# pinned just/nickel installs and no continue-on-error or swallowing.
# Structural and offline; it does not run nickel or cargo. CI step
# wiring needs the maintainer workflow patch (the job enumerates
# its steps).
config-scenario-gate-test:
    bash tests/config_scenario_gate_negative_control_test.sh

# Negative controls for the runtime-smoke gate denominator (#296):
# the ci.yml job must declare its checkout/provisioning/pinned-just/
# `just smoke` legs under its exact check name, the smoke recipe must
# run the runtime_smoke integration test, and that test file must keep
# its real-TUI test plus the good-stub and five rejects_* controls,
# with no continue-on-error or swallowing. Structural and offline; it
# does not boot the TUI. CI step wiring needs the maintainer workflow
# patch (fixtures-and-must enumerates its steps).
runtime-smoke-gate-test:
    bash tests/runtime_smoke_gate_negative_control_test.sh

# Negative controls for the Creusot proof gate denominator (#296):
# the proof job in creusot-proof.yml must keep its exact check
# name, no paths filter, pinned Creusot ref verified after fetch,
# four named provers, translate/prove legs with a non-zero
# proved-file denominator, all three planted mutants failing the
# proof on their named goals, the restored-tree positive control
# and the kernel tests. Structural and offline; it does not build
# Creusot or prove the kernel. CI step wiring needs the
# maintainer workflow patch (fixtures-and-must enumerates steps).
creusot-proof-gate-test:
    bash tests/creusot_proof_gate_negative_control_test.sh

# Negative controls for the fixture-tests wiring denominator (#296):
# every offline suite merged for the fixture-tests lane must keep
# its recipe and its fixture-tests dependency, so a merge that
# overwrites the justfile cannot silently drop a suite from the
# lane while its test script stays in the tree. Structural and
# offline; it does not run the suites it guards. CI step wiring
# needs the maintainer workflow patch (fixtures-and-must
# enumerates steps).
fixture-wiring-test:
    bash tests/fixture_tests_wiring_negative_control_test.sh

# Negative controls for the dated CI receipt (#296): the recorded
# 29-check denominator (19 success / 8 failure / 2 neutral for PR
# #388 head 9fec69b, 17/12/2026) must keep every gate exactly once
# with its recorded conclusion and run URL, failing gates named in
# prose, and no all-green claim. Structural and offline; it does
# not re-read GitHub or re-run any gate. CI step wiring needs the
# maintainer workflow patch (fixtures-and-must enumerates steps).
ci-receipts-test:
    bash tests/ci_receipts_negative_control_test.sh

# Negative controls for the CodeQL matrix denominator (#296):
# codeql.yml must declare exactly the actions+rust legs
# (build-mode none, fail-fast false, matrix-sourced init
# inputs, per-language SARIF category). Structural and
# offline; it does not run CodeQL. Wired here so the suite
# is invoked by something (issue #141); CI step wiring
# needs the maintainer workflow patch (fixtures-and-must
# enumerates steps).
codeql-matrix-test:
    bash tests/codeql_matrix_negative_control_test.sh

# Negative controls for the test-ghost/bevy-frontend test
# legs (#296): ci.yml + justfile must declare the test and
# clippy packages, fmt line, exact check names and exit-code
# propagation, with no continue-on-error or swallowing.
# Structural and offline; it does not run cargo test.
# Wired here so the suite is invoked by something
# (issue #141); CI step wiring needs the maintainer
# workflow patch (fixtures-and-must enumerates steps).
test-legs-test:
    bash tests/test_legs_negative_control_test.sh

# Run every offline shell fixture suite (Rust and Elixir gates remain separate).
fixture-tests: codeql-matrix-test test-legs-test runtime-doctor-test launcher-fixture-test vendor-winit-test evil-weevil-artifact-test abi-authority-pin-test ci-security-config-test pages-wellknown-test lock-sync-check toolchain-parity-test coordination-k9-test machine-readable-migration-test must-check-test coverage-floor-test pons-scan-test pons-summary-test secret-gate-test fixtures-must-test weevil-adapter-test shared-lock-closure-gate-test abi-model-test fmt-gate-test supply-chain-gate-test config-scenario-gate-test runtime-smoke-gate-test vendor-parity-gate-test secret-scan-gate-test actions-lock-gate-test creusot-ledgers-gate-test creusot-proof-gate-test fixture-wiring-test ci-receipts-test pons-gate-test pr-closing-keyword-test shell-suite-runner-test

# Negative controls for the weevil-adapter gate denominator (#296):
# the ci.yml job and scripts/weevil_kernel.sh must declare
# exactly their legs (kernel rev pinned to a full SHA, Zig
# SHA-256 + exact-version checks, fetched-head check, kernel
# build, ABI mirror, crate test/clippy/fmt), in order, under
# the exact check name, with no exit-code swallowing.
# Structural and offline; it does not fetch evil-weevil or
# build the kernel. CI step wiring needs the maintainer
# workflow patch (the fixtures-and-must job enumerates steps).
weevil-adapter-test:
    bash tests/weevil_adapter_negative_control_test.sh

must-check-test:
    bash tests/must_check_test.sh

# Negative controls for the fixtures-and-must lane denominator (#296):
# the ci.yml job must declare exactly its 24 gate commands, each once,
# under its exact check name, with no continue-on-error, `||`
# swallowing or `set +e`. Structural and offline; it does not execute
# the lane's suites. CI step wiring needs the maintainer workflow
# patch (the job enumerates its steps).
fixtures-must-test:
    bash tests/fixtures_must_negative_control_test.sh

# Negative controls for the supply-chain gate denominator (#296):
# the ci.yml supply-chain job must declare exactly its legs
# (pinned-toolchain provisioning, cargo-deny 0.20.2 --locked
# install, `cargo deny check --hide-inclusion-graph`, rc capture
# and re-exit), in order, under the exact check name, with no
# exit-code swallowing; justfile supply-chain/supply-chain-test
# recipes must stay wired. Structural and offline; it does not
# run cargo-deny -- the real cargo-deny receipt
# (supply-chain-test) remains owed. CI step wiring needs the
# maintainer workflow patch (the fixtures-and-must job
# enumerates steps).
supply-chain-gate-test:
    bash tests/supply_chain_gate_negative_control_test.sh

# Negative controls for the Shared gate lock closure denominator
# (#296): the creusot-shared-canary.yml lock-closure job must declare
# exactly its legs (exact-SHA checkout, pinned YAML reader, canonical
# standards checker fetched at its reviewed full-SHA revision and
# verified, regression corpus before the checker, close-lock --check,
# check-reusable-closure for this repository), in order, under the
# exact check name, with no exit-code swallowing. Structural and
# offline; it does not fetch standards or run the corpus/checker --
# the CI receipt remains owed. CI step wiring needs the maintainer
# workflow patch (the fixtures-and-must job enumerates steps).
shared-lock-closure-gate-test:
    bash tests/shared_lock_closure_gate_negative_control_test.sh


# Negative controls for the coverage floor gate (#312): the check must go
# red below the floor and on missing/unparsable inputs, green at/above it.
coverage-floor-test:
    bash tests/coverage_floor_check_test.sh

# Control for the CI secret gate (scripts/secret_scan.sh): plant a secret,
# delete it, warm the cache, change the rules -- and require the verdict to
# change in every case. Offline, using tests/fixtures/fake-gitleaks.sh unless
# IDAPTIK_SECRET_SCANNER is set.
#
# NOT `secret-scan`: that recipe is the trufflehog history sweep above, and the
# pre-push hook runs the same tool. Two different tools on purpose -- see
# docs/dev-notes/secret-scan-content-cache-2026-11-01.md.
secret-gate-test:
    bash tests/secret_scan_self_test.sh

# Negative controls for the scan / gitleaks gate denominator (#296): the
# required check must keep its exact name, full-history checkout, pinned
# checksum-verified scanner, ledger cache and control-before-scan legs, and
# the self-test its full case denominator. Structural and offline; it does
# not run gitleaks. CI step wiring needs the maintainer workflow patch
# (fixtures-and-must enumerates steps).
secret-scan-gate-test:
    bash tests/secret_scan_gate_negative_control_test.sh

# The CI secret gate locally: every blob in history, content-addressed, so only
# blobs not already proven clean under the current scanner+rules are scanned
# and a warm run is a fraction of a second. Needs `gitleaks` or
# IDAPTIK_SECRET_SCANNER; the ledger lives in .cache/secret-scan.
secret-gate:
    ./scripts/secret_scan.sh --cache .cache/secret-scan

# Offline fixtures for scripts/pons_scan.sh: staged-inventory selection and the
# deterministic scanner double. Added by PR #212 at mode 100644 and invoked by
# nothing, which is what tests/ci_security_config_test.sh flags.
pons-scan-test:
    bash tests/pons_scan_test.sh

# Offline fixtures for the Pons workflow's evidence-summary step.
pons-summary-test:
    bash tests/pons_summary_test.sh

# Negative controls for the Pons gate denominator (#296): structural
# fail-closed checker over pons-scan.yml + scripts/pons_scan.sh +
# justfile wiring. Offline; it does not run pons. CI step wiring
# needs the maintainer workflow patch (fixtures-and-must enumerates
# steps).
pons-gate-test:
    bash tests/pons_gate_negative_control_test.sh

# Negative controls for the pull-request closing-keyword guard
# (#296): GitHub's auto-close parser is negation-blind, so a body
# saying an issue must stay open, written with a closing keyword
# before the hash reference, auto-closed issues 309, 334 and 296
# on merge. The checker rejects that shape unless closure is
# declared with --allow. Structural and offline; it checks the
# text it is given and does not read GitHub. CI step wiring needs
# the maintainer workflow patch (fixtures-and-must enumerates
# steps).
pr-closing-keyword-test:
    bash tests/pr_closing_keyword_negative_control_test.sh

# Validate DEED, K9 components, Nickel runners, and coordination against pinned standards.
machine-readable-check:
    bash scripts/machine_readable_check.sh

# Install the qualified kyq into this checkout's ignored target tree, then check repository inputs.
kyq-check:
    #!/usr/bin/env bash
    set -euo pipefail
    tool_root="$PWD/target/kyq-tools"
    cargo +1.99.1 install --locked --git https://github.com/metadatastician/kyq --rev d2995beed692ec154965b6bdef7816e25b57b8d2 --root "$tool_root" kyq
    kyq="$tool_root/bin/kyq"
    "$kyq" validate --from toml Cargo.toml
    for form in .github/ISSUE_TEMPLATE/*.yml; do
        "$kyq" validate --from kyaml "$form"
    done
    "$kyq" validate --from json .github/rulesets/rust-integration.json
    "$kyq" check --from jcs .github/rulesets/rust-integration.json

# Offline structural regression suites for coordination and migration layout.
coordination-k9-test:
    bash tests/coordination_k9_check_test.sh

machine-readable-migration-test:
    bash tests/machine_readable_migration_test.sh

# Negative controls for the machine-readable gate (#296): malformed DEED/K9
# fixtures the real pinned validators must reject, paired with the
# unmutated layout passing. Needs node/git/network like the gate itself,
# so it is not part of the offline fixture-tests lane.
machine-readable-negative-control-test:
    bash tests/machine_readable_negative_control_test.sh

# Execute the K9 Must component's host-side physical-state probes.
# Critical probes gate; a required tool missing fails, never skips.
must-check:
    bash scripts/must_check.sh

# Gate the Idris2 ABI model: escape scan, total typecheck, runtime smoke,
# header + snapshot-format parity (issue #103).
abi-model-check:
    bash scripts/abi_model_check.sh

# Show the pinned versions at a glance.
versions:
    @cat mise.toml rust-toolchain.toml

# --- Rust (gameplay truth) -----------------------------------------------------
# Activate once crates/ exists (see ADR-0003). Left as the intended commands.

build:
    cargo build --workspace

run-bevy:
    cargo run -p idaptik-bevy

# Run the Ghost Lobby terminal frontend (ratatui/crossterm, ADR-0004).
run-tui:
    cargo run -p idaptik-tui

# Run a headless script and print the event-log + debrief + snapshot JSON.
headless SCRIPT:
    cargo run -q -p idaptik-tui -- --headless --script {{SCRIPT}}

# Verify a script replays deterministically (PASS/FAIL + exit code).
replay FILE:
    cargo run -q -p idaptik-tui -- --replay {{FILE}}

test:
    cargo test --workspace

# The Ghost Lobby scenario gate: core + tui + ffi + net + evil-weevil + persist
# (does not build Bevy). `persist` is here because it is the crate whose job is
# to notice that a run does not replay to the state it claims -- a test gate that
# skips it is a gate that skips the invariant.
# `--no-fail-fast` runs every test program even after one fails, so one red test
# cannot hide another; the recipe still exits non-zero, before clippy and fmt.
test-ghost:
    cargo test -p idaptik-core -p idaptik-tui -p idaptik-ffi -p idaptik-net -p idaptik-evil-weevil -p idaptik-persist -p idaptik-brand -p idaptik-proof-ledger --no-fail-fast
    cargo clippy -p idaptik-core -p idaptik-tui -p idaptik-net -p idaptik-evil-weevil -p idaptik-persist -p idaptik-brand -p idaptik-proof-ledger --all-targets -- -D warnings
    cargo fmt --all -- --check

# The Evil Weevil adversarial-testing gate (ADR-0017): offline, sans-IO
# corpus over the real production validators — stale/duplicate messages,
# invalid targets, epoch conflicts, reconnect/obsolete frames, and
# delayed/withheld observations with fault-vs-hostility classification, and
# the infrastructure/companion orders with their observation trail (EW-06).
# Hard-fails when cargo is missing; needs no Elixir and opens no sockets.
evil-weevil-check:
    bash scripts/evil_weevil_check.sh

# The optional real-relay leg: the same relay rules confirmed against a
# throwaway local burble (needs mix + a sibling burble checkout, like the
# loopback gate). Not part of test-ghost: it exercises cross-repository
# behaviour and has its own hard toolchain failure.
evil-weevil-relay-check:
    bash scripts/evil_weevil_relay_check.sh

# The runtime smoke gate: drives the real `idaptik-tui` binary on a pseudo-terminal
# -- it must boot, paint a frame, quit on Ctrl-C, and hand the terminal back.
# `test-ghost` already runs the built binary through its TTY-free paths
# (`crates/idaptik-tui/tests/headless_smoke.rs`); this is the interactive loop a
# player actually sits in front of, which nothing else launches. It is a Rust
# integration test (`crates/idaptik-tui/tests/runtime_smoke.rs`, no Python). The
# same test file carries the negative controls: stub apps that each break one of
# the four checks and must be rejected with the matching verdict, so the gate
# cannot pass because it stopped looking. Cargo builds the binary itself.
smoke:
    cargo test -p idaptik-tui --test runtime_smoke

# The ADR-0006 §4 loopback gate: throwaway burble server + seat processes; asserts
# byte-identical artifacts (vs each other AND the headless reference) for the
# batch seats AND the live delay-lockstep seats (pause window included), a
# clean PeerLost end when a batch seat is killed, and a full snapshot resync
# when a live seat dies and rejoins. Needs Elixir and burble repo (hard requirement —
# the gate fails, never skips, when mix is missing or burble is not present).
loopback-check SCRIPT="fixtures/session_relay/capture_script.json" LIVE="fixtures/session_relay/live_script.json":
    bash scripts/loopback_check.sh {{SCRIPT}} {{LIVE}}

# Negative controls for the session-loopback gate's fail-closed preflight
# (#296): missing mix/cargo/scripts/burble and an already-answering relay
# port must each be refused by name before any build or relay start, while
# a satisfied preflight proceeds to the build stage. Not in fixture-tests:
# needs python3/curl for the throwaway listener, hard-failing if absent.
session-loopback-test:
    bash tests/session_loopback_negative_control_test.sh

# Verify the authenticated production host, including peer and host loss.
private-session-check:
    @source scripts/lib/private-session-check.bash && private_session_check admission-v1 && private_session_check 0.8

# Reuse two enrolled terminal seats across new text and journal epochs.
paired-lobby-check:
    @source scripts/lib/private-session-check.bash && private_session_check paired

# Regenerate the C header for the FFI crate (needs the cbindgen CLI:
# `cargo install cbindgen`).
ffi-header:
    cd crates/idaptik-ffi && cbindgen --output include/idaptik.h

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

# Negative controls for the fmt gate (#296): real rustfmt --check must
# reject deliberately unformatted throwaway files while the paired
# formatted file passes. Not in fixture-tests: needs the pinned rustfmt
# component, and a missing binary hard-fails rather than skipping.
fmt-test:
    bash tests/fmt_negative_control_test.sh

# Negative controls for the shared Creusot theatre gate (#296): the real
# pinned gate script (SHA parsed from creusot-shared-canary.yml) must
# reject a claim with no obligations (T1) and a hollow creusot-std
# dependency under enforce_hollow (T2), while paired positives pass.
# Needs git + network to fetch the pinned gate, so it is not part of the
# offline fixture-tests lane.
creusot-theatre-test:
    bash tests/creusot_theatre_negative_control_test.sh

lint:
    cargo clippy --workspace --all-targets -- -D warnings

# Run the declared checks here and judge them as the `evidence verdict` CI job
# does: each must examine something and catch a planted fault (#296). Needs
# cargo-deny, gcc, libgmp headers and jq.
evidence:
    bash scripts/evidence_verdict.sh --local

# Audit the complete lock graph against deny.toml. A missing cargo-deny binary
# is a hard failure: install the pinned version used by CI (0.20.2).
supply-chain:
    cargo deny check --hide-inclusion-graph

# Negative controls for the supply-chain bans (#296): throwaway crates
# carrying each banned name must be rejected by the real cargo-deny
# under this repo's deny.toml, and the paired clean crate must pass.
# Needs cargo-deny, so it is not part of the offline fixture-tests lane.
supply-chain-test:
    bash tests/supply_chain_banned_crate_test.sh

# Negative controls for the shared Creusot verdict gate (#296): the real
# pinned verdict.sh (SHA parsed from creusot-shared-canary.yml) must refuse
# every single-mutation observation set with its named class, while the
# consistent success is Verified and the consistent failure is
# PolicyStepFailed. Needs git + network to fetch the pinned gate, so it is
# not part of the offline fixture-tests lane.
creusot-verdict-test:
    bash tests/creusot_verdict_negative_control_test.sh

# Negative controls for the shared Creusot prove gate (#296): the real
# pinned check.sh (SHA parsed from creusot-shared-canary.yml) must refuse
# a prover that proves the planted false contract, one that cannot prove
# the planted true contract, zero proved-file denominators, and
# scope-narrowing PROVE_ARGS, while the paired positive passes. Needs
# git, jq + network to fetch the pinned gate, so it is not part of the
# offline fixture-tests lane.
creusot-prove-test:
    bash tests/creusot_prove_negative_control_test.sh

# --- Vendored bevy_winit patch (issue #105) -------------------------------------

# Gate the temporary bevy_winit feature patch: the vendored copy must match
# the published crate except for the documented Wayland CSD feature split, and
# the resolved graph must keep the font-parser path out with the title-free
# CSD feature active. Run this on every Bevy upgrade (vendor/README.md).
vendor-winit-check:
    bash scripts/vendor_bevy_winit_check.sh parity
    bash scripts/vendor_bevy_winit_check.sh graph

# Watch published bevy_winit releases for the patch's retirement condition:
# independently selectable Wayland CSD features. Exits non-zero (with removal
# steps) once upstream makes the vendored patch unnecessary — then remove
# vendor/bevy_winit and the [patch.crates-io] section (issue #105).
vendor-winit-watch:
    bash scripts/vendor_bevy_winit_check.sh watch

# Negative controls for the shared Creusot detect gate (#296): the real
# pinned check.sh (SHA parsed from creusot-shared-canary.yml) must report
# obligations/claims/version/crates exactly -- lookalikes select nothing,
# an unbacked claim is claims=true with obligations=false. Needs git +
# network to fetch the pinned gate, so it is not part of the offline
# fixture-tests lane.
creusot-detect-test:
    bash tests/creusot_detect_negative_control_test.sh

# --- Config (Nickel) -----------------------------------------------------------

# Check the typed Nickel configuration. A missing nickel binary is a hard
# failure, not a skip: run `just setup` first.
config-check:
    @command -v nickel >/dev/null 2>&1 || { echo "nickel is not installed: run 'just setup'" >&2; exit 1; }
    nickel export config/default.ncl >/dev/null && nickel export config/grounded_slice.ncl >/dev/null && nickel export config/ghost_lobby_floor.ncl >/dev/null && just config-scenario-check && just brand-check && just proof-ledger-check && echo "config: ok (schema applied)"

# Negative controls for the clippy leg of test-ghost/bevy-frontend (#296):
# real cargo clippy --all-targets -- -D warnings must reject throwaway
# crates carrying known lint violations (and a plain rustc warning, proving
# -D warnings is wired) while the paired clean crate passes. Not in
# fixture-tests: needs the pinned clippy component, and a missing
# component hard-fails rather than skipping.
clippy-test:
    bash tests/clippy_negative_control_test.sh

# Check the Nickel-authored scenario against scenario-schema.ncl: the good
# fixture must export and round-trip through the Rust validator unchanged, and
# every bad fixture must be rejected by the contract (mirroring the Rust
# ValidationError variants).
config-scenario-check:
    nickel export config/ghost_lobby_scenario.ncl --format json > /tmp/ghost_lobby_scenario_raw.json
    nickel export config/scenario-fixtures/good_power.ncl --format json > /tmp/ghost_lobby_powered_raw.json
    cargo test -q -p idaptik-core nickel_scenario_round_trips_and_validates -- --ignored
    @for f in config/scenario-fixtures/bad_*.ncl; do \
        if out="$(nickel export "$f" 2>&1)"; then \
            echo "FAIL: $f exported but the contract should reject it"; exit 1; \
        fi; \
        case "$f" in *bad_power_*) \
            want="$(sed -n 's/^# expect: //p' "$f")"; \
            if [ -z "$want" ] || ! grep -Fq -- "$want" <<< "$out"; then \
                echo "FAIL: $f expected $want, got $out" >&2; exit 1; \
            fi ;; esac; \
        echo "rejected as expected: $f"; \
    done
    @echo "scenario config: ok"

# Re-export the Nickel graphs and rewrite the committed goldens they embed. The
# exports are read at compile time, so each regeneration is its own cargo run:
# the derived floor graph is rebuilt last, from the freshly embedded backbone.
config-regen:
    nickel export config/grounded_slice.ncl --format json > /tmp/grounded_slice_raw.json
    nickel export config/ghost_lobby_floor.ncl --format json > /tmp/ghost_lobby_floor_raw.json
    cargo test -p idaptik-core regenerate_slice_json -- --ignored
    cargo test -p idaptik-core regenerate_ghost_lobby_floor_json -- --ignored
    cargo test -p idaptik-core regenerate_floor_graph_json -- --ignored
    @echo "config: goldens regenerated"

# --- Brand tokens (docs/design/brand/README.md) --------------------------------
#
# config/brand-tokens.ncl records every colour, typeface, type size and
# spacing value the frontend draws with. It is exported to
# crates/idaptik-brand/tokens.json (I-JSON, JCS bytes) and rendered into
# crates/idaptik-brand/src/generated.rs; both are committed and both are
# GENERATED -- never edit them by hand. The colour and font tokens drive the
# game (idaptik-bevy's palette.rs and fonts.rs read the generated constants);
# the size, space, radius and grid tokens are a recorded inventory the HUD
# does not read yet (see docs/design/brand/inventory.md).

# Where the Nickel export lands: inside this checkout's target/, never a path
# shared with other users or checkouts. The ignored idaptik-brand tests read it
# from IDAPTIK_BRAND_EXPORT and fail if it is unset.
brand_export := justfile_directory() / "target" / "brand" / "brand_tokens_raw.json"

# The brand gate: the Nickel typechecks, the good fixture is accepted and every
# bad fixture is rejected, the committed JSON equals a fresh canonicalised
# export, generated.rs equals a fresh rendering of that JSON, and every pair the
# frontend draws has the WCAG verdict the brand book records. A missing nickel
# is a failure, not a skip. CI runs this in the config-scenario-check job.
brand-check:
    @command -v nickel >/dev/null 2>&1 || { echo "nickel is not installed: run 'just setup'" >&2; exit 1; }
    mkdir -p "$(dirname '{{brand_export}}')"
    nickel export config/brand-tokens.ncl --format json > '{{brand_export}}'
    nickel export config/brand-fixtures/good_minimal.ncl >/dev/null
    @for f in config/brand-fixtures/bad_*.ncl; do \
        if nickel export "$f" >/dev/null 2>&1; then \
            echo "FAIL: $f exported but brand-schema.ncl should reject it"; exit 1; \
        fi; \
        echo "rejected as expected: $f"; \
    done
    IDAPTIK_BRAND_EXPORT='{{brand_export}}' cargo test -q -p idaptik-brand tokens_json_matches_nickel_export -- --ignored
    cargo test -q -p idaptik-brand
    @echo "brand: ok (tokens.json and generated.rs match config/brand-tokens.ncl)"

# Re-export the brand tokens and rewrite both committed artefacts. Run after
# editing config/brand-tokens.ncl, then `just brand-check`.
brand-regen:
    mkdir -p "$(dirname '{{brand_export}}')"
    nickel export config/brand-tokens.ncl --format json > '{{brand_export}}'
    IDAPTIK_BRAND_EXPORT='{{brand_export}}' cargo test -q -p idaptik-brand regenerate_tokens_json -- --ignored
    cargo test -q -p idaptik-brand regenerate_generated_rs -- --ignored
    @echo "brand: tokens.json and generated.rs regenerated"

proof_ledger_export := justfile_directory() / "target" / "proof-ledger" / "proof_ledger_raw.json"

# The proof-ledger gate: the ledger typechecks against proof-ledger-schema.ncl
# (closed status words, receipts on proven rows, next actions on open rows, a
# Verus leg for every proven Creusot row, weakest-step dependencies), the good
# fixture is accepted, every bad fixture is rejected FOR THE REASON its
# `# expect:` line names (a fixture rejected for another reason proves
# nothing), and the committed JSON and PROOF-STATUS.adoc equal a fresh export
# and rendering. A missing nickel is a failure, not a skip.
proof-ledger-check:
    @command -v nickel >/dev/null 2>&1 || { echo "nickel is not installed: run 'just setup'" >&2; exit 1; }
    mkdir -p "$(dirname '{{proof_ledger_export}}')"
    nickel export config/proof-ledger.ncl --format json > '{{proof_ledger_export}}'
    nickel export config/proof-ledger-fixtures/good_minimal.ncl >/dev/null
    @for f in config/proof-ledger-fixtures/bad_*.ncl; do \
        want="$(sed -n 's/^# expect: //p' "$f")"; \
        if [ -z "$want" ]; then echo "FAIL: $f has no '# expect:' line" >&2; exit 1; fi; \
        if out="$(nickel export "$f" 2>&1)"; then \
            echo "FAIL: $f exported but proof-ledger-schema.ncl should reject it" >&2; exit 1; \
        fi; \
        if ! printf '%s' "$out" | grep -qF -- "$want"; then \
            echo "FAIL: $f was rejected, but not with: $want" >&2; printf '%s\n' "$out" | head -20 >&2; exit 1; \
        fi; \
        echo "rejected as expected: $f"; \
    done
    IDAPTIK_PROOF_LEDGER_EXPORT='{{proof_ledger_export}}' cargo test -q -p idaptik-proof-ledger ledger_json_matches_nickel_export -- --ignored
    cargo test -q -p idaptik-proof-ledger
    @echo "proof-ledger: ok (proof-ledger.json and PROOF-STATUS.adoc match config/proof-ledger.ncl)"

# Re-export the proof ledger and rewrite both committed artefacts. Run after
# editing config/proof-ledger.ncl, then `just proof-ledger-check`.
proof-ledger-regen:
    mkdir -p "$(dirname '{{proof_ledger_export}}')"
    nickel export config/proof-ledger.ncl --format json > '{{proof_ledger_export}}'
    IDAPTIK_PROOF_LEDGER_EXPORT='{{proof_ledger_export}}' cargo test -q -p idaptik-proof-ledger regenerate_ledger_json -- --ignored
    cargo test -q -p idaptik-proof-ledger regenerate_proof_status_adoc -- --ignored
    @echo "proof-ledger: proof-ledger.json and PROOF-STATUS.adoc regenerated"

# Verify the shipped kernel with Verus: what the ledger claims about each
# function, that the claim needs the function's contract, and one planted fault in
# each. A missing Verus is a failure; `just install-verus` fetches the pinned
# release.
verus-check:
    bash scripts/verus_check.sh

install-verus:
    bash scripts/verus_check.sh --install

# The inputs of a proof run on this tree, and the digest a ledger receipt records
# for each: the kernel under Creusot, the kernel under Verus, then every Idris2
# package. The `Creusot proof`, `Verus proof` and `abi-model` jobs print the same
# digests after proving.
proof-inputs:
    cargo run -q -p idaptik-proof-ledger --bin proof-receipt -- creusot inputs
    @echo
    cargo run -q -p idaptik-proof-ledger --bin proof-receipt -- verus inputs
    @echo
    cargo run -q -p idaptik-proof-ledger --bin proof-receipt -- idris2 inputs

# Render the brand sheet (every colour token and the type ramp in each bundled
# face) in a window; `--screenshot PATH` saves a PNG after the first frames.
# Arguments are forwarded one for one, so a path with spaces stays one argument.
[positional-arguments]
brand-sheet *ARGS:
    cargo run -p idaptik-bevy --example brand_sheet -- "$@"

# --- Evil Weevil guard brain (vertical slice) --------------------------------
#
# The kernel is a separate checkout (catachresis-colloquium/evil-weevil).
# scripts/weevil_kernel.sh locates it, pins the Zig it needs and runs its gates;
# these recipes are thin wrappers so the resolution logic lives in one readable
# place. Every one of them FAILS loudly rather than falling back to the classic
# FSM — a silent fallback would make the comparison the integration exists for
# meaningless, so a missing kernel is an error and never a skip.
#
# Read docs/dev-notes/weevil-local-setup.md for first-time setup and
# docs/dev-notes/weevil-play.md for running the game and reading the developer
# view.

# Report every prerequisite: checkout, Zig, cargo, adapter. Exits non-zero if any
# is missing, so a fresh machine gets the whole picture in one run.
weevil-doctor:
    bash scripts/weevil_kernel.sh doctor

# Build the native kernel library (libevil_weevil.a).
weevil-kernel:
    bash scripts/weevil_kernel.sh build

# The kernel's own gates: its Zig test suite, then the C null host.
weevil-kernel-check:
    bash scripts/weevil_kernel.sh check

# The Rust #[repr(C)] transcription against the generated ee.h: every struct,
# field, type, offset and size, plus the header's own EE_SIZEOF/EE_OFFSET defines
# (crates/idaptik-weevil/tests/abi_mirror.rs, with its firing fixtures). It reads
# both files as text and does not call the kernel, but cargo links the crate's
# replay binary for any integration test, so build the kernel first
# (`just weevil-kernel`). A missing header fails; it is never skipped.
weevil-abi-mirror:
    @root="$(bash scripts/weevil_kernel.sh locate)" && EVIL_WEEVIL_ROOT="$root" cargo test -p idaptik-weevil --test abi_mirror -- --nocapture

# Build the adapter crate (links the native kernel).
weevil-build:
    cargo build -p idaptik-weevil

# The adapter's tests: the headless replay and its correctness checks. This is
# the gate that exercises the defects recorded in
# docs/evidence/weevil-integration-evidence.md, so run it after any change there.
weevil-test:
    cargo test -p idaptik-weevil

# The game's own suite. This is the one that proves the classic FSM is unchanged
# by the seam: the seam is additive and opt-in, and this suite is the check.
weevil-core-test:
    cargo test -p idaptik-core

# The whole slice, in order: kernel gates, ABI mirror, adapter tests, game suite.
weevil-check: weevil-kernel-check weevil-abi-mirror weevil-test weevil-core-test

# --- Headless replay ---------------------------------------------------------
#
# No window, no game, no server: the kernel, the adapter and a recorded decision
# sequence. This is the reproducible half of the milestone and the thing to run
# first when the adapter will not build.

# Print a decision summary: actions, memory use, blocked and rejected ticks.
weevil-replay TICKS="200" PROFILE="cautious-sentry" SEED="7":
    cargo run -q -p idaptik-weevil --bin idaptik-weevil-replay -- --ticks {{TICKS}} --profile {{PROFILE}} --seed {{SEED}}

# Write the replay to JSON.
weevil-replay-out TICKS="200" PROFILE="cautious-sentry" SEED="7" OUT="/tmp/weevil-replay.json":
    cargo run -q -p idaptik-weevil --bin idaptik-weevil-replay -- --ticks {{TICKS}} --profile {{PROFILE}} --seed {{SEED}} --out {{OUT}}

# Reproducibility gate: a fresh run must equal the stored replay. The ticks,
# profile and seed must be the ones the file was written with.
weevil-replay-check FILE="/tmp/weevil-replay.json" TICKS="200" PROFILE="cautious-sentry" SEED="7":
    cargo run -q -p idaptik-weevil --bin idaptik-weevil-replay -- --ticks {{TICKS}} --profile {{PROFILE}} --seed {{SEED}} --check {{FILE}}

# --- The game ---------------------------------------------------------------

# Run the game on the kernel brain. Needs a display; on Linux run
# `just bevy-linux-deps` first. The profile and seed are environment variables,
# so a player can compare runs without rebuilding.
weevil-run PROFILE="cautious-sentry" SEED="7":
    IDAPTIK_WEEVIL_PROFILE={{PROFILE}} IDAPTIK_WEEVIL_SEED={{SEED}} cargo run -q -p idaptik-bevy --features weevil

# The same game on the classic FSM, for the comparison and the rollback. Nothing
# to configure: the brain is Classic unless the plugin loaded the kernel, so this
# is the build without the feature.
weevil-run-classic:
    cargo run -q -p idaptik-bevy

# Negative controls for scripts/run_shell_suites.sh, which CI uses to run
# every tests/*_test.sh.
shell-suite-runner-test:
    bash tests/shell_suite_runner_test.sh
