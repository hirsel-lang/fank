#!/bin/bash
# The law `forge_cannot_reach_argv` (docs/SPEC.md §8.2).
#
# bug: a pipeline that puts event text (a ref name, a title, an author) into an argv, or into
#   any String or Bytes, is accepted. The scaffold's `Forge` was `codec`, so encoding it and
#   decoding the bytes as a String was accepted (pipelines/refused_codec.hirsel).
# oracle: the type rule of §2.3. Each pipelines/refused_*.hirsel names on its first line the
#   rule the checker must refuse it under; pipelines/accepted.hirsel is the control, so a
#   scratch workspace that cannot check anything does not pass as "refused".
#
# A pipeline is checked as the one source of a package that depends on `fank_plan` alone,
# which is how `compiler.evaluate` sees it (§2.2).
set -euo pipefail

hirsel=${HIRSEL:-hirsel}
here=$(cd "$(dirname "$0")" && pwd)
scratch=$(mktemp -d "${TMPDIR:-/tmp}/fank-refused.XXXXXX")
trap 'rm -rf "$scratch"' EXIT

mkdir "$scratch/guest"
cp -r "$here/../plan" "$scratch/plan"
cat > "$scratch/hirsel.hcfg" <<'HCFG'
pkg_v1.Workspace(
    members: [
        "plan",
        "guest",
    ],
)
HCFG
cat > "$scratch/guest/hirsel.hcfg" <<'HCFG'
pkg_v1.Package(
    name: "local/guest",
    version: "1.0.0",
    min_hirsel: "0.4.4",
    charge: ChargeV1,
    sources: [("pipeline.hirsel", "pipeline")],
    dependencies: [
        ("std", Toolchain(package: "std", major: 1, authority: [])),
        ("fank_plan", Path(package: "hirsel.ai/fank_plan", major: 1, path: "../plan", authority: [])),
    ],
)
HCFG

failed=0
for case in "$here"/pipelines/*.hirsel; do
    name=$(basename "$case")
    cp "$case" "$scratch/guest/pipeline.hirsel"
    status=0
    out=$(cd "$scratch" && "$hirsel" check guest 2>&1) || status=$?
    want=$(head -n 1 "$case")
    case "$want" in
    "// accepted:"*)
        if [ "$status" -ne 0 ]; then
            echo "FAIL $name: the control pipeline was refused"
            echo "$out"
            failed=1
        else
            echo "pass $name accepted"
        fi
        ;;
    "// refused: "*)
        rule=${want#// refused: }
        refusals=$(echo "$out" | grep -c "pipeline.hirsel:[0-9]" || true)
        if [ "$status" -eq 0 ]; then
            echo "FAIL $name: accepted, expected $rule"
            failed=1
        elif [ "$refusals" -ne 1 ] || ! echo "$out" | grep -q "pipeline.hirsel:[0-9:-]* $rule "; then
            echo "FAIL $name: expected exactly one refusal, under $rule"
            echo "$out"
            failed=1
        else
            echo "pass $name refused under $rule"
        fi
        ;;
    *)
        echo "FAIL $name: the first line names neither 'accepted:' nor 'refused: RULE'"
        failed=1
        ;;
    esac
done
exit "$failed"
