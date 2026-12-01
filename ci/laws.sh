#!/bin/bash
# Checks the formatting of every source and manifest, checks every workspace member and runs the
# laws of each member that declares tests, against the Hirsel in $HIRSEL. Every step runs even
# after one fails; the script fails at the end, naming each red step. `hirsel check` takes a
# package directory, not the workspace root.
set -uo pipefail

hirsel=${HIRSEL:-hirsel}
# Hirsel gap: compiling the `laws` member's tests peaks at 5.4G resident at the pinned Hirsel,
# past the compiler's default 4G limit.
export HIRSEL_MEMORY_LIMIT=${HIRSEL_MEMORY_LIMIT:-8G}
cd "$(dirname "$0")/.."
red=()
step() {
    local name=$1
    shift
    echo "== $name"
    if ! "$@"; then
        red+=("$name")
    fi
}

members=$(sed -n '/members:/,/]/p' hirsel.hcfg | grep -o '"[^"]*"' | tr -d '"')
step "fmt sources" "$hirsel" fmt --check $(git ls-files '*.hirsel')
step "fmt manifests" "$hirsel" fmt --check --data $(git ls-files '*.hcfg')
for m in $members; do
    step "check $m" "$hirsel" check "$m" --locked
done
for m in $members; do
    if grep -q 'tests:' "$m/hirsel.hcfg"; then
        step "test $m" "$hirsel" test "$m" --locked --test-timeout 300
    fi
done
# Laws that are compile refusals: each script checks its own pipelines against $HIRSEL.
step "refused evaluator" env HIRSEL="$hirsel" evaluator/refused.sh

if [ ${#red[@]} -ne 0 ]; then
    echo "== red: ${#red[@]}"
    printf '  %s\n' "${red[@]}"
    exit 1
fi
echo "== all green"
