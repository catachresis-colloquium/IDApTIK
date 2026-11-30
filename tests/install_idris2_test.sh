#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Exercise the install wrapper without installing a compiler or using the network.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
fixture=$(mktemp -d)
trap 'rm -rf -- "$fixture"' EXIT
mkdir "$fixture/bin" "$fixture/downloads"
for tool in bash mktemp rm sha256sum; do
  ln -s "$(command -v "$tool")" "$fixture/bin/$tool"
done
for tool in scheme gcc; do
  ln -s "$(type -P true)" "$fixture/bin/$tool"
done
export MARKER="$fixture/executed"
run_wrapper() {
  PATH="$fixture/bin" TMPDIR="$fixture/downloads" bash "$root/scripts/install-idris2.sh"
}
expect_failure() {
  if run_wrapper > "$fixture/log" 2>&1; then
    echo "installer unexpectedly reported success for $1" >&2
    exit 1
  fi
  [[ ! -e "$MARKER" && -z $(ls -A "$fixture/downloads") ]]
  if grep -q 'done\.' "$fixture/log"; then exit 1; fi
}

printf '#!/bin/sh\nexit 22\n' > "$fixture/bin/curl"
chmod +x "$fixture/bin/curl"
expect_failure "failed download"

cat > "$fixture/bin/curl" <<'CURL'
#!/bin/sh
while [ "$#" -gt 0 ]; do
  if [ "$1" = --output ]; then
    printf ': > "%s"\n' "$MARKER" > "$2"
    exit 0
  fi
  shift
done
exit 2
CURL
expect_failure "changed installer bytes"
grep -q 'checksum mismatch' "$fixture/log"

printf '#!/bin/sh\nexit 1\n' > "$fixture/bin/idris2"
chmod +x "$fixture/bin/idris2"
expect_failure "broken existing compiler"
printf '#!/bin/sh\necho test-compiler\n' > "$fixture/bin/idris2"
run_wrapper | grep -q 'already installed: test-compiler'
echo 'Idris2 installer fixtures passed'
