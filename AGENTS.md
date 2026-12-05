# Working on fank

The design is [docs/SPEC.md](docs/SPEC.md). Its section numbers (§) are the reference for every lane. Work on `main` directly; push small and often.

## Build and test

fank builds against the Hirsel toolchain at the commit in `HIRSEL-PIN`.

Toolchain on the lane host (Kiln RE), from a Hirsel checkout at that commit:

```sh
python3 tools/buck2/project_config.py && python3 tools/buck2/prepare.py
.buck2/bin/buck2 build --target-platforms //tools/buck2:release //:hirsel-toolchain --show-full-output
cp -rL <the hirsel-toolchain directory from the output> <dir>
export HIRSEL=<dir>/hirsel
```

The lane host keeps that bundle at `/workspace/code/fank-toolchain/<first 8 of HIRSEL-PIN>/`.

CI does not build the pin: it installs the newest qualified Hirsel release through the shared `package-laws.yml` workflow of `hirsel-lang/.github` and runs the laws on Cranelift and LLVM.

Check and test the whole workspace (the checks and laws CI runs):

```sh
TMPDIR=/dev/shm/fank-$USER HIRSEL=$HIRSEL ci/laws.sh   # from the repository root
```

That runs `hirsel check <member> --locked` for every member of `hirsel.hcfg`, then `hirsel test <member> --locked --test-timeout 300` for each member that declares `tests`, then `evaluator/refused.sh`, which checks each pipeline in `evaluator/pipelines/` and requires the refusal (or acceptance) its first line names. `hirsel check .` is refused: the root is a workspace, not a package. For one member: `$HIRSEL check plan`. For one law: `$HIRSEL test plan --exact hirsel.ai/fank_plan@1/fank_plan/<name>`. `places/directory/serve`'s law is granted two key-encryption keys from the environment, which `ci/laws.sh` exports (`FANK_LAW_KEK`, `FANK_LAW_OTHER_KEK`); export them to run it alone. A change to any member's dependencies rewrites `hirsel.lock`; commit it.

**`--release` for the laws (lane 10025, Hirsel 8eb5e3b7, cold: fresh `XDG_CACHE_HOME` and no `.hirsel-core/`).** `ci/laws.sh` takes 732 s without `--release` and 1115 s with it, so the script does not pass it. Checks take about 52 s either way. The `laws` member dominates: 626 s against 967 s, because its release compile costs more than the release run saves. Per-law run time, dev → release:

| Law | dev | release |
|---|---|---|
| `host_capacity_never_exceeded` | 52.5 s | 18.6 s |
| `no_leaked_vm` | 40.8 s | 10.5 s |
| `quota_never_exceeded` | 16.8 s | 4.3 s |
| `rollup_equals_recompute` | 4.2 s | 1.2 s |
| `repo/*` (8 laws) | 1.3–1.8 s each | 0.32–0.58 s each |
| `delivery_forwarded_once`, `member_change_takes_effect` | 0.9, 1.1 s | 0.32, 0.33 s |

When iterating on one slow simulation law, `--release` pays off: `$HIRSEL test laws --locked --release --filter <law>`.

Lane 10000 proved the scaffold with the toolchain at `HIRSEL-PIN` built by Buck2 on Kiln RE: every member accepted, and `sha_admits_only_object_ids` passed.

**Module names.** A source reaches a dependency's item as `alias.Name` only in the dependency's module whose name is the last component of its package name (`hirsel.ai/fank_plan` → module `fank_plan`); any other module is `alias.module.Name`. Every member keeps its public surface in that module, and its test sources join the same module.

**Publishing.** The registry trusts exactly one workflow of this repository (id 1478556712) to publish `hirsel.ai/fank_plan`, `hirsel.ai/boat` and `hirsel.ai/redact`: `.github/workflows/publish.yml` running on `refs/heads/main` (Verification lane 5139). Do not rename that file or publish from another ref.

`fcd/` is a plain Rust crate and not a workspace member. CI runs `cargo test --manifest-path fcd/Cargo.toml --locked`.

## Package map

