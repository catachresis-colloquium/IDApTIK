#!/usr/bin/env bash
# Provision Idris2 via idris2-pack (https://github.com/stefan-hoeck/idris2-pack).
# Idris2 is used for formally modelling the FFI/ABI contracts (see ADR-0001). It
# bootstraps through Chez Scheme + GMP, which is why it is a separate, opt-in step
# rather than a line in mise.toml.
set -euo pipefail

log() { printf '\033[1;34m[idris2]\033[0m %s\n' "$*"; }

if command -v idris2 >/dev/null 2>&1; then
  version=$(idris2 --version)
  log "already installed: $version"
  exit 0
fi

# Prerequisites: a Scheme (Chez preferred) + GMP + build tooling.
missing=()
command -v scheme >/dev/null 2>&1 || command -v chezscheme >/dev/null 2>&1 || missing+=("chezscheme")
command -v gcc >/dev/null 2>&1 || command -v clang >/dev/null 2>&1 || missing+=("a C compiler")
if [ "${#missing[@]}" -ne 0 ]; then
  log "missing prerequisites: ${missing[*]}"
  log "on Debian/Ubuntu:  sudo apt-get install -y chezscheme libgmp3-dev build-essential"
  log "then re-run: just install-idris2"
  exit 1
fi

log "installing idris2-pack (this compiles the Idris2 compiler; ~a few minutes)…"
# Pin the installer entry point. Pack selects its compiler and package
# collection separately; the ABI proof workflow has its own compiler pin.
revision=1cb2f32cec55baf45a52ad0ac3e7a63893d2871c
digest=d16b70a748ade9afc785e4190c37d6d8411bd6e7aedf6d514db49ccc9ed85c8c
installer=$(mktemp)
trap 'rm -f -- "$installer"' EXIT
curl --fail --silent --show-error --location --proto '=https' \
  "https://raw.githubusercontent.com/stefan-hoeck/idris2-pack/$revision/install.bash" \
  --output "$installer"
if command -v sha256sum >/dev/null 2>&1; then
  actual=$(sha256sum < "$installer")
else
  actual=$(shasum -a 256 < "$installer")
fi
if [[ ${actual%% *} != "$digest" ]]; then
  log "idris2-pack installer checksum mismatch" >&2
  exit 1
fi
bash "$installer"
log "done. Ensure ${PACK_BIN_DIR:-$HOME/.local/bin} is on your PATH."
