#!/usr/bin/env bash
# Builds the fank-agent static image (SPEC §4.1) and its Exec policy.
#
#   agent/build.sh OUT_DIR BUCKET_HOST [ENV_BINARY]
#
# BUCKET_HOST is the CAS bucket's host (the offer's `bucket` origin): the broker's CAS routes
# redirect the agent there, so the image may resolve it and reach it over TLS on 443.
# The `step` profile pins ENV_BINARY (default /usr/bin/env), which must be the guest's own
# /usr/bin/env: the launcher refuses the run if the pinned image differs. Writes
# OUT_DIR/agent.image and OUT_DIR/exec.policy; install them as /opt/fank/agent.image and
# /etc/fank/exec.policy and run `hirsel-run /opt/fank/agent.image`.
set -euo pipefail
usage='usage: agent/build.sh OUT_DIR BUCKET_HOST [ENV_BINARY]'
out=$(realpath "${1:?$usage}")
bucket=${2:?$usage}
env_bin=${3:-/usr/bin/env}
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$out"
sum=$(sha256sum "$env_bin" | cut -d' ' -f1)
cat >"$out/exec.policy" <<EOF
exec_v1.Policy(profiles: [
    ("step", Profile(
        image: "/usr/bin/env",
        sha256: "$sum",
        argv0: "env",
        args: [[Lit("-i"), Rest]],
        env: [],
        dirs: [("work", "/work")],
    )),
])
EOF
origins="ci.hirsel.ai,*.ci.hirsel.ai,$bucket"
cd "$out"
"${HIRSEL:?set HIRSEL}" build "$here" --release --set build.root_limit=1073741824 \
    --entry hirsel.ai/fank/agent@1/agent/main \
    --dir /work \
    --grant "Exec=exec.policy step" \
    --grant "Net=Resolve $origins;Connect 0.0.0.0/0 443-443 public;Connect 2000::/3 443-443 public;Tls $origins 443-443 System;Listen 127.0.0.1/32 3128-3128" \
    --grant Clock --grant Tasks --grant Random \
    -o "$out/agent.image"