| Path | Package | Lane | SPEC |
|---|---|---|---|
| `iface/` | `hirsel.ai/fank/iface` | 10000 | §1.3, §4.2, §4.5 wire types |
| `plan/` | `hirsel.ai/fank_plan` (published) | 10004 | §2.3 |
| `kernel/repo/` | `hirsel.ai/fank/repo_kernel` | 10001 | §3.1–3.6, §6.3 |
| `kernel/directory/` | `hirsel.ai/fank/directory_kernel` | 10002 | §3.2, §3.6, §6.3 |
| `token/` | `hirsel.ai/fank/token` | 10010 | §1.3, §4.1 |
| `places/repo/` | `hirsel.ai/fank/repo` (the entries and views a client binds; reaches no `Compiler`) | 10010 | §1.3, §3.5, §4.2 |
| `places/repo/serving/` | `hirsel.ai/fank/repo_serving` (start, wire bind, pipeline evaluation) | 10033 | §1.3, §2.2 |
| `places/repo/serve/` | `hirsel.ai/fank/repo_serve` (entry `serve/main`, a `places.Seed` class child) | 10010 | §1.1 |
| `places/directory/` | `hirsel.ai/fank/directory` | 10010 | §1.3, §3.7 |
| `places/directory/work/` | `hirsel.ai/fank/directory_work` | 10010 | §1.3, §3.7 |
| `evaluator/` | `hirsel.ai/fank/evaluator` | 10004 | §2 |
| `logs/` | `hirsel.ai/fank/logs` | 10003 | §5.1–5.2 |
| `redact/` | `hirsel.ai/redact` (published) | 10003 | §5.4 |
| `boat/` | `hirsel.ai/boat` (published) | 10005 | §4.3 |
| `gitread/` | `hirsel.ai/fank/gitread` | 10006 | D13 |
| `broker/` | `hirsel.ai/fank/broker` | 10006 | §4.5 |
| `webhook/` | `hirsel.ai/fank/webhook` | 10006 | §3.3 |
| `cli/` | `hirsel.ai/fank/cli` | 10006 | §6.5 |
| `ui/` | `hirsel.ai/fank/ui` | 10007 | §6 |
| `agent/` | `hirsel.ai/fank/agent` | 10008 | §4.1–4.2 |
| `laws/` | `hirsel.ai/fank/laws` | 10001, 10002 | §3.8 |
| `laws/wire/` | `hirsel.ai/fank/wire_laws` | 10010 | §1.3, §3.7, §4.2, §6.5 over loopback wire sessions |
| `fcd/` | Rust `fank-fcd` | 10009 | §4.4 |

Every first-wave member is already in `hirsel.hcfg`, so lanes 10001–10009 never edit the workspace manifest. A lane adds dependencies only in its own member's `hirsel.hcfg`. Later members (`places/`, `drivers/boat/`, `hostd/`, `images/`, `deploy/`) are added by the lane that first needs them.

## Tests

A test is worth the real bug it alone catches. Before you write one, answer:

1. Which plausible real bug does it catch, or which bug was actually found (red on the unfixed code)?
2. Is it the only test that catches it? If an existing harness, differential, property or law already would, add a case there instead.
3. Does the expected value come from an independent oracle (spec, hand-derived value, reference implementation, invariant), not from the code under test, a shared helper or a pasted run output?
4. Would a behaviour-preserving refactor break it? Then it is a change detector.

Never write wrappers of existing tests, per-item copies of a differential, re-pinned counts or digests, count/presence/does-not-throw checks standing in for behaviour, assertions on internal or printed shape, or tests of constructors, defaults, getters and derives. Delete the tests of machinery a change removes. The law suites and the bug each law catches are listed in SPEC §3.8 and §8.2. Add cases to those harnesses rather than new files.

## Rules

- `/wholehog`: build the end state and delete what it replaces in the same change. No compatibility readers, shims or flags for older shapes of fank's own rows or wire types.
- Secrets are never committed, logged or put on Boat VMs.
- Reference clones go in `/tmp/ref-<name>`, never in this repository.
