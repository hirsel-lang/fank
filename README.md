# fank

Fleet-native CI/CD runner, microVM scheduler and live workflow observatory, written in Hirsel.

fank runs a repository's pipeline (`.fank/pipeline.hirsel`, a typed Hirsel function from an event to a frozen plan) on short-lived VMs: elastic [boat.dev](https://boat.dev) capacity or Firecracker microVMs on enrolled hosts. Secrets stay outside the guest behind an egress broker. Every run is watched live in the observatory: a DAG, a waterfall of queue, boot and exec time, offset-addressed streaming logs, and stats per step and across the fleet.

fank depends on no forge API. It reads repositories over git smart-HTTP, takes triggers from HMAC-signed webhooks, `fank run` and its own schedules, signs people in with Google, and keeps repository permissions in its own rows.

The full design is [docs/SPEC.md](docs/SPEC.md).

## Topology

```
   git hosts (signed push/PR webhooks; smart-HTTP reads)   Google (OIDC)   fank CLI
                                   |                           |              |
   browsers ---- one Front origin (ci.hirsel.ai) ---------------------------+
                    |  /            /place/<PlaceKey>/...                   |
              +-----+------+   +----+-----------------+                     |
              | Fleet      |   | Repo Place <PlaceKey>|  x N (one per repo) |
              | Directory  |-->| runs, plans, steps,  |                     |
              | Place      |   | attempts, packs,     |<--- wire session ---+--- guest agent
              | (secrets)  |   | log_chunks, cache    |     (pack token)    |    (in a VM)
              +--+---+--+--+   +----------------------+                     |
                 |   |  |  claims each Repo's `directory` queue             |
       Boat REST |   |  +--- wire --- fank-hostd --- unix --- fank-fcd      |
                 |   +------ wire --- fank-broker <----- TLS (pack token) --+
                 v                    (per Enrolled Host)        guest egress
              boat.dev
```

- **FleetDirectory**: one Place. Repository catalog, members, VM slots, the Boat quota ledger, wrapped secrets, sessions, fleet rollups.
- **Repo**: one Place per repository. Runs, steps, attempts, logs, cache index, timings and repository rollups. No secrets, no network.
- **fank-broker**: native entry on each enrolled host; the guest's only way out.
- **fank-agent**: static Hirsel image in each guest.
- **fank-hostd** and **fank-fcd**: the Firecracker driver; fcd is the one privileged Rust daemon.

## Milestones

| Milestone | Exit |
|---|---|
| M0 kernel and parts | All laws green; a hand-started agent runs a three-step plan from a recorded signed push against two local Places, with logs resumed exactly |
| M1 Boat end to end | A push to this repository arrives as a signed webhook, runs on Boat VMs and is watched live in the observatory |
| M2 Firecracker and live shell | The same push on a KVM host under 5 s cold boot; an audited shell on a held attempt |
| M3 dogfood | Hirsel's Linux CI runs on fank |

## Packages

| Path | Package | What |
|---|---|---|
| `iface/` | `hirsel.ai/fank/iface` | Wire types shared by Places, kernels, broker and agent |
| `plan/` | `hirsel.ai/fank_plan` | The pipeline SDK (published) |
| `kernel/repo/` | `hirsel.ai/fank/repo_kernel` | Pure Repo kernel |
| `kernel/directory/` | `hirsel.ai/fank/directory_kernel` | Pure Directory kernel and quota ledger |
| `evaluator/` | `hirsel.ai/fank/evaluator` | Pipeline compile, validate, authority, admission |
| `logs/` | `hirsel.ai/fank/logs` | Offset-addressed log table |
| `redact/` | `hirsel.ai/redact` | Format-pattern log scrubber (published) |
| `boat/` | `hirsel.ai/boat` | boat.dev client (published) |
| `gitread/` | `hirsel.ai/fank/gitread` | git smart-HTTP read and tree diff |
| `broker/` | `hirsel.ai/fank/broker` | Egress secret broker |
| `webhook/` | `hirsel.ai/fank/webhook` | Signed webhook intake |
| `cli/` | `hirsel.ai/fank/cli` | `fank` command line |
| `ui/` | `hirsel.ai/fank/ui` | Observatory views |
| `agent/` | `hirsel.ai/fank/agent` | Guest agent |
| `laws/` | `hirsel.ai/fank/laws` | Deterministic simulation |
| `fcd/` | Rust crate `fank-fcd` | Firecracker daemon |

Build and test commands are in [AGENTS.md](AGENTS.md).

## License

MIT
