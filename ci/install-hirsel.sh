#!/bin/bash
# Builds the Hirsel toolchain at the commit in HIRSEL-PIN with Hirsel's own Cargo installer
# and puts `hirsel` on PATH. fank pins Hirsel main until a release carries the runtime-only
# launcher (SPEC §7.1); then this installs that release by archive name and SHA-256 instead.
set -euo pipefail

pin=$(tr -d '[:space:]' < HIRSEL-PIN)
src="$RUNNER_TEMP/hirsel-src"
prefix="$RUNNER_TEMP/hirsel"
git init -q "$src"
git -C "$src" fetch -q --depth 1 https://github.com/hirsel-lang/hirsel "$pin"
git -C "$src" checkout -q FETCH_HEAD
(cd "$src" && tools/install-cargo-toolchain.sh --prefix "$prefix")
test -x "$prefix/hirsel"
printf 'HIRSEL=%s\n' "$prefix/hirsel" >> "$GITHUB_ENV"
printf '%s\n' "$prefix" >> "$GITHUB_PATH"
