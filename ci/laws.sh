#!/bin/bash
# Checks every workspace member and runs the laws of each member that declares tests, against
# the Hirsel in $HIRSEL. `hirsel check` takes a package directory, not the workspace root.
set -euo pipefail

hirsel=${HIRSEL:-hirsel}
cd "$(dirname "$0")/.."
members=$(sed -n '/members:/,/]/p' hirsel.hcfg | grep -o '"[^"]*"' | tr -d '"')
for m in $members; do
    echo "== check $m"
    "$hirsel" check "$m" --locked
done
for m in $members; do
    if grep -q 'tests:' "$m/hirsel.hcfg"; then
        echo "== test $m"
        "$hirsel" test "$m" --locked --test-timeout 300
    fi
done
# Laws that are compile refusals: each script checks its own pipelines against $HIRSEL.
echo "== refused evaluator"
HIRSEL=$hirsel evaluator/refused.sh
