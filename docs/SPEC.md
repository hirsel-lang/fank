# fank: Fleet-native CI/CD runner, microVM scheduler and live workflow observatory — engineering specification

Repository `hirsel-lang/fank` (name ratified by Sam, 2026-12-01). Written 2026-11-30; final rulings applied 2026-12-01.

Inputs: `PROSPECT-MOONSHOT.md` and `HIRSEL-GAPS.md` in this directory, re-checked against Hirsel `origin/main` at `244863a9` (2026-11-30; the `Exec` lines of §7.4 re-read at `7a003371`; `core/programs/auth` re-read at `152d2c33`), Fleet `origin/main` at `28dde187`, the lane ledgers, and the briefs for 3953, 9012, 6236, `room-grants-spec/DESIGN.md` and `room-latest-wait/DISCUSSION.md`.

Mode: `/wholehog`. One end state, built directly. No single-Place variant, no YAML reader, no SSH path, no forge App, no compatibility reader for any earlier shape of our own rows or wire types.

fank depends on no forge API. It reads repositories over git smart-HTTP, takes triggers from signed webhooks, the CLI and its own schedules, signs users in with Google, holds repository permissions in its own rows, and reports results in its own observatory (§6).

Markers: **[main]** verified on `origin/main` today; **[flight]** a lane is building it; **[new]** nothing exists; **[recall]** from memory, to confirm in M0 (§0.3).

---

## 0. Reconciliation and decisions

### 0.1 Where the two reports were out of date or disagreed

| Topic | PROSPECT said | GAPS said | Now (checked) | This spec |
|---|---|---|---|---|
| `std.cdc` | chunk blobs with `std.cdc` | — | Deleted by Compiler 6231 (`9de496a0`); `core/std/` has no `cdc` | Whole-blob content addressing by SHA-256. No chunk dedup in v1. |
| `hirsel-lang/html` | holds only a LICENSE | 4139 running | 4139 pushed `36b9967`, CI green, unpublished; waits on Verification 5133 | The observatory depends on the published `hirsel.ai/html@1` and `hirsel.ai/datastar@2` on it |
| `At(T)`, `host enroll`, `Spoke`, `notify` | "not found" | found | `Due = AfterCommit \| At(u64)` **[main]**; `host show\|enroll` landed (9000); `Spoke` (3942) and `room_client.notify` (3943) **[flight]**: main still has `Grant = Denied \| Watch \| Join` and no `notify` | Used as named |
| 9015 head-CAS move | — | running | Done (`c84e4dea`) | Not a dependency |
| 4134 | — | might include streaming zstd encode | Landed `8420d43c` as a step-decoder stop reason; no streaming encoder | gzip (`std.flate`) for archives; zstd encoder is polish |
| Guest control channel | vsock + MMDS on Firecracker | outbound TLS on TAP, no vsock | Hirsel has no `AF_VSOCK` | Outbound TLS for every driver. One agent image. MMDS carries only the offer on Firecracker. |
| Live log transport | durable log, Room as optional hint | worker streams to a Room as `Spoke` | Rooms are lossy (ring 65,536 B on main) and unordered against commits | Durable rows are the only source. The Room hint is optional and specified in §5.3. Rooms carry the shell display only. |
| Topology | repo Place + pool Place | hub + repo Places; single Place is a stepping stone, lead's call | Lead ruled: no stepping stone | `FleetDirectory` + one `Repo` Place per repository (§1) |
| 3953 | — | brief not read | Not launched (queued behind 3947, which is running). Brief rules claim, session lease, fenced completion, release. It rules no renewal, no dynamic queue names, no dead-letter. | Four addenda go into 3953's design note before launch (§3.5) |
| Login | — | not verified | `exchange.hirsel:40` `exchange_oidc` posts the code and PKCE verifier as sealed segments and returns only `id_token`; `oidc.hirsel` `finish_oidc` verifies it against the cached JWKS (RS256/ES256/EdDSA, `iss`, `aud`, nonce) and returns `Identity{issuer, subject}`. Google is a standard OIDC provider with an ID token. | Google sign-in through `cache_provider` → `begin_oidc` → `exchange_oidc` → `finish_oidc` → `auth.create`, unchanged (§6.5). No new `auth` lane. |
| Boat REST fields | confirm | — | `boat new --help` today lists `--network open\|deny\|allow\|environment`, `--allow` (≤100), `--inbound open\|boat-only`, `--fail-fast`, `--no-monitoring`, `--no-snapshots`, `--file` (256 KB total, `/home/user` or `/tmp`), `--setup-file` (64 KB). Fleet's client sends only `{"type","noEnv","ttlSeconds",…}`. Deletion is verified in code: `DELETE /sandboxes/{id}?org=` with `X-Ascii-Confirm-Delete: <id>` → 202 `{"operation":{"id","kind":"sandbox","targetId","status"}}`, then `GET /deletion-operations/{id}?org=` until `completed` (`oauth.hirsel:523–553`). | REST body names captured (§0.3 F1) |
| Subprotocol | — | `hirsel.5` in the Room design, `hirsel.8` on main | `launch.md:98` says `hirsel.8` | "the current wire subprotocol"; no number is pinned in fank |
| `Exec` in a Place | — | `launch.md` contradicts `exec.md` and the code | Confirmed at `7a003371`. Sam ruled 2026-11-30: a served Place may take `Exec` under the operator's explicit grant, in a dedicated OS process. `launch.md:2344` and `exec.md:102` are right; `exec.md:72–74` and the driver refusal are wrong. | Hirsel lane `place-exec-grant` removes the refusal (§7.4). fank's Places stay `Exec`-free by choice (D11). |

### 0.2 Decisions made here

Each names the `/wholehog` option. All are reversible until M1 ships unless marked.

| # | Decision | `/wholehog` option and why |
|---|---|---|
| D1 (ruled, Sam 2026-12-01) | All cross-Place calls start at `FleetDirectory`. `Repo` Places hold no credential, no `Secret`, no `Net`. Work a `Repo` Place needs done outside itself is an item on its `directory` queue (3953), claimed by `FleetDirectory`. | This is the end state: one credential direction, and a `Repo` Place stays packable. The alternative (each `Repo` Place holds a signing key) forces a dedicated OS process per repository (`packing.md:20–22`). |
| D2 | Each Place serves its own pages. `FleetDirectory` serves the fleet observatory, login and the webhook; a `Repo` Place serves its runs under `/place/<key>/…`. | End state. The alternative (the directory renders every page from wire reads) puts every repository's read load and render code in one Place and is the stepping stone the lead ruled out. Needs the Runtime lane `front-app-route` (§7). |
| D3 | The unit a VM serves is a **pack**: an ordered set of steps of one run with identical authority. A pack is the 3953 queue. | End state: 3953's claim, lease and fenced completion are used as built, and packing (needed to live inside 200 starts a day) is not a second mechanism. |
| D4 | Logs live in a table keyed `(run, step, attempt, stream, offset)`, not in a `store.Log`. | A `store.Log` is one declared collection with one dense sequence. Attempts need independent offset spaces, key-span subscriptions and independent trims. One table gives all three and no second format. |
| D5 | No compaction of finished logs into separate objects. The rows are the log for its whole retention. | One format, one reader. At the measured volume (§5.1) the bytes do not justify a second store. |
| D6 | Secret redaction runs where the secret is: in the broker (responses on injected routes, with the runtime's `secret.Redactor` over the sealed credential) and in the agent (`raw` secrets and its own token). The `Repo` Place runs only the format-pattern scrubber. | Follows from D1: a `Repo` Place holds no secret, so it cannot hold needles. PROSPECT's "authoritative controller pass" would need the secrets in every `Repo` Place. A compromised guest that holds a `raw` secret can leak it in any encoding; brokering (§4.5) is the fix, redaction is for accidents. |
| D7 | `native` is not a v1 driver. `Driver = Boat(size) \| Firecracker(cpu, mem) \| Host(label)`. | A driver that runs Hirsel code with grants inside the controller is a second execution model. Releases use a `Trusted` step with brokered credentials. Add it only as a full design. |
| D8 | Pipelines are one file, `.fank/pipeline.hirsel`. | `compiler.evaluate` takes the guest as source members over a verified closure (`compile-module-design/DESIGN.md`, Operations); fank passes exactly one. One file is also the smallest review surface for authority. |
| D9 | Step-result cache keys are computed by the controller from git object ids, never by the guest. | A guest-computed key lets a guest poison the cache. A controller-computed key also lets a hit skip the VM, which is what the Boat budget needs. |
| D10 (ruled, Sam 2026-12-01) | Public repositories get anonymous read of runs, logs and stats. Everything else needs a session. | Public repositories are public; the forge already exposes the same source. |
| D11 (ruled, Sam 2026-12-01) | `FleetDirectory` and `Repo` Places take no `Exec` grant, although Hirsel will allow one (Sam, 2026-11-30). Every job command runs in a guest VM through `fank-agent`; `Host(label)` runs it under `fank-hostd`, a native entry. | An `Exec`-granted Place runs in a dedicated OS process and is never packed, so one `Exec` grant on `Repo` would cost a process per repository. And a job run by a control-plane Place would share an OS user with the scheduler's own state. No fank design depends on the `place-exec-grant` lane. |
| D12 (ruled, Sam 2026-12-01) | No forge App, no Check Runs, no forge login, no forge API client. Identity is Google OIDC; repository permission is fank's own `members` rows on `FleetDirectory`; triggers are HMAC-signed webhooks, `fank run` and fank's schedules; repository content is read over git smart-HTTP. Results live in the observatory (§6). | One identity provider, one permission source, one read path that every git host serves. A forge App would make fank's permissions, triggers and status surface a second copy of one forge's. |
| D13 | `Fetch` reads the repository with git smart-HTTP protocol v2 `fetch`: one shallow request for the head and base commits with `filter blob:none` (commits and trees only), then one request for the pipeline blob by object id. The controller parses the pack (`std.sha1`, `std.flate`, delta apply) in module `gitread`, computes changed paths by tree diff, and reads the object ids of `cache.inputs` from the trees. Public repositories: anonymous. Private repositories: a brokered read credential, the `secrets` row `(repo, "git-read")`, attached as HTTP Basic narrowed to `tls_send(<git host>)`. | Every git host serves smart-HTTP; one mechanism covers public and private repositories, and changed paths are exact rather than a forge's truncated list. |

### 0.3 Facts to capture in M0 (each has an owner lane in §8)

| # | Fact | How |
|---|---|---|
| F1 | REST body field names for Boat `network`/`allow`, `inbound`, fail-fast, `noMonitoring`, `noSnapshots`, create-time files, setup file | Point the pinned `boat` CLI at a local listener with `--api-url`; record request bodies only, never headers. Lane 10005. |
| F2 | git smart-HTTP v2 `fetch` with `deepen 1` and `filter blob:none` is served by the hosts fank targets (github.com, Gitea/Forgejo), and the delta forms they send (`OFS_DELTA`, `REF_DELTA`) | **Answered (lane 10006, 2026-12-01): yes.** github.com (octocat/Hello-World) and Forgejo (codeberg.org, `git/2.56.1`) both serve a v2 `fetch` with `deepen 1` and `filter blob:none`: a `shallow-info` section, then `packfile` on sideband-64k (band 2 progress unless `no-progress`). Both serve a second `fetch` of one blob by object id when the blob is reachable from an advertised ref; Forgejo answers `ERR upload-pack: not our ref` otherwise. A one-commit shallow pack held no deltas on either host; `git pack-objects` writes `OFS_DELTA` with `--delta-base-offset` and `REF_DELTA` without it, and `gitread` resolves both in either order. Recorded in `gitread/laws.hirsel`. |
| F3 | A granted trigger attempt inside a Place can hold a waiting 3953 `claim` against another Place | Law in 3953 (§3.5 addendum e). |
| F4 | Wire entry argument bound of at least 131,136 B for `append` | Runner entry registration; lane 10010. |
| F5 | Bucket request rate of a `Repo` Place on `objects@1` at 20 running attempts (§5.1) | Measured under `std.sim.s3` (lane 10021): 2 PUTs per durable commit, 22 requests a second unattached at 20 attempts (§5.1). The real-bucket run is still open: the lane's host had no bucket credentials. |
| F7 | `http_client` streams a request body through to an upstream and a response body back without buffering | **Answered (lane 10006, Hirsel `152d2c33`): yes.** A request with `body: Fixed(n)` or `Chunked` sends only its head at `start` (a `Protected` header goes out in that one `tls.send_secret` message); the body follows in caller-sized `write` calls. On the response side `read(mut c, mut into)` decodes one span into the caller's bounded buffer per call, and payload bytes land in `into` without staging; only the head is held, in `http1.HEAD_MAX` (32 KiB). `relay_fields`/`relay_body` relay a head and body unbuffered. So the broker's memory per request is the head bound plus its own copy buffer, whatever the body size. |

**F1, captured 2026-12-01** (lane 10005, `boat` CLI 1.0.112 `boat new --api-url http://127.0.0.1:<port>`, request bodies only). `hirsel.ai/boat` `create_body` emits these and the law `create_body_uses_boat_field_names` checks it against the capture. The CLI posts to `/api/boat/sandboxes`; the client keeps Fleet's verified `/api/v1/` paths.

| Flag | Body | Absent flag |
|---|---|---|
| `--type T` | `"type":"T"` | omitted |
| `--name N` | `"name":"N"` | omitted |
| `--ttl S` | `"ttlSeconds":S` | `3600` (CLI default) |
| `--no-env` | `"noEnv":true` | omitted |
| `--from NAME` | `"from":"NAME"` | omitted |
| `--fail-fast` | `"failFast":true` | omitted |
| `--no-monitoring` | `"monitoring":false` | omitted |
| `--no-snapshots` | `"snapshots":false` | omitted |
| `--network open\|deny` | `"network":{"mode":"open"\|"deny","allow":[]}` | no `network` |
| `--network allow --allow A …` | `"network":{"mode":"allow","allow":["A",…]}` | |
| `--network environment` | `"network":{"mode":"environment"}` | |
| `--inbound open\|boat-only` | `"network":{…,"inbound":"open"\|"boat-only"}`; alone, `network` has no `mode` | omitted |
| `--file PATH=LOCAL` | `"files":[{"path":"PATH","content":"<text>"}]` | omitted |
| `--setup-file F` | `"setupScript":"<text of F>"` | omitted |
| labels (no CLI flag; Fleet's create body) | `"labels":{"k":"v"}` | omitted |

---

## 1. Architecture and `/wholehog` topology

### 1.1 Components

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

| Component | Kind | Holds | Runs on |
|---|---|---|---|
| `FleetDirectory` | Place, dedicated OS process (it holds `Secret`s) | Enrolled hosts, repo catalog, members, VM slots, Boat account and quota ledger, broker leases, wrapped secrets, user sessions, cross-repo run heads and fleet rollups | an Enrolled Host |
| `Repo` | Place, one per repository: a child of the `Repo` Place class, class key `tenants.directory.key(keys.join([repo id as 8 bytes BE]), epoch)` in the `tenants@1` directory `repo` (id and epoch allocated by `FleetDirectory`), Place key `PlaceKey` derived by the platform as an HMAC of the application key under the class secret (`programmatic-place-design/DESIGN.md` §5.2), no `Secret`, no `Net` | Events, runs, plans, steps, attempts, packs, log chunks, artifacts, cache index, approvals, members mirror, shell leases, timings and repository rollups, the `directory` queue and one pack queue per pack | pooled on Enrolled Hosts once 3818 lands; own process until then |
| `fank-broker` | native entry (not a Place) | Nothing durable. Token verify key, lease policies and their wrapped secrets by subscription; a secret is unwrapped for one request and dropped with it | every Enrolled Host that fronts guests |
| `fank-hostd` | native entry, pure Hirsel | Nothing durable. Claims provision orders for its host from `FleetDirectory` | every KVM Enrolled Host |
| `fank-fcd` | privileged Rust daemon | VM jails, TAPs, nftables tables, scratch files, tombstones | every KVM Enrolled Host |
| `fank-agent` | native entry with `Exec`, pure Hirsel static image under the runtime-only launcher (6236) | One pack token | inside every guest; started by `fank-hostd` for `Host(label)` |

**Two tiers.** Tier 1 is Enrolled Hosts: long-lived machines on the `fleet@1` roster that serve Places and run broker, hostd and fcd. Tier 2 is Leased Guests: one VM per pack generation. A guest is never on the roster (64 fixed slots, and a roster node needs a listen address). It dials out and holds nothing but its token.

### 1.2 Why exactly these two Place types

- A repository is the unit of ownership, move, quota, deletion and wake. One Place per repository gets fencing, cold start and move from the platform. A cold `Repo` Place is a class child that is only catalog rows (a group row, a wake row, a class index entry): zero RAM while idle, so the count of repositories is bounded by catalog storage. A live, idle `Repo` Place packed in a pack host costs its dormant size (29,177 B measured, G8c target 512 B).
- Shared limits need one owner. Boat's account limits, host RAM, the Google client and the secrets that reach git hosts and Boat are account-wide, so they live in the one `FleetDirectory`.
- Nothing else is a Place. Per-run Places were rejected in PROSPECT 3.3. The broker carries bulk bytes and must not sit on a commit path, so it is a native entry.

### 1.3 Cross-Place interface (the only one)

Every call is made by `FleetDirectory` with a **fank token** (package `token/`): a JWS with header `{"typ":"fank-v1","alg":"EdDSA"}` over the codec bytes of `Token{audience, action: Directory | Pack | User | Cli, subject, expires_ms}`, signed with `FleetDirectory`'s Ed25519 key. Here the audience is the `Repo` Place's name `r-<repo id>.<epoch>` (`iface.place_name`, from the class key `places.ensure` was called with, which the Place reads back from its `places.Seed`; `PlaceKey` is opaque to programs) and the action `Directory`. The `Repo` Place verifies it in its wire bind with the public key it received at creation, the body of its `tenants@1` child seed. Caller issuer `4`, empty subject. fank signs its own token because `auth.mint_scoped` refuses a lifetime over 300 s and a pack token outlives its steps (§4.1); the issuer is not `1` because Runner keeps issuer 1 for its anonymous sessions and refuses a binding that returns it. The Place's own trigger runs are Caller issuer `0`.

The caller on `FleetDirectory`'s side is its **worker** (`places/directory/work/`): a task of the Directory process that is a wire client of the Directory's own Place and of every `Active` `Repo` Place. `FleetDirectory`'s Place holds no `Net`, `Places` or `Secret`. Every act a transition leaves (a Boat or host call, an outbox message, a `tenants@1` child job that ensures or removes a child) is written to its claimed-work queue `work` in the same commit, one item per act, and the worker claims it, performs it and reports the outcome with `job_done`; a child job's outcome is the platform's `tenants.effects.Ack`, folded by `tenants.effects.settle`. When it starts, the worker lists the `Repo` class and reports the keys with `census`, and the Place ensures each wanted child that is not listed and removes each listed key no entry wants (`tenants.reconcile.plan`, TEN-5). `tenants.effects.drive` is not used: it needs the Directory's Place to hold the `Places` grant, which only the worker holds here. The worker opens its own Place with the same token under audience `fleet`, and is Caller issuer `4` there; a `Directory` token for a `Repo` Place does not open it. Everything outside the two Places (the platform's `places`, the Front route to a child, the git remote, Boat) is asked of one function the worker is given (`directory_work.Outside`). The Directory process's own answers are in `places/directory/work/outside.hirsel`: `child` derives the seed (TEN-6) and calls `places.ensure` or `places.remove`, `census` lists the class, and `way` turns a child's `Reach.base` (its path on the Front, `/place/<PlaceKey>/hirsel`) into a `wss://` wire route on the Front's origin. As built: `runner.wire_client.route` admits only the path `/hirsel`, so `way` answers no route for a class child until the wire client takes a route with a path (Hirsel upstream).

The program is `places/directory/serve` (entry `hirsel.ai/fank/directory_serve@1/serve/main`), which a platform host starts with the `Repo` class's `places.Places`. It runs the Place in one task and the worker beside it; the worker dials the Place's own loopback listener once it is `Ready`, opens it again whenever its session is lost, and ends when the Place has ended. Its grants are the store `Dir`, a state `Dir`, `Net`, the `Repo` class, `Env` (`BOAT_CLIENT_ID`) and three host `Secret`s: the key-encryption key, the hub secret that derives each child's seed (TEN-6) and the Boat client secret. The state `Dir` holds `directory.json` (`{"front","broker","bucket"}`, the three `https` origins of an offer, §4.1) and `signing.key`. **The signing key is never configured**: the first start makes it with `secret.sign_key(Ed25519, …)` and keeps it wrapped under the key-encryption key (`secret.wrap`); every later start unwraps that file, and `secret.public_key` yields the verify key that is the body of every child's seed. A `signing.key` that cannot be read or unwrapped refuses the start and is never replaced, because a new key would open no existing `Repo` Place.

**Directory → Repo entries** (each `transact_recovered`, keyed as shown):

| Entry | Key | Effect |
|---|---|---|
| `ingest(ev: ForgeEvent)` | `ev.key` | Insert `events` row; run §3.3 intake. Duplicate returns the committed reply. |
| `slot_event(pack: PackRef, ev: SlotEvent)` | `(pack, ev seq)` | `SlotEvent = Waiting(reason) \| Up(vm) \| Destroyed \| Stuck(reason)`; mirrors the slot into `packs`. |
| `member(subject: Subject, grant: Option[Permission], version: u64)` | `(subject, version)` | Upsert or delete the `members` mirror row (§6.5). An older `version` changes nothing. |
| `configure(config: Config, public: bool)` | — | Set the trusted refs, default ref and plan closure digest, and whether anonymous callers may read (§6.5). Sent at creation and at every settings change. |

`ForgeEvent` is the one trigger shape, whatever its source:

```
type ForgeEvent { key: EventKey, received_ms: u64, body: EventBody }
type EventKey   = Delivery(Bytes)          // webhook delivery id (≤ 64 B)
                | Manual(Bytes)            // `fank run` nonce (16 B)
                | Tick(u32, u64)           // (schedule, due_ms)
type EventBody  = Push(PushBody) | PullRequest(PrBody) | Manual(ManualBody) | Schedule(u32)
type PushBody   { ref: Forge, before: Sha, after: Sha, pusher: Forge }
type PrBody     { action: PrAction, number: u32, head: Sha, base: Sha, base_ref: Forge,
                  head_ref: Forge, same_repo: bool, title: Forge, author: Forge }
type PrAction   = Opened | Synchronize | Reopened | Closed
type ManualBody { by: Subject, ref: Forge, sha: Option[Sha] }
```

Schedules are `ForgeEvent{key: Tick(..), body: Schedule(..)}` sent through `ingest` by the cron trigger in `FleetDirectory` (§3.3).

**Repo → Directory effects.** A `Repo` transaction that needs outside work appends an item to its 3953 queue `directory`. `FleetDirectory` claims and completes each item; the completion is the fenced 3953 complete entry and carries the result. In the Place the family is `directory` with the one key `directory`: `effects_ready` is its readiness view, `effect_claim` hands out an item with its id and fence, and `effect_done{id, fence, run, result}` completes it. A lease that lapses re-enqueues the effect.

| Effect item | Directory does | Completion result |
|---|---|---|
| `Fetch{run, ref, sha: Option, base_sha: Option, paths}` | git smart-HTTP v2 (D13): resolve `ref` when `sha` is `None`; read `.fank/pipeline.hirsel` at `sha` and at `base_sha`, the changed paths by tree diff, the object ids of `paths`, and the head commit's author email | `Fetched{sha, head_src, base_src, changed, oids, author_email}` or `Missing(reason)` |
| `Demand{pack, class, driver, policy, ttl_ms}` | Insert `slots` row in `Waiting`; schedule (§3.6) | `Accepted` |
| `Release{pack, reason}` | Destroy the VM, confirm (§4.3, §4.4) | `Releasing`; `slot_event(Destroyed)` follows |
| `Narrow{pack, drop}` | Remove slots from the pack's broker lease (taint, §5.5) | `Narrowed` |
| `Head{run, summary}` | Upsert `run_heads`; when the run is terminal, insert its `fleet_timings` rows (§6.3) | `()` |
| `Schedules{list}` | Replace the repository's cron rows | `()` |

The worker claims each `Active` `Repo` Place's queue over its session to that Place: it subscribes to the queue's ready view (`runner.client.serve`), so an idle repository costs one open session and no polling. It hands each claimed effect to the Directory's `effect` entry and completes it at the `Repo` Place with the answer; a `Fetch` is answered by the git read `effect` names (the repository's remote and the request). An effect it could not complete stays claimed until its lease runs out. (F3 is not used: the claimant is a wire client, so the Directory's Place needs no `Net` or `Places` grant.)

### 1.4 Building now, against the true interfaces

Nothing in fank has a single-Place mode. What is missing in the platform is replaced by the platform's own current behaviour, not by fank code:

| Missing platform piece | Lane | What fank does until it lands |
|---|---|---|
| Programmatic Place creation | Place classes, `programmatic-place-design/DESIGN.md` (S&R S1–S3, Runtime R1–R5), library `tenants@1` | Landed. The worker asks `places.ensure` of the one function it is given (`directory_work.Outside`), so `FleetDirectory`'s Place itself holds no `Places` grant. A law takes a `places.Places` test parameter, which `hirsel test` grants from its own harness: the worker's real tenancy registers and removes the child there, and the law reads the class back with `places.list`. That harness registers a child and never starts it, so the law runs the `Repo` Place in-process and answers the worker's route to it. |
| One origin over many Places | Runtime 9012 + one-path slices 3–4 | Every Place's route is data: `repos.reach` is the `Reach.base` creation returned, the child's path on the Front (`/place/<PlaceKey>/hirsel`). No code reads its shape; a client joins it to the Front's origin. |
| Another Place's `bind_app` HTTP under `/place/<key>/…` | new Runtime `front-app-route` | Same as above: pages are served by the `Repo` Place at its `reach`. |
| 3953 | S&R, queued behind 3947 | The kernel (§3) is pure and needs no 3953 to run its laws. The Place wiring lane (10010) starts when 3953's design note is ratified with §3.5's addenda. |

Module build order with no platform blocker: `iface`, `plan`, `kernel/repo`, `kernel/directory`, `evaluator` (needs `compiler.evaluate`, compile-module design slice 2), `gitread`, `laws`, and the packages `boat`, `redact`. These are M0 (§8).

---

## 2. Typed pipelines and the PR authority diff

### 2.1 Authoring

One file, `.fank/pipeline.hirsel`, in the repository, exporting:

```
pub fn plan(ev: fank_plan.Event) -> fank_plan.Plan
```

It imports only `hirsel.ai/fank_plan@1` and the pure std modules in that package's closure. It receives no capability, so it cannot read files, reach the network or see the clock. There is no template language, no string interpolation into commands and no second authoring surface.

### 2.2 Evaluation

In the `Repo` Place, with a `Compiler` grant in the Place's `Grant`. A completed `Fetch` writes a granted trigger (`evaluate`) that evaluates outside any transaction and commits the result through the Place's own `planned` entry, which only Caller issuer `0` may call. The plan is a value, so evaluation is one pure interpreted call, `std.guest.evaluate`: no code generation, no stored module, no `admit_module`, no `code.load`, no `Loader` pool.

1. The closure is `fank_plan@1` under the head package `hirsel.ai/fank/pipeline` (`pipeline/`), which depends on `fank_plan` alone. A pipeline's imports resolve inside that closure: `fank_plan` and the std it is built on. Nothing there acts without a capability, and a pipeline is handed none. The `Repo` package declares it as a guest archive (`guest_archives`), so the archive is part of the Place's build, and `compiler.closure(c, archive)` holds it for each evaluation.
2. `std.guest.evaluate(k, Guest{sources: [Source{path: "pipeline.hirsel", text: source}], module: "pipeline", export: "plan", source_limit: 262144}, compiler.export_abi[fn(Event) -> Plan](), event, 50_000_000, 16 MiB)` checks the guest, whose one source takes the place of the head package's `pipeline.hirsel`, applies the hook admission rule to `plan` (no wait, grant or host operation reachable), runs it on the flat executor and returns the `Plan` value. Encoding the `Event` and decoding the `Plan` count in the guest's steps. The two limits are the constants above on every host, which are Hirsel's defaults for `host.compiler.evaluate_steps` and `host.compiler.evaluate_bytes`; a designation that sets either lower refuses the request (`Refused(Limit(Input))`, the stop `OverLimit`) and never runs it at a lower bound. A pipeline that declares patterns (§2.3) is evaluated twice: once with `answers: None` to read its declarations, then with the host's answer to each. The steps of every evaluation are charged to the granted run.
3. `EvaluateError` maps to `evaluator.Stop`, and the run ends `Refused(Stopped(stop))` with the stop on the run page (§6.1): `Diagnostics` → `Checker(rows, dropped)` (each row the checker's rule, file, line, column and message); `Compute` → `OutOfSteps(limit)`; `Memory` → `OutOfBytes(limit)`; `Failed` → `Failed(kinds)` (a `fail`; the kind of each cause, because Hirsel does not carry the text given to `fail`); `Refused(Limit(Input))` → `OverLimit` (a source over 262,144 bytes or a request over the designation's limits); any other `Refused` → `Host(reason)`. A commit with no `.fank/pipeline.hirsel`, or one that is not UTF-8, ends `Refused(NoPipeline(reason))`. A plan that is not valid or not admissible ends `Refused(BadPlan(invalid))` (§2.4). A base pipeline that does not evaluate is no base.
4. The result is validated (§2.4), encoded with the canonical codec, and stored in `plans` under `plan_digest = SHA-256(encoded)`. A plan is frozen: a run names a digest and never re-evaluates. A replay redelivers the recorded value and needs no compiler.

The evaluator's step count is canonical (CoreIR instructions, terminators and byte work under the hook cost schedule), so the same `(sha, Event, fank_plan closure digest, toolchain)` gives the same plan, the same digest and the same stop on Linux x86, Linux arm64 and macOS. A pipeline near its step bound cannot pass on one host and be refused on another.

### 2.3 Types (package `hirsel.ai/fank_plan@1`)

```
type Event  { kind: EventKind, repo: RepoId, sha: Sha, base: Option[Sha], pr: Option[u32],
              answers: Option[List[Answer]] }   // one per declared pattern; None while declaring
type EventText = Ref | Title | Author           // the name of an event text; never the text
type Field  = Of(EventText) | Changed           // Changed: some changed path (exact tree diff, D13)
type Glob   { field: Field, pattern: String }   // `*` is any run of bytes; the whole text matches
type Answer { glob: Glob, holds: bool }
type EventKind = Push | Tag | PullRequest | Schedule(u32) | Manual

type Plan   { steps: List[Step], schedules: List[Cron], declared: List[Glob] }
type Step   { name: String,               // unique, [a-z0-9_-]{1,40}
              run: List[List[String]],    // commands (argv), in order, one work directory
              image: Digest,
              driver: Driver,             // Boat(size) | Firecracker(cpu, mem_mib) | Host(label)
              needs: List[String],
              timeout_s: u32,             // required, 1..=86400
              queue_s: u32,               // max wait for capacity, default 3600
              env: List[EnvVar],          // name, EnvValue = Lit(String) | FromEvent(Ref | Title | Author)
              secrets: List[SecretUse],   // BrokeredSecret slots, or raw
              egress: List[Dest],         // Net allowlist: host name or *.suffix, port
              oidc: Option[String],       // audience
              cache: Option[Cache],       // input paths, write scope OwnRef | Shared
              inputs: List[(String, String)],  // (step, artifact name)
              outputs: List[(String, String)], // (artifact name, path)
              group: Option[Group],       // key, Supersede | Serialize
              on_failure: OnFailure }     // Fail | Hold(seconds)
type SecretUse { slot: String, mode: Brokered(Route) | Raw(env_name) }
type Route  { host: String, methods: List[Method], paths: List[PathPrefix], inject: Inject }
type Inject = Bearer | Basic(user) | Header(name) | SigV4(region, service)
```

**No event text enters a pipeline** (Compiler ruling, 2026-12-01). A ref name, a title, an author and a changed path come from outside the repository's trust. A guest that held one could leak it through its output, a diagnostic or its step count, so the `Event` has no field for any of them and nothing in `fank_plan` holds one: only the data shape enforces this. A pipeline names a text by `EventText` and does two things with the name. It asks for the text in a step's environment (`env_from_event(step, "PR_TITLE", Title)`); the controller reads the text from the `events` row when it builds the step's `StepSpec`. And it branches on a pattern: `declare(mut p, Of(Ref), "refs/heads/main")` puts a `Glob` in `Plan.declared`, the host matches each declared pattern against the text it keeps and evaluates the pipeline again with `Event.answers`, and `holds(ev, Of(Ref), "refs/heads/main")` reads the boolean. During the first evaluation `holds` is `false` and that plan is discarded, so a pipeline declares every pattern before its first branch; `holds` on a pattern that was not declared fails the evaluation. A plan declares at most 64 patterns of at most 256 bytes each (`TooManyPatterns`, `PatternTooLong`): each one is a bit about outside text that the pipeline learns. So a `Plan` holds no outside text, its digest does not move when a title is edited, and event text cannot enter an argv. `Sha` is validated hex and is allowed in an argv. This makes the usual "pass untrusted text through an environment variable" advice a rule of the data.

`Forge` is that text in its stored and wire form. It lives in `iface`, which a pipeline's closure does not contain, and host code reads it with `iface.forge_text`: the kernel to scope a lease, the Place to answer a pattern, the agent to set a step's environment.

Matrices are list expressions. A `Plan` has at most 1,024 steps and 1 MiB encoded; more is `Refused(Plan, TooLarge)`. An `Event` whose `changed` list exceeds 65,536 paths is `Refused(Event, TooLarge)`, never truncated.

### 2.4 Validation and authority

`validate(plan, class) -> Result[(), Invalid]`: at most 1,024 steps; names match `[a-z0-9_-]{1,40}` and are unique; `needs` and `inputs` name existing steps and together form a DAG; `timeout_s` in 1..=86400; `Raw` and `Hold` only with `Firecracker` or `Host` (ruled, Sam 2026-12-01: Boat guests get brokered secrets only); `Hold` at most 3,600 s (§5.5); `Host` only for `Trusted`.

`authority(plan) -> Set[Atom]`, per step name:

```
Atom = Secret(step, slot, host, methods, paths)   | Raw(step, slot)
     | Egress(step, host, port)                   | Oidc(step, audience)
     | Driver(step, kind)                         | CacheWrite(step, scope)
     | Hold(step)                                 | Image(step, digest)
```

`kind` is `OnBoat`, `OnFirecracker` or `OnHost(label)`: a different size is not different authority, a different host is. A `Secret` atom's methods and paths are sorted without repeats, so two routes that allow the same requests are one atom. An atom names its step, so a step that gains what another step already holds has grown.

**Retry class is derived, never declared.** A step is `pure` iff its atoms are only `Driver`, `Image` and `CacheWrite(OwnRef)` and its routes are the built-in read-only ones (CAS read, mirrors, read-only clone of its own repository). Anything else is `effectful`.

### 2.5 Trust class and admission

The `Repo` kernel assigns the class from the event; the plan cannot influence it.

| Class | Event | Plan evaluated from | Ceiling |
|---|---|---|---|
| `Trusted` | push to a ref matching the repository's `trusted_refs` (a `repos` setting on `FleetDirectory`, default the default branch and `refs/tags/*`), schedule, `fank run` by a member with `Maintain` | that commit | everything the plan declares |
| `Member` | push to any other ref; PR whose head is a branch of the same repository (`same_repo`: only someone with push access could create it); `fank run` by a member with `Write` | head | declared grants; growth over base needs approval |
| `Untrusted` | PR from a fork | head | no secrets, no OIDC, no raw, no hold, egress to mirrors only, drivers `Boat`/`Firecracker` only, cache read from base and default, cache write to a per-PR scope no other class reads |

`admit(head: Plan, base: Option[Plan], class) -> Admitted | NeedsApproval(List[Atom]) | Refused(Invalid)`:

- A head plan that fails `validate` is `Refused`.
- `Trusted`: `Admitted`.
- `Member`: `diff = authority(head) − authority(base)`; with no base plan (no base commit, or no pipeline at it) the base authority is empty. Empty → `Admitted`. Non-empty → `NeedsApproval(diff)`.
- `Untrusted`: `over = authority(head) − ceiling(Untrusted)`, where the ceiling is `Driver(OnBoat)`, `Driver(OnFirecracker)`, any `Image` and `CacheWrite(OwnRef)` (which the kernel maps to the per-PR scope). Every declared `Egress` is over it: mirrors are built-in routes, not declared egress. Empty → `Admitted` at `Untrusted`. Non-empty → `NeedsApproval(over)`; nothing runs.
- Admission is total and loud. There is no silent empty secret.

`freeze(head, base, class) -> Result[Frozen, Invalid]` is what the `Repo` Place calls after evaluation, for every event. `Frozen{digest, encoded, diff, admission}` is the `plans` row: the canonical encoding and its SHA-256, `diff = {added: authority(head) − authority(base), removed: authority(base) − authority(head)}` whatever the class (the authority page shows it for `Trusted` pushes too), and the admission. `diff_digest(diff)` is the diff digest an approval binds.

**Approval.** `approve(run, by)` requires `members[by].permission ≥ Maintain`, and `by`'s verified email is not the head commit's author email (from `Fetched.author_email`) unless `by` is `Admin`. It commits an `approvals` row bound to `(head sha, plan_digest, diff digest)` and admits the head plan at `Member`. A new push makes a new run with a new digest and needs a new approval. There is no mode that runs unreviewed head code with base authority.

**Surface.** The observatory page `/place/<PlaceKey>/runs/<n>/authority`: base and head atoms side by side per step, each grown atom as one line (`step test: + Egress(crates.io:443)`), added and removed marked, with the approve form. The run's DAG marks it `NeedsApproval`, and the fleet view lists it under "waiting on a person" (§6.1).

**Relation to Compiler 6240.** 6240 adds an own-package authority diff to `hirsel audit --json`: what capabilities a package's code reaches. That is the code-level counterpart and is not needed for M1, because a v1 step is argv in a VM and its authority is exactly its `Plan` atoms.

---

## 3. Durable scheduler kernel and deterministic simulation

### 3.1 Kernel shape

Two pure modules, `kernel/repo` and `kernel/directory`. Every transition has the shape

```
fn(mut tx: store.Tx, t: Tables, now_ms: u64, input: I) -> Result[List[Effect], Refusal]
```

No grant, no clock, no randomness: time is an argument and every id comes from a row. Effects are data. The Place program is a thin shell that maps wire entries and triggers onto transitions and writes each `Effect` as a trigger row or a queue item in the same transaction. The same modules run unchanged in the simulation (§3.8).

**`kernel/repo` as built (lane 10001).**

- A transition that a guest calls (`start`, `renew`, `append`, `finish`) returns `Result[Out[Result[R, Refused]], Refusal]` with `Out{reply, effects}`. An answer the guest must see (`Stale`, `Gap`, `LogCap`) is a committed reply, not an aborted transaction; `Refusal` is left for a caller's error. `finish` answers `Done` or `Behind(stream, committed)`.
- Deadlines are not effects. Every deadline of §3.4 (lease, never claimed, step timeout, queue timeout, cancel grace, `Hold` end, shell expiry) is a function of rows: `next_wake(tx, t)` returns the earliest and `tick(mut tx, t, now_ms)` applies every one that is due. The shell keeps one `At(next_wake)` trigger for the Place, so a restart needs one tick and no per-attempt trigger can be lost or doubled.
- The kernel calls `evaluator.freeze` itself in `planned`, so the stored plan and its digest come from one place.
- Not built yet: F5's real-bucket run.
- A refused run has no plan rows. `evaluator.freeze` returns an error for a plan that is not admissible, so `Frozen.admission` is `Admitted` or `NeedsApproval`; `fetched` reads it before any `plans`, `steps`, `attempts` or `packs` row is written and ends a refused run there, which settles in that commit (lane 10024; lane 10021's "refused after its plan is recorded" could not be reached).
- A superseded run's packs are released by the same `drain` as any idle pack, with reason `Finished`: stopping it ends every one of its steps in that commit. `ReleaseReason` is `Finished | Lost | Cancelled` and has no variant for a superseded run.

### 3.2 Tables

Ids: `run: u64` dense per repository; `step: u32` index in the plan; `attempt: u32`; `pack: u32`; `gen: u32`. Keys are big-endian tuples so key order is numeric order.

**`Repo` Place**

| Table | Key | Value | Notes |
|---|---|---|---|
| `events` | `key: EventKey` | `{kind, received_ms, sha, run: Option[u64], ref, title, author}` | trigger idempotency; `ref`, `title` and `author` are the event text a step's `FromEvent` environment reads at `start` (§2.3); trimmed after 14 days |
| `runs` | `run` | `{event: EventKey, sha, base, ref, base_ref, pr, class, plan: Option[Digest], state: RunState, group: Option[(key, strategy)], author_email, steps, created_ms, admitted_ms, ended_ms, settled}` | index `by_group(key, run)`, `by_sha(sha, run)`, `open(run)` over the runs not yet `settled`. `author_email` is from `Fetched` (§2.5). A run is `settled` once it has ended and none of its attempts is still stopping or held; deadlines are read only from open runs |
| `plans` | `digest` | `{frozen, derived, order}`: the evaluator's `Frozen` (canonical `Plan` bytes, diff, admission), each step's dependencies as indexes and its retry class, and the steps in dependency order | content-addressed, immutable |
| `steps` | `(run, step)` | `{pack, attempt, first, state: StepState, cache_key: Option[Digest]}` | `attempt` is the current one; `first` is the attempt that admission or a person (rerun failed, `Rerun` of an `Undecided` step) started, so `attempt - first` is the automatic retries spent (§3.4 rule 6) |
| `attempts` | `(run, step, attempt)` | `{state: AttemptState, lease: u32, pack_gen, queued_ms, offered_ms, started_ms, renewed_ms, finished_ms, committed: [u64; 3], exit: Option[Exit], taint: Option[Taint]}` | `committed[s]` = durable byte count of stream `s`; the four `_ms` stamps are the waterfall (§6.2) |
| `packs` | `(run, pack)` | `{gen, steps: List[u32], driver, policy: Digest, state: PackState, vm: Option[String], requested_ms, creating_ms, up_ms, destroyed_ms}` | |
| `log_chunks` | `(run, step, attempt, stream: u8, offset: u64)` | `{time_ms, data}` (`bytes` is a reserved word) | ≤ 131,072 B per row; §5 |
| `artifacts` | `(run, step, name)` | `{digest, size, attempt, promotable: bool}` | |
| `cache` | `(scope, key: Digest)` | `{run, step, attempt, artifacts, written_ms, hit_ms}` | scope = `Ref(name) \| Pr(n) \| Shared` |
| `approvals` | `run` | `{by, at_ms, sha, plan, diff}` | |
| `members` | `subject: Subject` | `{email, permission, version}` | mirror of `FleetDirectory.members`; written only by `member` |
| `shell_leases` | `(run, step, attempt)` | `{user, reason, granted_ms, exp_ms, state: Active \| Revoked(by) \| Expired}` | §5.5 |
| `timings` | `(step_name, finished_ms, run, step, attempt)` | `{outcome, queue_ms, boot_ms, exec_ms, cached, flaky}` | one row per terminal attempt, written by the transition that ends it; §6.3 |
| `step_daily` | `(day, step_name)` | `{runs, pass, fail, cancelled, cached, flaky, p50_ms, p95_ms, queue_p95_ms}` | computed exactly from `timings` when the day closes, and recomputed in the same transaction by any later write to a `timings` row of that day (a late flaky mark); §6.3 |
| `unrolled` | cell | `day` | the oldest day that has `timings` rows and no rollup yet; absent when there is none. The day-close deadline is the end of that day |

No stored counters or queue positions: group holder, waiting counts and quota use are derived by range reads. The only stored aggregates are `step_daily` and `fleet_daily`, which are facts about a closed day. A `step_daily` row is rewritten only by a transaction that writes a `timings` row of its closed day, and a `fleet_daily` row only when a finished run of its day is reported after the day closed (§6.3), so it always equals the statistic of its day's rows.

**`FleetDirectory` Place**

| Table | Key | Value |
|---|---|---|
| `hosts` | `host: Bytes(16)` | `{name, labels, vcpus, mem_mib, drivers, broker_url, state: Active \| Draining \| Gone, node: Option[NodeId]}` |
| `hosts.seen` | `host` | the time hostd last claimed its queue, written at most every 30 s; absent while the host is lost (§4.4) |
| `hosts.watch` | `(silent_at_ms, host)` | when a host that is not heard again counts as lost |
| `repos` | `repo: u64` (dense, allocated here) | `{slug: (host, owner, name), git_url, visibility, default_branch, trusted_refs: List[Glob], webhook_secret: Bytes (wrapped)}`. The key epoch, lifecycle state (`Creating \| Active \| Suspended \| Removed`), `places.Reach` and the slug index are the repository's entry in the `tenants@1` directory `repo` (`tenants.repo`, `tenants.repo.slugs`) |
| `members` | `(repo, subject)` | `{email, permission: Read \| Write \| Maintain \| Admin, version, set_by, set_ms}`; index `by_subject`. `version` comes from one counter for the whole Directory, so a grant made after a removal is always newer than the removal (§6.5) |
| `members.pending` | `(email, repo)` | `{permission, set_by, set_ms}`: a grant to someone who has not signed in yet |
| `people` | `email` | the subject that signed in with it |
| `admins` | `subject` | `{email, set_by, set_ms}`: fleet administrators (add repositories, enrol hosts, connect Boat) |
| `deliveries` | `(repo, delivery id)` | `{received_ms, kind, forwarded: bool}`; index `by_received`; trimmed at day close after 14 days. The repository is part of the key because forges choose their ids independently |
| `boat_account` | `()` | `{org, access: Bytes (wrapped), refresh: Bytes (wrapped), scopes, expires_ms, linked_by}` (§4.3) |
| `slots` | `(repo, run, pack, gen)` | `{driver, class, state: SlotState, host: Option, token_exp_ms, submitted_ms, probe: Option[bool], not_before_ms}`; index `done` by the time a slot reached `Destroyed`, for trimming (§6.3) |
| `boat_starts.open` | `slot` | `sent_ms`: a create charged and not yet settled (§3.6) |
| `boat_starts` | `(settled_ms, slot)` | a settled start, keyed by the time its answer was applied; trimmed at day close once older than 24 h |
| `leases` | slot key | `{policy: BrokerPolicy, exp_ms, secrets: List[Sealed{slot, wrapped, version}]}`: the `secrets` rows of every slot the policy's routes and `raw` name, still wrapped, copied at `Creating` and again at `Narrow` (a slot with no secret is left out); present only while the slot is `Creating` or `Up`; the broker's subscription |
| `secrets` | `(repo, name)` | `{wrapped: Bytes, host, inject, version, set_by, set_ms}` |
| `run_heads` | `(repo, run)` | `{sha, ref, state, waiting, updated_ms}`; index `by_updated`; non-terminal runs plus the last 50 per repository |
| `crons` | `(repo, schedule)` | `{cron, next_ms}` |
| `slot_spans` | `(down_ms, slot)` | `{place: host or Boat, up_ms, vcpus, mem_mib, class}`; written when a slot reaches `Destroyed` (§6.3) |
| `fleet_timings` | `(finished_ms, repo, run)` | `{outcome, queue_ms, boot_ms, exec_ms, steps, cached_steps, class}`; from terminal `Head` effects |
| `fleet_daily` | `(day, repo)` | `{runs, pass, fail, cancelled, p50_ms, p95_ms, queue_p95_ms, queue/boot/exec totals, steps, cached_steps, boat_starts, vm_seconds}`; exact over the day (§6.3) |
| `agenda` | `(due_ms, kind, id)` | everything the Directory must do at a time: a slot's next create, delete or poll, a schedule's next fire, an undelivered `slot_event` or tick, the day close. Every transition fires what is due and names the next wake time, so a restart needs only one tick |
| `outbox` | `id` | `{repo, slot_event or schedule tick, due_ms}`; resent every 5 s until the `Repo` Place has taken it |
| sessions | — | the `core/programs/auth` tables |

### 3.3 Trigger intake (idempotent)

There are three trigger sources and one intake path.

**Signed webhook.**

1. `POST /hooks/<repo id>` on `FleetDirectory` is a keyed HTTP operation (`http.md` K-1..K-3 **[main]**). The claim function takes the key from the delivery-id header (`X-GitHub-Delivery`, `X-Gitea-Delivery` or `X-Forgejo-Delivery`, the first present, ≤ 64 B) and checks `X-Hub-Signature-256: sha256=<hex>`, HMAC-SHA256 over the raw body, with `secret.verify_hmac_sha256` (`core/core/secret.hirsel:35`, constant-time) against the repository's own webhook secret (`repos.webhook_secret`, unwrapped with `uses = "mac"`). A missing or bad signature is `401` and writes nothing. Any forge that signs this way is accepted; nothing else about the sender is trusted.
2. The body is parsed for the push shape (`ref`, `before`, `after`, `pusher`) or the pull-request shape (`action`, `number`, `pull_request.head.sha`, `.base.sha`, `.base.ref`, `.head.ref`, whether `head.repo` is the repository itself, `title`, author login), which github.com, Gitea and Forgejo share. Any other event is `204` and writes only the `deliveries` row.
3. The operation body, `transact_recovered`, inserts `deliveries[(repo, id)]` and, for a push or pull-request event, writes the event to the `outbox` for `ingest`. It returns `202`. A redelivery with the same id to the same repository returns the committed reply and writes nothing; the same id sent to another repository is a different delivery.

**`fank run`.** The CLI (§6.5) calls the `Repo` Place's `submit(ref: Option[String], sha: Option[Sha], nonce)` over the wire; a `ref` of `None` is the repository's default ref (`config.default_ref`) with the user's session token. `submit` requires `members[caller] ≥ Write`, builds `ForgeEvent{key: Manual(nonce), body: Manual{by, ref, sha}}` and runs step 5 directly, inside its own transaction.

**Schedule.** For each `crons` row, `FleetDirectory` keeps one `At(next_ms)` trigger. When it fires it advances `next_ms` and writes `forward(Tick(schedule, due_ms))` in the same transaction.

**Intake.**

4. `forward` is an outbox message on the `work` queue: the worker calls the `Repo` Place's `ingest` keyed by the event key and reports it delivered, which sets `forwarded`. The call wakes a cold `Repo` Place.
5. `ingest` inserts `events[key]`; for an event that starts a run it allocates `run`, assigns the class (§2.5), writes the `runs` row in `Evaluating`, applies the group rule (§3.6), and appends `Fetch` to the `directory` queue. A `PullRequest(Closed)` starts nothing and cancels the PR group's non-terminal runs.

A lost delivery is recovered with the forge's own redeliver action or with `fank run`. Plan evaluation is never inside a webhook sender's timeout: it follows the completion of `Fetch`.

### 3.4 State machines

**Run.** `Evaluating → NeedsApproval(diff) → Admitted → Running → Done(Success | Failure | Cancelled | TimedOut)`; from any non-terminal state `→ Superseded(by)` or `→ Cancelled(by)`; `Evaluating → Refused(reason)`.

**Step.** `Blocked(dep) → Ready → Active(attempt) → Done(exit) | Cached(run, step) | Skipped(Dep(step) | TaintedUpstream | RunEnded) | Undecided(attempt) | Held(until) | Failed(message)`. `Failed` is a step that ended without an exit: lost on every attempt, timed out in the queue, or marked failed by a person.

**Pack** (in `Repo`, mirrored from the slot). `Planned → Requested → Waiting(reason) → Up(vm) → Draining → Destroyed`; `→ Lost`. A pack is `Planned` from admission until one of its steps is `Ready`; only then is a slot demanded.

**Slot** (in `FleetDirectory`; the VM's life).

```
Waiting(reason) -> Creating(key, sent_ms) -> Up(vm_id, up_ms) -> Destroying(vm_id, op) -> Destroyed(at)
                         |                                              |
                         +-> Ambiguous (operator)                       +-> Blocked (operator; quota slot held)
```

`Waiting.reason = Quota(Day | Hour | Minute | Active, retry_ms) | Capacity(host class) | Probe(no_ready_machine)`.

An `Up` slot is on the agenda at `token_exp_ms`. If its pack has not been released by then, the Directory reports `Stuck("ttl expired")` and destroys the VM as a release does, so a repository that never releases a pack cannot hold a host's vCPUs and memory or a place among Boat's 100 for ever. Boat's TTL and fcd's deadline end the VM itself at that time.

**Attempt.**

```
Queued(reason) -> Offered -> Started(lease) -> Finished(exit)
                     |            |
                     |            +-> Lost -> Retrying (new attempt)   [pure]
                     |                    -> Undecided                 [effectful]
                     +-> Lost(NeverClaimed) -> Retrying
any non-terminal -> Cancelling -> Cancelled        any non-terminal -> Superseded
```

`Queued.reason = Dependency(step) | Group(key, holder run) | Approval | Requested | Slot(SlotState.Waiting.reason) | OldVm(gen)`. This is the "why is this waiting" answer, and it is a stored value, not a guess. `Requested` is a slot demanded and not yet answered; `OldVm(gen)` is a retry waiting for its pack's previous generation to be confirmed destroyed. `Lost` carries its cause: `NeverClaimed | LeaseExpired | VmLost | SlotStuck(message) | AgentLeft` (`AgentLeft`: the agent called `leave` with steps still offered).

Rules:

1. **`Offered`** means the step's item is due on its pack queue.
2. **`Started` commits before any input leaves.** `start` (§4.2) commits `Offered → Started(lease + 1)` and only its reply carries the step's commands and environment. This is the existing trigger rule for outside steps.
3. **Fencing.** Every guest call carries `(run, step, attempt, lease)`. A mismatch with the row is `Stale` and changes nothing. A new attempt has a new `attempt`; a re-`start` cannot happen because `Started` is not `Offered`.
4. **Lease.** The agent renews every 20 s. The row keeps `renewed_ms`. One `At(renewed_ms + 90_000)` trigger per started attempt: when it fires and `now_ms ≥ renewed_ms + 90_000` the attempt is `Lost`; otherwise it re-arms at the new deadline. It fires at most once per 90 s. A committed `append` also sets `renewed_ms`. The agent treats its lease as gone 70 s after its last acknowledged renewal (the 20 s difference covers clock drift and one lost round trip) and kills the step.
5. **Never claimed.** `Offered` for 180 s after the pack is `Up` with no `start` is `Lost(NeverClaimed)`. It is always retryable (no step input was released) and costs a start.
6. **Loss.** On `Lost` the kernel emits `Release{pack}`. A `pure` step gets a new attempt at once, at most 2 automatic retries in a row, counted from the attempt that admission or a person started (`steps.first`), so a rerun starts a fresh allowance even when the attempts before it were lost. An `effectful` step becomes `Undecided`, shown in the observatory under "waiting on a person" with `Rerun` and `Mark failed`. `Rerun` is accepted only after the old pack is `Destroyed`. **Confirmed VM destruction is the fence for the outside world**; the lease number protects only our own rows.
7. **Timeouts.** `At(started_ms + timeout_s)` → `Cancelling` with exit `TimedOut`. `At(queued_ms + queue_s)` → the step fails with its waiting reason as the message.
8. **Cancel.** Sets `Cancelling`, which the agent sees in the `renew` reply and on its `control` subscription. `At(now + grace_ms + 10_000)` emits `Release{pack}` whatever the agent does. `grace_ms` is 30,000.
9. **Failure propagation.** A step whose dependency ends other than `Done(0)` or `Cached` is `Skipped(dep)`.

### 3.5 3953 integration, and the four addenda it needs

Mapping, all in the `Repo` Place:

| 3953 concept (brief `m1b2/run-client-claimed-work-3953.md`) | fank use |
|---|---|
| Durable item on a named queue with a due time | One item per step attempt, on the queue of its pack `(run, pack)`. Written when the pack is requested; **due** when the step is `Ready`. The item argument is `StepRef{run, step, attempt}` only. |
| `claim(queue, within_ms)` → `(id, arg)` exactly once | The agent's claim loop. One claim hands out one step. |
| Completion by a transact entry taking the id, fenced | `finish` (§4.2): writes `Finished`, artifacts, the cache row and readiness of dependents in the same transaction |
| Release on session end or lease timeout | See addendum (a) and (c) |
| Second queue | `directory`, the Repo → Directory effect queue of §1.3, claimed by `FleetDirectory` |

Addenda, to be written into `m1b2/3953-client-claimed-work.md` before the lane launches. Each is a general need; Fleet's account workflow (8040) has long claims and per-account queues too.

| | Addendum | Why |
|---|---|---|
| (a) | **Lease by renewal, not by session.** A claim is held by the claimant's `Caller` subject for `lease_ms` (queue setting) and extended by `renew(id, fence)`. A session end does not release it; the same `Caller` may reconnect and continue with the same fence. | A 45-minute step must survive a dropped connection. With release on disconnect, every blip re-runs the job. |
| (b) | **Queue names are runtime keys.** A queue family is declared like a table; the queue within it is a `Bytes` key chosen at write and at claim. | One queue per pack. A label filter would also work but is a second matching rule; a key is the simpler general shape. |
| (c) | **Attempt limit with a release entry.** A family declares `max_attempts` and an entry `fn(mut tx, id, arg)` that runs in the releasing transaction when the limit is reached. | fank uses `max_attempts = 1`: an expired lease must run `Lost` (destroy the VM, derive the retry class), not hand the item to the same zombie guest. |
| (d) | **Cancel reaches the claimant.** `triggers.request_cancel` on a claimed item is returned by the next `renew`. | One cancel path for triggers and claimed work. |
| (e) | **A Place may be a claimant.** Law: a granted trigger attempt in Place A claims from a queue in Place B and completes. | §1.3's `directory` queue. |

With (a) and (c), §3.4 rules 4–6 are 3953's lease with fank's release entry, and fank keeps no second lease table: `attempts.lease` is the fence 3953 hands out, and `renewed_ms` is its renewal time, stored on the attempt row so the observatory can show it.

As built on 3953 (`runner.triggers` family, `runner.client` `serve`/`claim`): the family is `pack`, keyed by the two big-endian words `(run, pack)`, `max_attempts = 1`, lease `LEASE_MS`. The 3953 item id and its fence never leave the Place: `queue_items[(run, step, attempt)]` holds them, and `start`, `renew`, `append` and `finish` name the `StepRef` and the kernel's fence. Every transition that changes what is offered enqueues the new offers and cancels the items of ended attempts in its own transaction. A claim checks the claimant's `PackRef` against the kernel before it hands a step out, so a token of another generation is handed nothing. The family's release entry runs the kernel's `tick`, which is what decides `Lost`.

### 3.6 Scheduling

**Groups** (`Repo` kernel). On admission of run `r` with group `(key, strategy)`:
- `Supersede`: every older non-terminal run with the same key becomes `Superseded(r)`; its attempts go to `Superseded` and its packs are released. Default group for a pull request is `pr/<number>`, so a force-push supersedes. A run has one group: its plan's first step's `group` if set, else the pull-request default.
- `Serialize`: a run's steps stay `Queued(Group(key, holder))` until it is the lowest non-terminal run number in `by_group(key)`.

**Step cache** (before any VM). When a step becomes `Ready` and is `pure` with `cache` set, the kernel computes `key = SHA-256(image ‖ commands ‖ literal env ‖ oids of cache.inputs at sha ‖ fank_plan closure digest)` from the `Fetch` result and looks up, in order, `Ref(own)`, `Ref(base)`, `Ref(default)`, then `Shared`. A hit sets the step `Cached(run, step)` and copies the artifact rows; no pack is requested if every step of the pack is cached. Only `Done(0)` attempts that are untainted write a row, to `Ref(own)` (or `Pr(n)` for `Untrusted`).

**Packing** (`Repo` kernel, at admission). Steps are grouped into packs by equality of `(class, driver, image, policy)` where `policy` is the broker policy (§4.5). An `effectful` step is always alone. `pure` steps of one group are packed first-fit-decreasing by `timeout_s` into packs whose summed `timeout_s` is at most 3,600, in dependency order. Never across runs or classes.

**Capacity** (`FleetDirectory` kernel). `Demand` rows wait in `slots` as `Waiting`. The scheduler runs after every commit that changes `slots`, `boat_starts` or `hosts`, and on `At(retry_ms)`. Order: `Trusted` before `Member` before `Untrusted`, then `submitted_ms`.

Boat is a scheduled resource with four windows, all derived from rows. Within them `FleetDirectory` creates Boat VMs unattended; the ledger is the approval (ruled, Sam 2026-12-01):

| Window | Limit | Used = |
|---|---|---|
| day | 200 | count of `boat_starts.open`, plus `boat_starts` with `settled_ms ≥ now − 86,400,000` |
| hour | 60 | same, 3,600,000 |
| minute | 12 | same, 60,000 |
| active | 100 | count of `slots` with driver `Boat` in `Creating`, `Up`, `Destroying`, `Blocked`, `Ambiguous` |

A Boat slot is granted iff `day_used < 200 − reserve(class)`, `hour_used < 60`, `minute_used < 12`, `active < 100`, where `reserve(Trusted) = 0` and `reserve(other) = 40`. Otherwise `Waiting(Quota(window, retry_ms))` with `retry_ms` = the time the oldest row leaves the tightest window, and an `At(retry_ms)` trigger. Once a minute while any slot waits on quota, the ledger is reconciled against `GET /api/v1/limits` and the smaller remaining count wins.

A start is counted from its charge until it is settled, and after that as of the time it was settled, not the time it was first sent. Boat accepts a create at some moment between the two (possibly on a resend, minutes after the first send), so counting from `sent_ms` would let a start leave the ledger's window while Boat's own window still holds it. A definite refusal deletes the charge. The price is that the ledger can hold a start slightly longer than Boat does.

Firecracker and `Host` slots are admitted against the host's free vCPU and RAM: `hosts.vcpus − Σ slot.cpu` over that host's live slots, likewise RAM. Otherwise `Waiting(Capacity(class))`.

### 3.7 Repository creation

A fleet admin adds a repository with `fank repo add <git url>` or the form on `/repos/new`. In one transaction `FleetDirectory` allocates `repo`, writes the `repos` row and adds its `repo` class entry `Creating` with a fresh webhook secret (32 random bytes, sealed and wrapped at once; shown to the admin exactly once, with the hook URL `/hooks/<repo id>`), adds the admin as `Admin` in `members`, and queues the `tenants@1` job `Ensure` for the class key on `work` (TEN-4). The worker (§1.3) claims it and calls `places.ensure(p, key, seed: tenants.child.seed(hub, "repo", key, <Directory's Ed25519 public key>))`, one catalog commit, idempotent by key (a second `ensure` with other seed bytes is `Conflict`). On `Created(reach)` or `Exists(reach)` it sends the child its settings with `configure` (the default branch `b` as the ref `refs/heads/b`) and then reports the answer: the entry becomes `Active` with its `places.Reach`, and every `members` row is sent with `member`. An ensure that got no answer is queued again while the entry is `Creating` at that epoch; a refusal ends the job and is kept on the entry (`Gone` removes it). `fank repo remove` sets `Removed`, releases every live slot and queues the `Remove` job, for which the worker calls `places.remove`; from then on that key answers `Gone` for good. Re-onboarding the same slug bumps `epoch` and ensures the new key, a new Place with a new store.

### 3.8 Deterministic simulation

Harness `laws/sim.hirsel`, run by `hirsel test --laws`. It instantiates both kernels over `memory@1` stores with a virtual clock and a seeded scheduler that picks the next event among: deliver, duplicate or drop a webhook, `fank run` or schedule tick; complete or delay an effect; guest `claim`/`start`/`renew`/`append`/`finish` with arbitrary reordering and repetition; drop a guest for a chosen duration; VM loss; Boat create that times out after succeeding; Boat delete that stalls; force-push; cancel; approve; crash (discard every in-flight effect and volatile value, then rebuild pending work from rows alone).

The `Repo` harness (`laws/repo_sim.hirsel`) has the Directory kernel as the Repo kernel's outside, in a store of its own on the same clock: each effect the `Repo` Place queues is handled by the Directory kernel, and slot events, the adder's `member` row and forwarded webhook deliveries reach the Repo kernel only as messages of the Directory's outbox. Outside the two kernels stand the `fank-fcd` model on one enrolled host with room for three of the plans' VMs, and a git read that answers with the commit asked for. A VM dies without notice to anyone; the `Repo` Place learns of it when the lease lapses.

Models, each written from its specification and not from fank code: Boat (windows, idempotency window, find-by-label, deletion operations), a webhook sender that redelivers, a guest that writes a known byte string, and `fank-fcd` (tombstones).

Laws are cases in this one harness. Each names the bug it alone catches; the oracle is the stated invariant or a model's own record.

| Law | Invariant | Bug caught |
|---|---|---|
| `one_run_per_event` | For any interleaving and duplication of deliveries, submits and ticks, `runs` has exactly one row per run-starting event key | A redelivery or a `forward` retry starts a second run |
| `stale_changes_nothing` | A guest call with a non-current `(attempt, lease)` leaves the store digest unchanged | A zombie guest finishes or logs into a newer attempt |
| `one_live_attempt` | At most one attempt per `(run, step)` is `Started` | Two VMs run one step |
| `effectful_fence` | For an `effectful` step, attempt *n+1* reaches `Started` only after the Boat or fcd model records attempt *n*'s VM as destroyed, and the Directory tells the `Repo` Place a pack is `Destroyed` only after the fcd model recorded its VM destroyed | A deploy runs twice after a lost lease; the Directory reports a slot destroyed when it has only ordered the destroy |
| `supersede_stops` | After a newer run in a `Supersede` group is admitted, no older run's attempt enters `Started`, and all its VMs reach destroyed | Force-push leaves the old push running and spending starts |
| `quota_never_exceeded` | In every window of the Boat model's own clock, accepted creates ≤ the limit, where the model answers some fail-fast creates `no_ready_machine` and counts nothing for them; a create that is not `Trusted` is never among the last 40 of its day, counting it and every create requested before it | Ledger drift under ambiguous, delayed and resent creates |
| `no_leaked_vm` | Every VM the Boat and host models created is, at quiescence, destroyed or named by a slot in `Ambiguous`/`Blocked`; every released pack was told `Destroyed`; a pack that is never released was told `Destroyed` if its host is switched off or `Gone`, and, once the Directory has said it is `Up`, within an hour of the time the model's VM dies of age (Boat's TTL, fcd's deadline). Hosts are partitioned, switched off, drained and removed during the run | A crash between create and commit leaks a VM; a fail-fast create accepted late is orphaned; a slot stays `Up` on a host that is gone; an `Up` slot whose pack is never released stays `Up` after its VM's TTL |
| `no_vm_outlives_its_pack` | With both kernels composed, at quiescence no VM of the fcd model runs, the Directory holds no slot in `Creating`, `Up` or `Destroying` and no undelivered message, and every VM ended on the Directory's order or by the schedule's kill, none at fcd's deadline; half of the Directory's in-flight answers and messages are lost at each crash | A pack the `Repo` Place stops needing without releasing it, or a release lost across a crash, leaves the VM running until its TTL |
| `host_capacity_never_exceeded` | At every create, the VMs the fcd model runs on a host need no more vCPUs or memory than the host enrolled, with hosts partitioned, switched off, drained and removed under demand above capacity | A lost host's slots are freed while their VMs still run, and the host is filled again when it returns |
| `member_change_takes_effect` | After the outbox has drained, each repository's `members` mirror (applying `member` as §1.3 states it, with messages delayed, repeated, reordered and lost) holds each person's last grant; a caller who is not `Admin` changes nothing | A grant after a removal is ignored as stale; a grant made before first sign-in is never bound |
| `delivery_forwarded_once` | Every delivery the generator made reached its own repository's `ingest`, in exactly one outbox message, with ids reused across repositories and redelivered across day closes | An id seen by one repository hides another's delivery; a redelivery starts a second run |
| `log_is_exact_prefix` | The concatenation of `log_chunks` for an attempt equals a prefix of the model guest's byte string, with planted token bodies masked, with `committed` its length, under any resend, drop and reorder; nothing past `log_cap`; a resumed read covers the stream from its offset | Duplicate or missing bytes after a reconnect; a token straddling two appends left unmasked |
| `waits_have_causes` | At quiescence every non-terminal step is `Queued` with a reason whose cause is still true (`Quota`, `Approval`, `Undecided`, `Blocked`), never `Dependency` on a terminal step, and no pack waits for a host once the host has room. Every ended run is `settled`, among them runs refused for a missing or invalid pipeline. An accepted rerun failed leaves every step passed or about to run, with reruns aimed at runs still stopping. After every commit, counting from the attempt a person last started, a step is lost at most three times in a row and fails for being lost only on the third | A run that hangs silently; a refused run that stays open; a rerun accepted while an attempt is still being stopped, which then ends cancelled with the rerun spent; a lost VM retried forever; a rerun of a thrice-lost step that fails on its first loss; a pack told to wait for a host that is never placed |
| `taint_blocks` | No attempt with a `shell_leases` row has a `cache` row or a `promotable` artifact, and no step that depends on it and holds an effectful atom reaches `Started` | A shelled build is signed or deployed |
| `rollups_match_rows` | After every commit, every `step_daily` row equals the same statistic computed by a naive pass over that day's `timings` (oracle: sort and count, written in the law), and at quiescence every closed day with `timings` rows has its rollup. Flakiness is the oracle's own: a failed or lost attempt is flaky when an attempt of the same step on the same `sha` and frozen plan, in any run, ran and passed in a later commit of the model's order; every `flaky` field must equal it | A rollup that drifts from the rows it summarises; a failure that a rerun all later passed is never counted flaky |
| `rollup_equals_recompute` | Every `fleet_daily` row of a closed day, every live `fleet_timings` window and every per-step tally equals a recomputation by counting over the finished runs reported so far, with reports duplicated, out of order, arriving after their day closed, and arriving after their day's timings were trimmed (§6.3) | A daily row frozen before a late report; a redelivered report counted twice; an off-by-one rank; a closed day rewritten from trimmed timings |

Crash and restart is a turn in every schedule of the `Repo` harness, so each `Repo` law above holds across restarts. The same turn loses half of what the Directory had in flight (answers from `fank-fcd`, messages to the `Repo` Place), which its resends make good; orders to `fank-fcd` wait on the host's queue and are not lost. There is no separate crash law for the `Repo` kernel: its transitions are transactions, a crash shows it only an effect handed over again, and a law of its own passed unchanged with crashes switched off.

---

## 4. Compute plane, drivers and the egress secret broker

### 4.1 Offer, token and agent start

At `Waiting → Creating`, `FleetDirectory` mints the **pack token**: a fank token (§1.3), audience the `Repo` Place's application key (§1.3), action `Pack`, subject `iface.pack_subject(PackRef{run, pack, gen})` (16 bytes: the run, then pack and generation, big-endian), expiry `now + 600 s + Σ timeout_s + 300 s`. It names one generation of one pack. The Place holds no `Secret`, so the token is signed where the offer is written: the worker signs it at each send of the slot's create (`outside.pack_token`), a Boat create or a host's create order alike, with the expiry the slot was charged with (`slots.token_exp_ms`), so every send carries the same claims. It is single-use in effect: each step can be started once (§3.4 rule 2), and it dies when the slot leaves `Up` (the `leases` row is deleted, and every `Repo` entry answers `Stale`).

The token is within reach of the step's processes (same OS user; an `Exec`-bearing entry must be unprivileged, EXEC-7). That is by design: **a pack token's authority equals the authority of the pack's steps**, which is why a pack never mixes policies (§3.6).

The **offer** is the only thing placed in a guest:

```json
{"v":1,"place":"https://ci.hirsel.ai/place/c7k3m2q9x4w8n6p1t5v0b2d4f6h8j0l2r","broker":"https://b1.ci.hirsel.ai",
 "bucket":"https://fank-cas.s3.eu-central-1.amazonaws.com","pack":{"run":412,"pack":0,"gen":1},"token":"<jwt>"}
```

The agent is a pure Hirsel static image run by the runtime-only launcher of Compiler 6236 (`5fa90e91`, on `origin/main`): `hirsel-run /opt/fank/agent.image`, with grants `Exec=/etc/fank/exec.policy step`, `Net` (Resolve; Connect 443 and Tls to the three origins in the offer; listen on `127.0.0.1:3128`), `Clock`, `Tasks`, `Random`, `Dir=/work`. It verifies every origin with ordinary WebPKI trust. The broker's CAS routes redirect to the bucket (§4.5 rows 3–4), and the agent follows them itself on its pooled HTTP client: an input `GET` follows the `307` (the pack token is dropped on the cross-origin hop), and an output is stored in two requests, a `PUT` to the broker that declares the output's `Content-Length` and `Expect: 100-continue` and so is answered before any body byte is sent (RFC 9110 §10.1.1), whose `307` the pooled upload returns rather than follows, then the bytes to that URL with their exact length. The agent waits for the broker's answer as long as the request may take and never sends it the body: a broker that asks for the bytes is a refused upload. A redirect to any origin but the offer's `bucket` is refused, so step bytes reach only the bucket. `agent/build.sh OUT_DIR BUCKET_HOST` bakes the bucket host into the image's grant.

The offer is the file `/work/.fank/offer.json`; the agent's log spools are `/work/.fank/spool-<stream>`. `agent/build.sh` writes the image and the policy. Profile `step` is the guest's own `/usr/bin/env` (pinned) with the one form `[Lit("-i"), Rest]` and cwd label `work` = `/work`, so a command runs as `env -i NAME=VALUE… argv…` and sees exactly the `StepSpec` environment. Each `raw` slot in `StepSpec.slots` is fetched once per attempt from `GET <broker>/raw/<name>` and passed as `<name>=<value>`; those values and the pack token are what the agent's redactor hides (§5.4).

### 4.2 Guest wire protocol

Transport: one wire session (current subprotocol) to `<place>/hirsel` over TLS, opened by the agent, credential = the pack token in Hello. The bind returns Caller issuer `2`, subject the token's 16 bytes. No inbound port on the guest. Client: `runner.client`, in the agent's `link` task (`agent/link.hirsel`), which carries the machine's calls in order, answers each as a `Reply`, reports a lost session as `Lost` and reports each new `control` row.

The route is read from the offer's `place` at every open (`runner.wire_client.route`, then `runner.client.client_route`): an `https` origin is a `wss://` route verified under WebPKI trust, an `http` origin a plain `ws://` one. A route that does not resolve, or whose TLS is refused (`CallError::Tls`), is a session that did not open, which the machine sees as `Lost`. As built: `wire_client.route` admits only the path `/hirsel`, so the agent refuses a `place` with a path prefix; `/place/<PlaceKey>` waits on a route with a path (Hirsel upstream).

```
type StepRef { run: u64, step: u32, attempt: u32 }
type Fence   = u32                                   // attempts.lease
type Exit    = Code(i32) | Signal(u8) | TimedOut | Cancelled | AgentError(String)   // ≤ 256 B
type Refused = Stale | Gap(u64) | LogCap | Denied(String)
```

| # | Call | Kind | Request → reply | Semantics |
|---|---|---|---|---|
| 1 | `claim` | 3953 claim on queue `(run, pack)` | `within_ms ≤ 25_000` → `Claimed(StepRef)` or `Empty` | Exactly one claimant per item. `Empty` → claim again while `control.open`. |
| 2 | `start` | transact | `(StepRef)` → `StepSpec` or `Stale` | Commits `Offered → Started(lease+1)`, `renewed_ms = now`. `StepSpec{fence, commands, env, workdir, timeout_ms, grace_ms, flush_ms, chunk_max, log_cap, slots, egress, inputs, outputs, shell_allowed}`. Inputs leave only in this reply. |
| 3 | `renew` | 3953 renew (addendum a) | `(StepRef, fence)` → `Continue`, `Cancel(grace_ms)` or `Stale` | Every 20 s. On `Stale`, or 70 s without a reply, the agent kills the step and stops sending. |
| 4 | `append` | transact | `(StepRef, fence, stream: u8, offset: u64, bytes ≤ 131_072)` → `Ack(committed)`, `Gap(committed)`, `LogCap` or `Stale` | §5.1. Also renews. |
| 5 | `finish` | 3953 complete | `(StepRef, fence, exit, ends: List[u64], artifacts: List[{name, digest, size}])` → `Done`, `Behind(stream, committed)` or `Stale` | `ends[s]` is how many bytes the agent wrote to stream `s`. Requires `committed[s] == ends[s]` for every stream; else `Behind(s, committed[s])`, and the agent resends that stream from `committed` and finishes again. Writes `Finished`, artifact rows, the cache row, dependents' readiness. |
| 6 | `leave` | transact | `(PackRef, reason)` → `()` | The agent has no more work. Emits `Release{pack}`. The reason is for the entry's log; the kernel transition takes only the `PackRef`. A pack that still had steps offered is lost (`AgentLeft`) and they are retried on a new generation. |
| 7 | `control` | query subscription | `(PackRef)` → one row `{open: bool, cancel: Option[(step, grace_ms)], shell: Option[ShellGrant]}` | Commit-bound push of cancel, drain and shell grant. |

Agent loop: `claim` → `start` → fetch inputs → run commands in order in a fresh `/work/s<step>-a<attempt>` (stop at the first non-zero exit) → upload outputs → flush logs → `finish` → `claim` … until `control.open` is false, then `leave` and power off. The controller releases the pack regardless of `leave`.

**Cancel.** On `Cancel(grace_ms)` (from `renew` or `control`): SIGTERM to the command, wait `grace_ms`, SIGKILL, `finish(Cancelled)` or `finish(TimedOut)`. `Exec` cannot kill a process group today; stray children die with the VM.

**Artifact and cache bytes** never touch the `Repo` Place. They go to the broker's content-addressed route (§4.5.4) by SHA-256, and only `{name, digest, size}` rides in `finish`. A digest that was never uploaded harms only the step that claimed it: every read verifies the digest. Archives are tar (`hirsel.ai/archive`) with gzip (`std.flate`).

### 4.3 Boat driver (pure Hirsel, inside `FleetDirectory`)

Runs in the Directory's worker (§1.3) using `hirsel.ai/boat` (Fleet's `harbour/boat_api/oauth.hirsel`, lifted): the driver is `outside.act` in `places/directory/work/outside.hirsel`. The Place holds no `Net` or `Secret`, so each Boat act the kernel leaves is a `work` item. Before a Boat call the worker reads the linked account, and for a create the slot's size, key epoch, `Reach` and token expiry, with the worker-only entry `boat_brief`; the driver makes the call and the worker reports the outcome with `job_done`. An act whose effect is unknown is reported with no outcome, and the kernel sends it again on its own schedule.

**Boat OAuth.** Capacity comes from one linked boat.dev account, as in Fleet. The Boat OAuth client secret and a key-encryption key are host `Secret`s of `FleetDirectory`. A fleet admin opens `/boat/connect`: `boat.discover` reads `/.well-known/oauth-authorization-server`, `boat.authorize` sends the browser to boat.dev with PKCE and the scopes `account.read sandbox.read sandbox.create sandbox.delete-own`, and `/auth/boat/callback` calls `boat.exchange`, stores the access and refresh tokens only in wrapped form (`boat.wrap`) in `boat_account`, and records the organisation. The driver unwraps the access token per call narrowed to `tls_send(boat.dev)`. When the token is within 60 s of `expires_ms` the act in hand is not sent: the driver calls `boat.refresh` and the worker stores the new wrapped tokens with the worker-only entry `boat_renewed` (one worker, so one refresh in flight); the kernel sends the act again. `/boat/disconnect` calls `boat.revoke` and deletes the row. With no linked account every Boat slot waits as `Waiting(Capacity(Boat))` and the fleet view says so.

| Phase | Rule |
|---|---|
| Probe | When a Firecracker host could also take the slot, send the create with fail-fast (F1). `no_ready_machine` → nothing was created or counted; the slot goes to the other driver or `Waiting(Probe)`. The choice is made once, at the slot's first Boat charge, and kept for all its sends (`slots.probe`). Fail-fast sends of one slot are 60 s apart, twice the call timeout, so a `no_ready_machine` answer proves no other send of that create can still be accepted; only then is the charge given back. The slot then takes a host with room at once, or waits 15 s as `Waiting(Probe)` and asks Boat again. A host stands in for a Boat shape by its size: `small` 2 vCPU / 4096 MiB, default 4 / 8192, `large` 8 / 16384, `xlarge` 16 / 32768. |
| Charge | Commit `Creating(key, sent_ms)` and the `boat_starts` row **before** sending. `key = hex(SHA-256("fank" ‖ repo ‖ run ‖ pack ‖ gen))[..32]`. |
| Create | `POST /api/v1/sandboxes?org=<wallet>`, header `Idempotency-Key: <key>`, body frozen per slot: type = size, `noEnv: true`, `ttlSeconds` = token lifetime, labels `fank.slot = <key>`, source snapshot `hirsel-runner-base`, monitoring off, inbound `boat-only`, network `allow` with exactly the broker host, the Front host and the CAS bucket host, snapshots off unless the pack has a `Hold` step, the offer as a create-time file at `/work/.fank/offer.json` (where the agent reads it, §4.1), and a setup script `setsid /opt/fank/hirsel-run /opt/fank/agent.image &` (commands time out at 30 s, so it must detach). 202 or 200 (replay) → `Up(vm_id)`. 409 `idempotency_in_progress`, 429, 503 → retry after 5 s with the same key and body. |
| Definite refusal | Any other 4xx: delete the `boat_starts` row; slot `Waiting` or the step fails with the message. |
| Ambiguous | Timeout or 5xx: keep the charge (`Ambiguous`) and retry with the same key for up to 23 h, or until the slot's token expires if that is sooner (a VM made later would hold a dead token), the gap growing from 5 s to at most 10 min. After that never resend; once the last send's 30 s call timeout has certainly passed, recover with `GET /api/v1/sandboxes?limit=2&label=fank.slot=<key>`: exactly one owned match → `Up`; none → the charge stays for its rolling day and the slot returns to `Waiting`, or, when its token has expired and its pack was never released, is reported `Stuck("ttl expired")` and ends `Destroyed`; more than one → slot `Ambiguous`, operator alert. |
| Destroy | `DELETE /api/v1/sandboxes/{id}?org=` with `X-Ascii-Confirm-Delete: <id>` → operation id; `Destroying(vm, op)`. Poll `GET /api/v1/deletion-operations/{op}?org=` every 2 s: `completed` → `Destroyed`; `pending`, `processing`, `retrying` → keep polling; anything else → `Blocked`, operator alert, the active-quota slot stays held. **`Destroyed` is the side-effect fence.** |
| TTL | `ttlSeconds` makes Boat reap a VM we lost track of. It is a backstop, not the fence. |

Boot from `hirsel-runner-base` is about 6 s. The snapshot is rebuilt for each fank release with the agent image, the runtime-only launcher and the toolchain (Verification lane, §7).

### 4.4 Firecracker driver: `fank-hostd` and `fank-fcd`

**Split.** `fank-fcd` is one minimal privileged Rust daemon behind a Unix socket, which hostd reaches with `connect_unix` + `http_client.attach`. It does only what Hirsel cannot: `/dev/kvm`, the jailer, TAP, nftables, the scratch file, teardown. `fank-hostd` (pure Hirsel, unprivileged) holds policy: it claims provision orders for its host from `FleetDirectory` (queue `host/<host id>`, the same 3953 mechanism), verifies images, drives each VM's own Firecracker API socket, places the offer in MMDS, and reports. The daemon never sees a token, a secret, or job content, and holds no network credential.

**Orders.** Every `HostCreate` and `HostDestroy` the kernel emits is first the worker's (queue `work`): the Place holds no `Secret`, so the worker writes a create's offer, with its pack token, from `directory.offer_brief` (the key epoch and `Reach.base` of the repository's child and the slot's `token_exp_ms`) and hands the order on with `directory.host_order`, which completes the `work` item and enqueues a `HostOrder{job, offer}` on `host/<host id>` (family `host`). A create carries its offer and a destroy none. A create whose repository has no reached child stays claimed and is repeated. hostd completes an order with `job_done`; one whose claim ran out is dropped and the kernel repeats it.

v1 is **cold boot only**. No snapshots, no warm pool, no virtio-fs, no shared directories.

**Socket.** HTTP/1.1 over a Unix stream socket at `/run/fank/fcd/fcd.sock`. The directory is `root:fank 0750` and is granted to hostd as a `Net` `UnixRoot`; that permission is the authentication (Hirsel Unix sockets expose no peer credentials). JSON bodies, UTF-8, `Content-Length` always. Errors are `{"error":"<code>","detail":"<text>"}`.

| Method and path | Request | Success | Errors |
|---|---|---|---|
| `GET /v1/info` | — | `200 {"api":1,"vcpus":32,"mem_mib":128000,"firecracker":"<pinned version>","kvm":true}` | — |
| `POST /v1/images` | `{"sha256":"<hex>","kind":"kernel"\|"rootfs","file":"<name in /var/lib/fank/incoming>"}` | `201 {"sha256":…,"bytes":n}`; `200` if present | `422 digest_mismatch`, `404 no_such_file` |
| `PUT /v1/vms/{id}` | see below | `201` (created) or `200` (same body replayed) with the VM document | `400 bad_request`, `409 conflict` (same id, different body), `410 gone` (id was destroyed), `422 unknown_image`, `507 no_capacity`, `500 create_failed` (every step undone) |
| `GET /v1/vms/{id}` | — | `200` VM document | `404 unknown`, `410 gone` |
| `GET /v1/vms` | — | `200 {"vms":[…]}` | — |
| `DELETE /v1/vms/{id}` | — | `200 {"id":…,"state":"destroyed","wiped":true}` | `400 bad_request` (malformed id); `500 teardown_incomplete`, see below |

`id` is `[a-z0-9]{32}`, chosen by hostd: the same `key` as §4.3. It is the idempotency key.

Create request:

```json
{"kernel":"<sha256>","rootfs":"<sha256>","vcpus":4,"mem_mib":8192,"scratch_mib":40960,
 "egress":[{"cidr":"10.90.0.1/32","port":443,"proto":"tcp"}],
 "deadline_unix_ms":1796083200000}
```

VM document:

```json
{"id":"…","state":"prepared","api_socket":"vm/<id>/api.sock",
 "guest_ip":"172.20.7.2","gateway_ip":"172.20.7.1","guest_mac":"06:00:ac:14:07:02","tap":"fk7",
 "drives":{"rootfs":"rootfs.ext4","scratch":"scratch.ext4","kernel":"vmlinux"}}
```

What `PUT` does, in order, all or nothing (a failure undoes every step and leaves no tombstone):

1. Check both images are in the root-owned read-only store `/var/lib/fank/images/<sha256>` (placed there only by `POST /v1/images`, which re-hashes the file itself).
2. Create the jail directory; hard-link the kernel and the rootfs into it read-only; create a sparse `scratch.ext4` of `scratch_mib` and format it.
3. Create one TAP in its own /30 with NAT. Install one nftables table `fank_<id>`: forward from `guest_ip` only to the `egress` entries, drop and count everything else, drop guest-to-host except the gateway's broker port, drop guest-to-guest. The metadata address is reachable only as Firecracker's MMDS.
4. Start `firecracker` under the jailer (chroot, cgroup v2 with the CPU and memory limits, uid drop, seccomp) with its API socket at `api_socket` inside the UnixRoot. State `prepared`: the process waits for configuration.
5. Arm a kill timer at `deadline_unix_ms`: write the VM record (request, network slot, deadline) and fsync it. This is the commit point; a VM without a record is debris of an interrupted create.

The VM document's `state` is `prepared`, or `destroying` while a started teardown is unconfirmed.

hostd then configures through the VM's own API socket (`connect_unix` + `http_client.attach` **[main]**): machine config, boot source (`vmlinux`, kernel arguments with the static guest address), drive `rootfs.ext4` read-only as root device, drive `scratch.ext4` read-write, the network interface on `tap` with `guest_mac`, MMDS V2 with the offer at `/fank/offer`, then `InstanceStart`. All paths are relative to the jail, so hostd can attach only what the daemon put there. The guest init mounts an overlay of scratch over the read-only base: this is the copy-on-write layer, with no device-mapper state on the host.

`DELETE` is the **confirmed destroy and wipe**. It returns `200` only after: the cgroup is killed and empty; the TAP and the nftables table are gone; the jail directory with the scratch file is unlinked; a tombstone for `id` is written and fsynced. It is idempotent, and it is valid for an id that was never created: it writes the tombstone and answers `destroyed`, after which `PUT` of that id is `410 gone`. So after one `200`, no VM with that id exists or can exist. Any failure to confirm is `500 teardown_incomplete` with the remaining resource named; hostd retries and the slot stays `Destroying`.

On start, the daemon lists its jail directories and destroys every VM past its deadline; it removes every jail, TAP, table and cgroup that no record owns (without a tombstone, so hostd's retried `PUT` succeeds). It reaps deadlines every second and repeats the debris sweep every minute. hostd reconciles `GET /v1/vms` against its orders and deletes anything it does not own.

**Host loss.** A host is *heard* each time hostd claims its queue. A host not heard for 90 s is lost; so is a host a fleet admin marks `Gone`. A `Draining` host gets no new slots and keeps the ones it has. A lost host gets no orders. Each of its `Creating` and `Up` slots is reported `Stuck("host lost")` to its repository and becomes `Destroying`, and it keeps its vCPUs and memory on the host: nobody can be told to destroy the VM, so fcd's kill timer is the fence. The create order carries the slot's `token_exp_ms` as `deadline_unix_ms`; 60 s after it (clock skew) the slot is `Destroyed` and its place is free. If the host is heard before that, the destroy order is sent as usual. A watch that fires more than 30 s late means the Directory itself was down, and the host gets the full 90 s again. An operator may clear a `Destroying` slot on a lost host by hand after checking the machine.

**Guest image.** One rootfs and one kernel config, published with their sources and digests, used for Firecracker and (as a snapshot) for Boat. `dockerd` runs inside the guest when a step needs it.

**`Host(label)`.** hostd starts the same agent as a child in a fresh work directory under a dedicated OS user, with the offer in a file. `Trusted` only. Same protocol, no VM; the "destroy" is killing the agent and deleting the directory.

### 4.5 Host-side egress secret broker (`fank-broker`)

**Rule.** No secret value enters a Boat guest, and on Firecracker or `Host` only a `Trusted` pack's declared `raw` slots do. A guest's network policy allows three destinations: the Front origin, its broker and the CAS bucket, which the agent reaches only by a presigned URL the broker hands out. Everything else it reaches, it reaches through the broker, which decides per request.

**Inside the guest** the agent listens on `127.0.0.1:3128` as a plain HTTP proxy and sets `HTTP_PROXY`, `HTTPS_PROXY` and per-tool base URLs. It forwards every request to the broker over TLS with the pack token. Tools therefore need no HTTPS-proxy support and never handle the token themselves. Per guest connection the proxy reads one request head (≤ 16 KiB), drops every `Authorization`, `Proxy-Authorization`, `Proxy-Connection` and `Connection` field the tool sent, adds the pack token as `Authorization: Bearer` and, except for `CONNECT`, `Connection: close`, then copies bytes both ways until a side closes; so every request the broker reads carries a head the proxy wrote (`agent/proxy.hirsel`; `std.http`'s server has no `CONNECT`, so the heads are read on raw sockets).

**State.** The broker is a wire client of `FleetDirectory` (host credential). It subscribes to `leases` for its host (the `leases` query answers an enrolled host the slots placed on it, and the Directory's worker session the Boat slots, which are placed on no host; anyone else gets nothing): one row per live slot holding `BrokerPolicy` and, for each slot the pack may use, the wrapped secret. It verifies tokens with the Ed25519 public key. A request whose slot key has no lease row is `403 {"refused":"lease_unknown"}` with `Retry-After: 1`; the agent retries for 10 s. Removing the row (slot leaves `Up`, or `Narrow`) revokes at the next commit round. One task owns the table (the last `leases` answer, and the CAS bytes charged to each live lease, forgotten with it); each connection asks it for its lease, so a request is decided on the newest answer. A lost session empties the table and the broker refuses everything `lease_unknown` until it is restarted (`broker/serve.hirsel`). The secrets stay wrapped in the table: a row-2 request unwraps its slot's blob under the broker's KEK (§"How injection is bound") and drops the `Secret` with the request; a blob that does not open under that key, or a slot with no secret, is `502 {"refused":"credential"}`.

A request with no pack token, one that does not verify, or one whose action is not `Pack` is `401 {"refused":"token"}`; the slot is `(repo, run, pack, gen)` from the token's audience `r-<repo>.<epoch>` and subject. A tunnel whose far side cannot be reached is `502 {"refused":"unreachable"}`, an injected request whose upstream cannot be reached or answers badly `502 {"refused":"upstream"}`, and a decision this build does not carry out `501 {"refused":"not_built"}` (rows 5 and 6, and `SigV4` injection).

**Start.** `fank-broker` (`broker.main`) is granted a config directory, `Net`, `Clock`, `Random`, `Tasks` and three `Secret`s: `kek` (use `wrap`, the Enrolled Hosts' KEK), `tls_key` (use `tls_serve`, its certificate's key) and `bucket_root` (use `kdf`, the bucket's SigV4 secret). The directory holds `broker.json` (`directory`: the Directory's wire URL, `wss://<host>[:<port>]/hirsel`, verified under WebPKI trust; `verify_key`: hex of its Ed25519 public key; `listen`: the guest port; `bucket_origin`, `bucket_host`, `bucket_port`, `bucket_path`, `bucket_access_key`, `bucket_token`, `region`: the bucket), `chain.pem` (leaf first) and `host.token`, the host's fank token (action `Host`, audience `fleet`, subject the host id) it binds to the Directory with. It serves TLS on `listen`, one request per connection or one tunnel, at most 1,024 connections at a time.

```
type BrokerPolicy { routes: List[(SlotName, Route)], raw: List[SlotName], egress: List[Dest],
                    cas_read: List[Scope], cas_write: Scope, cas_quota_bytes: u64, oidc: Option[String] }
```

**Guest-facing interface** (TLS, `Authorization: Bearer <pack token>` or the token as the Basic password, for git):

| # | Request | Decision | Action |
|---|---|---|---|
| 1 | `CONNECT host:port` | `(host, port)` matches an `egress` entry (exact or `*.suffix`, which needs at least one label before the suffix); or is the CAS bucket's own `host:port` (rows 3–4 hand out URLs on it); the name resolves to at least one address and **every** resolved address is `net.class` `Public` (an IPv4-mapped or NAT64 `64:ff9b::/96` address is classified by its embedded IPv4), so no loopback, link-local, private or metadata address; the broker's own `Connect` grant carries the `public` reach (NET-18) as well | Tunnel bytes. No credential, no inspection. |
| 2 | any method `/slot/<name>/<path>` | Route exists; method in `methods`; path matches a `paths` prefix at a segment boundary (`/a/b` admits `/a/b` and `/a/b/c`, not `/a/bc`; a prefix ending in `/` admits everything below it); a path with a `.` or `..` segment, a backslash, or a percent-encoded `.`, `/` or `\` is refused first, so the upstream cannot read it as another path; body ≤ 1 GiB | Forward to `https://<route.host>/<path>`. Drop inbound `Authorization`, `Cookie`, `Proxy-*`. Attach the credential. Do not follow redirects; return them. Stream the response body, and each response header value and any upstream text written to diagnostics, through the runtime redactor for that credential (§5.4); a credential that cannot be redacted is not sent (`502 {"refused":"credential"}`), and a redactor error ends the response by reset, never with the credential. |
| 3 | `GET\|HEAD /cas/sha256/<hex>` | `cas_read` is not empty | `307` to a presigned bucket `GET` (`std.sigv4.presign`, query-string SigV4) under the repository's own prefix when `cas_read` holds an `OwnRef` or `Pr` scope, under `fank/shared/` when it holds only `Shared`: the request names a digest, not a scope, so one read looks in one prefix. The reader verifies the digest; the agent does for every input. |
| 4 | `PUT /cas/sha256/<hex>` with `Content-Length` (required, ≤ 5 GiB) and `Expect: 100-continue`; the broker answers on the head and never reads the body | within `cas_quota_bytes`, charged the declared length when the URL is handed out | `307` to a presigned bucket `PUT`. |
| 5 | `GET /raw/<name>` | `name` in `raw` | Return the secret value. Only `Trusted` packs on `Firecracker` or `Host` (ruled, Sam 2026-12-01); a Boat pack's policy never has a `raw` entry. |
| 6 | `POST /oidc/token` | `oidc` set (M3) | Ask `FleetDirectory` to mint a workload token for the audience. |
| 7 | `GET /blob/<repo id>/<hex>` with a `User` token whose audience is `blob/<repo id>` (no pack token, no lease) | the token verifies and names this repository | `302` to a presigned bucket `GET` of `fank/r/<repo id>/cas/sha256/<hh>/<hex>` that ends with the token, at most 900 s. `FleetDirectory` mints the token for a signed-in viewer of the repository with the viewer's session end as its expiry. |

**Presigned URLs.** A URL is signed at the request's time for at most `URL_MAX_S` (900 s) and never past the authority it was handed out under: the pack's lease (`leases.exp_ms`) for rows 3–4, the viewer's session for `/blob` (§6.1). Under 1 s of authority left is `403 {"refused":"expired"}`; a bucket that cannot sign is `503 {"refused":"unsigned"}`. A presigned `PUT` binds the method, key and expiry but not the length or digest (presigning signs no body), so a pack can put at most 5 GiB per URL under its own key until the URL expires, and the quota counts the declared length; readers verify digests, so a wrong body under a key is a failed read, never a wrong artifact. The bucket origin is account- or bucket-scoped so the CONNECT rule above admits it and nothing else on that host.

Everything else is `403 {"refused":"no_route"}` and is logged to the attempt's diagnostics stream with the method, host and path, so a missing grant is visible in the run.

**How injection is bound to its destination.** A stored secret is `secret.wrap`ped under a key-encryption key that is a host `Secret` on Enrolled Hosts. The broker `secret.unwrap`s it with `uses = "tls_send(<route.host>) redact(2048)"` and attaches it as a `Protected(prefix, secret)` header value **[main]** (`core/std/http_client.hirsel:1`, the mechanism `exchange_oidc` uses for the authorization code). The Hirsel runtime refuses to send a `Secret` narrowed to `tls_send(H)` on any connection but TLS to `H`. So "credentials only on allowed hosts" is enforced below the broker's own code; the broker's code adds the method and path rule.

| `Inject` | Attached as |
|---|---|
| `Bearer` | `Authorization: Bearer <secret>` |
| `Basic(user)` | `Authorization: Basic <derive_base64(secret, "<user>:", "")>`: the stored value is the password, and the runtime derives RFC 7617's `base64(user ":" password)` as a child `Secret` with the same `tls_send` use and the class `redact(4⌈(len(prefix) + 2050)/3⌉)` its encoding fits (TLS-5); the redactor holds the child and the password. A password over 2,048 bytes is refused `credential` |
| `Header(name)` | `<name>: <secret>` |
| `SigV4(region, service)` | `std.sigv4` header signing with the sealed key |

**Built-in routes** every pack has: `cas` (rows 3–4), package and toolchain mirrors (read-only), and `git` for its own repository restricted to `GET <git_url>/info/refs?service=git-upload-pack` and `POST <git_url>/git-upload-pack` (read-only clone), carrying the `git-read` credential of D13 for a private repository. Push (`git-receive-pack`) is a declared route with its own secret and appears in the authority diff. Kiln is a declared read-only route for Buck2 steps.

**Bucket layout.** `fank/r/<repo id>/cas/sha256/<hh>/<hex>` per repository (the `OwnRef` and `Pr` scopes) and `fank/shared/cas/…` written only by `Trusted` packs granted `CacheWrite(Shared)`. Each prefix has one owner. Garbage collection per repository: a daily `FleetDirectory` trigger pages the `Repo` Place's live digests (`artifacts`, `cache`), lists the prefix, and deletes blobs that are unreferenced and older than 24 h.

**Setting a secret.** A maintainer posts it to `FleetDirectory` over TLS. The handler seals the bytes at once and stores only the wrapped form. No entry returns a value; the observatory shows name, host, route, version, who and when.

---

## 5. Durable logs, redaction and the audited shell

### 5.1 Log path

```
step stdout+stderr -> agent: scrub (raw needles) -> spool -> append(offset, bytes) -> Repo Place:
   pattern scrub -> commit {log_chunks row, attempts.committed, renewed_ms} -> Ack(committed)
```

- **Streams.** `0` output (stdout and stderr merged in read order), `1` shell transcript, `2` agent diagnostics (broker refusals, cancel, exit). Each has its own offset space starting at 0.
- **Agent spool.** A file-backed ring of 64 MiB per stream. Bytes stay until an `Ack` covers them. When it is full the agent stops reading the pipe and the step blocks on write: nothing is dropped.
- **Flush rule.** The agent sends when the unsent buffer reaches `chunk_max` (131,072 B) or `flush_ms` (2,000 ms) has passed since the oldest unsent byte, and never has more than one `append` in flight per stream. Steady output therefore costs at most one commit every 2 s per attempt; a burst costs one commit per 128 KiB round trip. Both values come from `StepSpec`, so the controller owns the cadence.
- **`append` semantics.** With `c = attempts.committed[stream]`: `offset == c` → write the row at key offset `c`, set `c += len`, `Ack(c)`. `offset < c` → drop the overlapping prefix; if anything remains, write it at `c`; `Ack(c)`. `offset > c` → `Gap(c)`, nothing written. So resend after a reconnect is idempotent and the rows are always a gapless prefix.
- **Resume.** A reader asks for a byte offset. The first row is the one with the greatest key offset ≤ the request (one reverse range read); later rows follow in key order. Running and finished attempts read the same rows.
- **Cap.** `log_cap` is 1 GiB per stream; the `append` that would pass it returns `LogCap` and the kernel fails the step.
- **Retention.** A daily trigger deletes `log_chunks` of runs older than 90 days (30 for `Untrusted`).
- **Bucket request rate.** A commit in a `Repo` Place on `objects@1` is one group entry plus its conditional head write, and the Store groups commits that are ready together. With the 2 s flush and the 20 s renewal, 20 running attempts make at most about 11 commits a second in one Place before grouping. On the attached host journal stream (STORE-SPEC §12.11), commits of all Places on a host share batches: one batch PUT and one register GET per batch at `max_wait_ms` up to 100, so at most 10 PUTs a second per host whatever the attempt count (law L90-K). `Repo` Places are deployed attached to the host stream. The only knob is `flush_ms`.
- **F5, measured (lane 10021, pin `152d2c33`).** Method: the `Repo` kernel on a Store opened on `objects@1` over `std.sim.s3` (one lane, unattached), 20 attempts in `Started`, 60 s of the simulated clock, each attempt appending 1 KiB every 2 s and renewing every 20 s, every commit awaited with `store.durable`; requests counted from the service's request log. Result: every durable commit is 2 PUTs (one entry object, one conditional head write), and nothing else scales with load (7 LISTs and 7 conditional head GETs a minute). With the 20 attempts spread 100 ms apart nothing groups: 660 commits, 1 320 PUTs, **22 requests a second**. With all 20 appending in the same instant the Store grouped them to 156 flushes: 312 PUTs, 5.2 requests a second. So the unattached rate is 1.1 requests a second per running attempt in the worst case, which is why `Repo` Places stay attached to the host stream. Not done: the run against a real bucket (no credentials on the lane's host), so request latency and its effect on grouping are unmeasured.

### 5.2 Live tail

The log view is a query subscription over the key span `[(run, step, attempt, stream, from), (run, step, attempt, stream + 1, 0))` rendered as SSE (§6.2). Every batch is commit-bound, ordered and exact, and a reconnect resumes from the last offset the page holds. Expected latency is `flush_ms` plus one commit.

### 5.3 Room live-tail hint (optional)

Built only if the measured p95 from byte written to byte on screen exceeds 3 s at the default cadence. Shape: a Room per attempt; the agent is a `Spoke` and sends `Hint{offset, bytes ≤ 16 KiB}` as output arrives; viewers are `Watch`. A viewer appends a hint only if `hint.offset` equals the end of what it shows; on a Room `gap` or any other offset it ignores hints until the next committed batch. Hints are lossy by design, are never stored, and never appear in a permalink or a download. Needs 3942, 3948, 3949.

### 5.4 Redaction

Secrets are redacted by the runtime's `secret.Redactor` (Hirsel TLS-5 "Redaction"); fank keeps no needle code. A redactor is built from sealed secrets that permit `redact`, never from plaintext, so the broker redacts a credential it can only send.

- **Semantics** (TLS-5). Each secret is split into lines; a line shorter than 6 bytes is dropped. Each line gives the encoder set GitHub Actions uses: raw, quote-trimmed, Base64 at three alignments, JSON-, URI-, XML- and shell-escaped. Every byte inside an occurrence becomes part of one `***` per run of overlapping occurrences. The redactor holds back exactly the last 24,575 bytes, so a secret split at any chunk boundary is found and the hold-back reveals nothing about a needle's length.
- **Limits.** A secret is sealed under a redact class `redact(<max bytes>)` and must have a line of at least 6 bytes; a longer secret is `Invalid` at `seal`. Each secret is charged by its class, about 625 bytes per class byte (`25 × 25 × (max + 6⌊max/4090⌋) + 1024`), plus 24,576 bytes once per redactor. A broker credential's class is `broker.CREDENTIAL_CLASS` (2,048 bytes, about 1.3 MB), and a `Basic` child's the base64 size of `<user>:` and a credential of that class. The agent seals each `raw` secret whole under a class of its own length.
- **Where** (D6):

| Place | Needles | Covers |
|---|---|---|
| Broker, response path of every injected route | the credential as sent: the secret, or for `Basic` the derived `base64(user ":" password)` and the password | an upstream that echoes the credential back |
| Agent, before the spool | every `raw` secret it fetched; its own token | accidents in `Trusted` steps |
| `Repo` Place, in `append` | format patterns only (`redact.scrub`): `ghp_`, `ghs_`, `ghu_` with 36–255 body characters, `github_pat_` with 22–255, AWS access key ids (`AKIA`/`ASIA` + 16), PEM private-key headers with up to 8 KiB of body. The body is masked in place with `*` (its `-` bytes kept) and the prefix or header stays, so lengths and offsets do not change. The scrub runs over the stream's last `SCRUB_REACH` (8,320) committed bytes plus the new ones, and rewrites an earlier row a straddling token reaches | a known token shape from any source; needs no secret |

- **Stated limit.** A value a program transforms outside the encoder set, or interleaves with terminal escapes, is not caught. Brokering is the real protection.
- **Laws.** The redactor's own laws are Hirsel's. fank's: `broker/laws.hirsel` `no_credential_off_route` (an upstream that echoes the credential, cut anywhere across two chunks, reaches the guest as `***`), and `agent/laws.hirsel` `a_long_secret_is_hidden_whole` (oracle: TLS-5's line rule by hand).

**Terminal bytes.** Rows hold raw bytes. The log view renders SGR colour to spans on the server and drops other escapes.

### 5.5 Audited one-click shell ("Attach terminal")

Needs: PTY in `std.process` **[new]**, `Spoke` (3942), `room_client.notify` (3943), send credit (3948), ring size (3949), the TypeScript client at the `Spoke` cutover.

**Grant.** `attach(run, step, attempt, reason)` is a keyed observatory action. It requires `members[caller].permission ≥ Maintain`, the attempt `Started` with `shell_allowed`, or `Held`. In one transaction it:

1. writes `shell_leases[(run, step, attempt)] = {user, reason, granted_ms, exp_ms = now + 1,800,000, Active}`;
2. sets `attempts.taint = Shell(user, at)`, sets `promotable = false` on the attempt's artifacts, and marks the attempt so `finish` writes no cache row;
3. appends `Narrow{pack, drop: every route that is not built-in, raw, oidc}` to the `directory` queue;
4. marks every step that depends on this one (transitively) and holds an effectful atom as `Skipped(TaintedUpstream)`: signing and deploy steps do not run;
5. writes `At(exp_ms)` → `Expired`.

`revoke` sets `Revoked(by)`. Both end the lease at that commit.

**Transport.** Room `shell(run, step, attempt)`. The admission view is an ordinary read of `shell_leases`: the lease's user while `Active` and `now < exp_ms` → `Join`; the pack's Caller for that attempt while `Active` → `Spoke`; everyone else → `Denied`. When the lease row changes, the view is re-evaluated at that commit and both members are withdrawn; this is the automatic withdrawal on expiry and revoke. The agent also sees `control.shell` become `None` and kills the PTY child.

**Frames** (each ≤ 16 KiB, under the 32,768 B message cap): agent → browser `Data(bytes)`, `Exit(code)`; browser → agent `Input(bytes ≤ 4 KiB)`, `Resize(cols, rows)`, `Redraw`.

**Loss.** A Room may drop frames. The shell therefore runs inside a terminal multiplexer in the guest. On any `gap`, the browser sends `Redraw` and the agent repaints the screen from the multiplexer. A byte stream that must not lose bytes becomes screen state that can be resynchronised.

**Agent side.** `std.process` spawns the multiplexer on a PTY in the step's work directory. The agent waits on three things at once (PTY output, Room input, `control`) using `room_client.notify` into its own channel, as ratified in `room-latest-wait/DISCUSSION.md`.

**Audit.** Every PTY output byte and every input frame (tagged with direction) is appended to stream `1` through `append`. That transcript is durable and exact; the Room is only the display.

**Hold.** `on_failure: Hold(s)` keeps a failed attempt's VM for `s` seconds (≤ 3,600) in step state `Held(until)` so a maintainer can attach. It holds its active-quota slot. `At(until)` releases it.

---

## 6. Live workflow and stats observatory

The observatory is the product's centre: the only place fank reports anything. It answers four questions live: what is running and where, why is this waiting, where did the time go, and is this pipeline getting slower or flakier. Every number on it is read from committed rows, so what the page shows is what happened.

Pages are built on `hirsel.ai/html@1` and `hirsel.ai/datastar@2`; every live region is a Datastar SSE stream over a commit-bound query (§6.4). Every page has a stable URL.

**Visual design** (Sam, 2026-12-01). The UI uses the exact visual design language of the Hirsel website, ported into fank `ui/`: the palette and light/dark theme tokens of the `:root` block in `/workspace/code/hirsel-site/site/index.html` (`--ink`, `--body`, `--cream`, `--paper`, `--red`, `--mute`, `--rule`, `--rule-strong`, `--ground`, `--umber`, `--moss`, `--mono`, the easing and timing tokens) and `site/glass/glass.css`, its typography, hairline borders (`--rule`), tabular numerals for every figure, and the crisp, restrained look of hirsel.ai and pkg.hirsel.ai. fank keeps its own copy of the tokens in `ui/`; `hirsel-site` is never edited. State colours are drawn from the same palette (running `--moss`, failed `--red`, waiting `--umber`, cached and skipped `--mute`); there is no second palette.

### 6.1 Pages

| Served by | URL | Content |
|---|---|---|
| `fank-broker` | `/blob/<repo id>/<digest>` | Artifact download with a `blob/<repo id>` token `FleetDirectory` mints for the viewer: `302` to a presigned bucket `GET` that ends with the viewer's session, at most 900 s (§4.5 row 7). The broker holds the bucket's signing key, so the Directory needs none. |
| `FleetDirectory` | `/` | Fleet observatory: running and waiting runs across repositories with their waiting reasons; "waiting on a person" (`NeedsApproval`, `Undecided`, `Held`); live Boat quota gauges (day, hour, minute, active, with the `Trusted` reserve marked); enrolled-host utilisation; fleet p50/p95 and pass rate today against the last 14 days |
| | `/hosts` | Enrolled hosts: live slots, vCPU and RAM in use against capacity, utilisation over 24 h and 14 days from `slot_spans` |
| | `/stats` | Fleet aggregates: runs, pass/fail rate, p50/p95 run duration and queue wait per repository and per day, Boat starts and VM-seconds per day, cache hit share |
| | `/r/<host>/<owner>/<repo>[/…]` | `302` to `/place/<PlaceKey>/…` (slug → current epoch's `PlaceKey` from `tenants.repo.slugs`); the readable slug URL is the one people share |
| | `/repos/new`, `/settings/<repo id>/members`, `/settings/<repo id>/secrets`, `/settings/<repo id>/webhook` | Repository admin (§6.5) |
| | `/login`, `/auth/google/callback`, `/logout`, `/boat/connect`, `/auth/boat/callback`, `/boat/disconnect` | Sessions (§6.5) and the Boat link (§4.3) |
| | `POST /hooks/<repo id>` | §3.3 |
| `Repo` | `/place/<PlaceKey>/` | Runs, newest first, each with state, trigger, duration and a duration sparkline of its pipeline |
| | `…/runs/<n>` | Live DAG and waterfall (§6.2); cancel and rerun |
| | `…/runs/<n>/authority` | Base and head atoms, the diff, approve form (§2.5) |
| | `…/runs/<n>/steps/<s>` | Current attempt: state, waterfall bar, log tail, artifacts, cache hit or miss with the key, attach button |
| | `…/runs/<n>/steps/<s>/a/<k>/log?from=<offset>` | Log permalink; `&raw=1` downloads gzip |
| | `…/runs/<n>/steps/<s>/a/<k>/shell` | Terminal (M2); one vendored JavaScript terminal emulator |
| | `…/stats` | Repository aggregates: per step p50/p95 duration, queue wait p95, pass/fail and flake rates, cache hit share, step hotspots (steps ranked by total exec time and by failure share) over 1, 7 and 30 days |

### 6.2 Run view: live DAG and waterfall

**DAG.** One node per step, laid out on the server from `needs` and `inputs`, with its state, its waiting reason (the stored `Queued.reason`, §3.4) and, for a cached step, the run it was served from. Edges to a failed dependency are drawn as the cause of each `Skipped`.

**Waterfall.** One row per attempt on a shared time axis from the run's `created_ms`, split into segments read from the rows:

| Segment | From → to |
|---|---|
| plan | `runs.created_ms` → `runs.admitted_ms` (fetch, evaluation, approval wait) |
| queue | `attempts.queued_ms` → the pack's `requested_ms`, then → `creating_ms` (the slot's `Waiting` reasons, each named) |
| boot | `packs.creating_ms` → `packs.up_ms` → `attempts.started_ms` |
| exec | `attempts.started_ms` → `attempts.finished_ms` |

A cache hit is one marker with no VM segments. An attempt that was `Lost` keeps its row, ending in a lost marker, above its retry.

**Authority diff.** The run view links the authority page and shows the count of grown atoms on the plan node.

**Actions** on the run and step pages: cancel run or step, rerun failed, rerun all, approve, resolve `Undecided` (§6.6).

### 6.3 Stats and rollups

Durations are exact, computed from rows. Two kinds of tables hold them; no counter is updated in place.

| Table | Place | Maintained by | Contents |
|---|---|---|---|
| `timings` | `Repo` | the `Repo` kernel, in the transaction that ends an attempt (`finish`, `Lost`, cancel, timeout, cache hit) | one row per terminal attempt: outcome, `queue_ms`, `boot_ms`, `exec_ms`, cached, flaky |
| `step_daily` | `Repo` | a `Repo` trigger at `At(next UTC midnight)` | per step name per closed day: counts, p50/p95 exec, p95 queue, computed exactly from that day's `timings` |
| `fleet_timings` | `FleetDirectory` | the `Head` effect of a terminal run (§1.3) | one row per finished run: outcome, queue, boot and exec totals, step and cached-step counts, class |
| `fleet_daily` | `FleetDirectory` | the day close at UTC midnight; a terminal `Head` for an already closed day rewrites that day's row in its own transaction | per repository per closed day, from `fleet_timings`, `boat_starts` and `slot_spans` (spans that ended that day) |
| `slot_spans` | `FleetDirectory` | the `FleetDirectory` kernel when a slot reaches `Destroyed` | one row per VM lifetime per host (or Boat) for utilisation |

The open day is computed live from `timings` or `fleet_timings` by one range read. A **flaky** attempt is one that failed or was lost (not one that was cancelled) while a later attempt of the same `(sha, plan_digest, step)` finished `Done(0)`; the later attempt's transaction marks the earlier `timings` row, and re-rolls that row's day if it has closed. The pass marks every already-ended failed or lost attempt of its step in every run with the same `sha` and `plan_digest` (read through `by_sha`): automatic retries, rerun failed, rerun all, and a second event for the same commit. A cache hit is not a pass that ran, so it marks nothing. **Hotspots** rank step names by summed `exec_ms` and by failure share over the chosen window. **Host utilisation** is Σ(vCPU × overlap) over `slot_spans` and live slots divided by vCPU × window. **Boat quota gauges** are the four windows of §3.6, derived live from `boat_starts` and `slots`, and the last `GET /api/v1/limits` reconciliation.

**Retention.** How long rows are kept is operator policy; the unconfigured default is 35 days. The day close deletes `fleet_timings`, `slot_spans` and `Destroyed` `slots` rows of days more than 35 back, and `deliveries` received more than 14 days ago. `fleet_daily` rows stay. A terminal `Head` that arrives more than 35 days after its run's day is not counted: that day's timings may be gone, and its `fleet_daily` row stands as closed. Live windows reach back 30 days, inside what is kept.

Percentiles are nearest-rank: the smallest value with at least p % of the values at or below it, over every row of the window. Rollups are checked by the laws `rollups_match_rows` and `rollup_equals_recompute` (§3.8).

### 6.4 Live streams

Each live region is an `HttpRenderer` on a managed route **[main]** over a `query_as` view, sent as Datastar SSE patches. The first image is the whole region; later batches patch elements by stable id; `expired` ends the stream when the session does. After a reset the Runner sends the route's withdrawal event and closes; the page reconnects on any end of a stream and gets a fresh whole image.

**Subscription budget.** `place.subscription_read_bytes` is 8 MiB (`ui/serve.hirsel` `SUBSCRIPTION_READ_BYTES`): the read set, CoverSet and last value one live view holds in the publisher, at or below `publisher_bytes / (reads_max + streams_max + 1)` = 160 MiB / 17. Measured on the dev fixture (44 runs): the 2,000-line log window holds under 4 KiB whatever the log's length (a reverse range and two fetches), a run under 4 KiB, the runs list under 3 KiB; the fleet and stats views hold about 2.9 KiB per run of history (122 and 127 KiB), so about 2,800 runs stay live before stats is refused. A view over the budget is refused with a typed `503 {"refused":"subscription_read_bytes","limit":L,"actual":N}` before headers, or by a reset after headers, whose reconnect then gets the 503. The page shows the region as "Too large to keep live" with both sizes and the setting's name, and does not retry it.

| Region | Query (cover) | Patch |
|---|---|---|
| Runs list | `runs` newest 50 | one row per run |
| DAG and waterfall | `steps` span of the run + its `attempts` + `packs` | one node and one waterfall row per step |
| Log tail | `log_chunks` key span from the page's offset (§5.2) | append rows; the 2,000-line window is fixed when the stream subscribes (the offset of the line 2,000 back from the tail then); earlier lines are behind the full-range link |
| Authority panel | `plans[digest]`, `approvals[run]` | static per run, plus approval state |
| Repository stats | `step_daily` window + today's `timings` span | one row per step name |
| Fleet view | `run_heads.by_updated`, `slots`, derived quota windows | one row per run, per slot, per window |
| Hosts and utilisation | `hosts`, live `slots`, `slot_spans` window | one row per host |
| Held and shelled attempts | `shell_leases`, `steps` in `Held` | countdown, who is attached |

**Logs are offset-addressed.** A log stream is addressed by `(run, step, attempt, stream, byte offset)`; the tail, the permalink and the download read the same rows (§5.1), and a reconnect resumes from the last offset the page holds. Stream limits: 8 concurrent streams per session, 200 per `Repo` Place; beyond that `429`.

**Audited one-click shell** (M2): the attach button on a step page (§5.5).

### 6.5 Identity, members and the CLI

**Sign-in is Google OIDC** through Hirsel's `core/programs/auth`, unchanged. `FleetDirectory` holds the Google provider row (`cache_provider` with Google's discovery and JWKS, refreshed before `good_until_ms`). `/login` calls `begin_oidc` (PKCE challenge and nonce in a ceremony row) and redirects to Google. `/auth/google/callback` calls `exchange_oidc` (the code and verifier leave only as sealed segments narrowed to `tls_send(oauth2.googleapis.com)`; it returns the `id_token`), then `finish_oidc` (JWKS signature, `iss`, `aud`, nonce) to get `Identity{issuer, subject}`, reads the verified `email` claim, and starts a session with `auth.create`, principal `Subject = "google:" ‖ sub`. The session cookie is `Secure; HttpOnly; SameSite=Lax` on the one origin and carries an EdDSA scoped token (`auth.mint_scoped`, issuer `fank`, action `user`, subject the `Subject`) that every Place verifies with the public key. Caller issuer `3`.

**Permission** comes only from fank's own rows. `FleetDirectory.members` maps `(repo, Subject)` to `Read | Write | Maintain | Admin`; a repository `Admin` edits it on `/settings/<repo id>/members` (by Google email; a grant to someone who has not signed in waits in `members.pending` and becomes a `members` row at that person's first sign-in). The fleet admin who adds a repository is its first `Admin`, and a repository's last `Admin` cannot be removed or lowered. Every change is pushed to the `Repo` Place with `member` (§1.3), and each `Repo` entry and page reads `members[caller]` in its own transaction (RUNNER-SPEC rule 13). Removing someone ends their streams at the commit that deletes the mirror row. Public repositories are readable anonymously (D10); every action needs a session. An anonymous reader is `Caller(issuer: 2, subject: "anonymous")`: a managed route with grants still binds a request with no credential, so the binding admits it as that caller and every page renders read-only.

**CLI.** `fank login` opens `/login?cli=<loopback port>`; after sign-in `FleetDirectory` redirects to `http://127.0.0.1:<port>/` with a scoped token (action `cli`, 30 days), which the CLI stores in the user's config directory (at this pin a program grant names no directory outside `{cwd}` and `{fd}`, so the CLI reads the token from `FANK_TOKEN`, and the wire URL of the fleet's Front from `FANK_DIRECTORY`, `wss://host` or `ws://host:port`). Every command finds the repository by its slug with `FleetDirectory`'s `lookup` query, at the Front's `/hirsel`, and opens the repository's Place at the Front route its reach names (`cli/main`; as built that route waits on a wire route with a path, §4.2). `fank run <repo> [--ref R] [--sha S]` calls `submit` on the repository's Place (§3.3) and prints the run URL; `fank repo add|remove`, `fank members`, `fank host put` (`host_put`: a fleet admin enrols a host or replaces its row) and `fank secret set` (`secret_set`: a repository `Admin` stores a value sealed and wrapped under the KEK before it is sent) call the matching `FleetDirectory` entries; `fank logs <repo> <run> <step> [--from N]` (run numbers are per repository) follows the offset-addressed log: the `Repo` Place's `step` query answers the current attempt of the step the run's plan names, and the `log` query pages its rows from an offset (`cli/wire.hirsel`: `open`, `submit`, `locate`, `follow`).

### 6.6 Actions

Every action is a POST handled as a keyed operation (`transact_recovered`), so a double click or a retry is harmless. The key is the Runner idempotency key `<32 hex>.<position>`: each page load opens one stream (millisecond clock ‖ 64 random bits) and counts positions from 0 per action it sends, because a runner key is a stream position, not a free nonce that can be rendered into the form. `auth.check_request` (`core/programs/auth/browser.hirsel:23`) checks the origin. Each reads `members[caller]` in its own transaction.

| Action | Needs | Effect |
|---|---|---|
| Cancel run / step | `Write` | §3.4 rule 8 |
| Rerun failed / rerun all | `Write` | Rerun failed: the run has ended and settled; every failed or skipped step gets a new attempt in the same run, which reopens. Refused for a run with a shell grant (rerun it whole). Rerun all: a new run on the same `sha` and frozen plan, no fetch, keyed by an event key so a repeated request starts nothing. Both are refused in a `Supersede` group once a newer run has been admitted |
| Approve grants | `Maintain`, not the head commit's author unless `Admin` | §2.5 |
| Resolve `Undecided`: rerun or mark failed | `Maintain` | §3.4 rule 6 |
| Attach / revoke shell | `Maintain` | §5.5 |
| Set / delete secret, edit members, rotate webhook secret (on `FleetDirectory`) | `Admin` | §4.5, §6.5, §3.3 |
| Add / remove repository, connect Boat, enrol host | fleet admin (`admins`) | §3.7, §4.3 |

---

## 7. Hirsel changes: dispatch table

Routing per `orchestrator.md` (2026-11-30): harder work on `claudeAgent/claude-fable-5-2` effort medium; scoped work and UI on `claudeAgent/claude-opus-5-5` effort medium.

### 7.1 (A) In flight

| Lane | Orchestrator | State | What fank needs from it | Blocks |
|---|---|---|---|---|
| 3947 client-settle-session | S&R | running | `runner.session(tx)`, `on_disconnect`; it gates 3953 | M1 |
| 3953 client-claimed-work | S&R | queued behind 3947 | Claim, lease, fenced completion, **plus addenda §3.5 (a)–(e)** | M1 |
| 3818 launcher-pack-host | S&R | running (slice 3) | Pooled `Repo` Places | density only |
| 3942 Spoke grant | S&R | running | Agent as `Spoke` | M2 shell |
| 3943 `room_client.notify` | S&R | running | Agent waits on PTY, Room and control | M2 shell |
| 3948 send credit | S&R | running | Back-pressure in the shell Room | M2 shell |
| 3949 `place.room_ring_bytes` | S&R | running | Ring above 64 KiB | M2 shell |
| 3954 sub-changed-wait | S&R | running | Agent waiting on `control` | M1 (useful) |
| 3886 / 3816 parked density | S&R | running | Dormant `Repo` Place size | polish |
| 9012 front-place-route | Runtime | running; slice 1 `2fa463b5` rebuilding to push, slice 2 local | `/place/<key>/hirsel*` on one origin | M1 |
| One-path start slice 5 | Runtime | queued behind slices 3–4 and 3818's executor selection | Executor selection sends `Exec`-granted recipes to a dedicated process, in the branch for `Secret` and `Foreign`; the serving half of `place-exec-grant` (§7.4) | polish |
| One-path start slices 3–4 | Runtime | queued behind 9008 | Hosted Places serve their Front; without it 9012's routes are not reachable in production | M1 |
| 9016 fleet deploy, invite, join | Runtime | running | Control plane on more than one host | polish |
| 6236 runtime-only launcher | Compiler | landed `5fa90e91` on `origin/main` | The agent's launcher | — |
| 6240 audit witness and authority diff | Compiler | running | Code-level authority diff | polish |
| 6249 package minimum base | Compiler | running | Publishing against a launcher-bearing release | M1 |
| 6246 `std.flate` L1 throughput | Compiler | running | gzip cost for archives and log download | polish |
| 6248 `std.time` ticker, `try_join` | Compiler | running | Agent renew timer | M1 (useful) |
| 4139 `hirsel.ai/html@1` | Network | pushed `36b9967`, unpublished | Observatory HTML | M1 |
| datastar cutover onto `html@1` | Network | queued behind 4139's publication | Observatory SSE patches (`datastar@2`) | M1 |
| 4088 `hirsel-lang/archive` | Network | on the v0.4.2-pre sweep, no tag | tar for artifacts | M1 |
| 5133 scope rebind (`html`) | Verification | running | `html@1` publication | M1 |
| v0.4.4-pre (first release with a launcher) | Verification | queued | Toolchain fank pins; needs 6236 | M1 |
| `setup-hirsel` v1 | Verification | queued | External canary | polish |

### 7.2 (B) New lanes to launch now

**Store & Runner**

| Lane | Tag | Model | Scope | General because |
|---|---|---|---|---|
| `place-create` (Place classes, S1–S3) | **M1-blocker** | Fable | Per `programmatic-place-design/DESIGN.md`: a `Places` entry grant bound to an approved Place class; `places.ensure(p, key, seed)` registers a child in one catalog commit (`Created`/`Exists`, refusals `Full`, `Conflict`, `Gone`, `Unavailable`); derived HMAC `PlaceKey`; `places.remove` with a final `Gone`; `places.list`; library `tenants@1`. Laws L1–L8 of that design. | Any product with one Place per tenant, account or document needs it; today only an operator's `hirsel deploy --create` exists. |
| 3953 addenda (a)–(e) | **M1-blocker** | (in 3953, Fable) | Not a separate lane: add renewal by Caller, runtime queue keys, `max_attempts` with a release entry, cancel to the claimant, and the Place-as-claimant law to 3953's design note before it launches. | Long claims and per-key queues are what 8040's account workflow needs as well. |

**Packing, Runtime & Fleet**

| Lane | Tag | Model | Scope | General because |
|---|---|---|---|---|
| `front-app-route` | **M1-blocker** | Fable | Extend 9012's route table: any path under `/place/<key>/` that is not `/hirsel*` reaches that registrant's `bind_app` HTTP routes (plain, SSE, keyed operations), prefix stripped, same typed refusals (`404 place_unknown`, `503 place_stopped`). Case in 9012's route-event law. | Every multi-Place application on one origin; 9012 covers only the wire path. |
| Place classes host and Front (R1–R5) | **M1-blocker** | Fable | Class table and index, `PlaceKey` derivation, Front routing of class children by host lookup with cold wake and `404` for gone (`programmatic-place-design/DESIGN.md` §5). | Same as above. |
| Promote one-path start slices 3–4 | **M1-blocker** | Fable | Already queued; raise its priority, since 9012 is unreachable in production without it. | — |

**Compiler, Stdlib & DX**

| Lane | Tag | Model | Scope | General because |
|---|---|---|---|---|
| `compile-evaluate` | **M0-blocker** | Sol | `compiler.evaluate` and its first in-tree caller, slices 0–3 and 5 of `compile-module-design/DESIGN.md`: a plan evaluator under `core/programs/` that evaluates `fn(Event) -> Plan` from a shared types package, with `hirsel prepare-closure` documented for an out-of-tree package. Laws in that design's acceptance table. | Any program that wants the value of guest source once (computed settings, policy verdicts); replaces `guest-compile-first-user`. |
| `std-process-pty` | **M2-Shell** | Fable | A pseudo-terminal variant of EXEC-3's `Stdio`: open a PTY pair, give the child the slave as controlling terminal on fds 0–2, expose the master as a byte stream and a resize call; new host operations. | Any terminal host, remote shell or TUI test harness; Fleet already records the ask (STD-PROCESS-SPAWN). |
| `place-exec-grant` | polish | Opus | Delete the `with_place` refusal (`native_entry.rs:392–399`) and its assertion (`startup_native.rs:277`); correct `exec.md:72–74`; details and bug law in §7.4. The serving half is Runtime's one-path slice 5. | Sam, 2026-11-30: Hirsel gives the building blocks. Isolation is the dedicated process plus the operator's explicit grant, the rule `Secret` and `Foreign` already follow. |
| `exec-process-group` | polish | Fable | Start an `Exec` child in its own process group and signal the group. | A reused worker (`Host(label)`) otherwise leaves orphans. |

`place-exec-grant` replaces the earlier idea of a spec-only fix: the specs that allow `Exec` on a Place were right and the code was wrong.

Not opened: a PKCS#1 key reader (converted once at provisioning); KVM, TAP or netlink providers in `core/core/host.hirsel` (a large privileged surface for one product; that is `fank-fcd`).

**Network & Libraries**

| Lane | Tag | Model | Scope | General because |
|---|---|---|---|---|
| Publish `html@1`; datastar cutover and publish | **M1-blocker** | Opus | Already queued; run as soon as 5133 lands. | — |
| Tag and publish `hirsel-lang/archive` | **M1-blocker** | Opus | Release tag, publication, publish-subject request to Verification. | tar and zip for any program. |
| TypeScript and Hirsel client at the `Spoke` cutover | **M2-Shell** | Opus | Network slices 1–3 of `room-grants-spec/DESIGN.md`. | Every Room user. |
| zstd streaming encoder | polish | Fable | Encoder with the `Step` shape 4134 gave the decoder. | Caches and archives. |

New packages are built by fank lanes inside the fank workspace, not by Hirsel lanes: `hirsel.ai/fank_plan`, `hirsel.ai/boat`, `hirsel.ai/redact`, and (M2) a VT parser.

**Verification & Host**

| Lane | Tag | Model | Scope | General because |
|---|---|---|---|---|
| Scope rebind for fank | **M1-blocker** | Opus | Publish subjects for `hirsel-lang/fank` (`fank_plan`, `boat`, `redact`) and `archive`'s tag, as 5133 does for `html`. | Publication rule. |
| v0.4.4-pre with both launchers | **M1-blocker** | Opus | Already queued; must include 6236's runtime-only launcher asset. | — |
| `hirsel-runner-base` with the agent | **M1-blocker** | Opus | Rebuild the Boat snapshot from fank's guest image recipe per fank release; record its digest. | Host operation. |
| KVM host | **M2-Firecracker** | Opus | One Enrolled Host with `/dev/kvm`, pinned Firecracker and jailer binaries, the `fank` group and directories of §4.4. | Host operation. |
| Room evidence at shell rates | **M2-Shell** | Opus | One row in 3949's table: one `Spoke`, one `Join`, 50 `Watch`, 1 MiB/s. | Room capacity claim. |
| Registry trust for fank's OIDC issuer | polish (M3) | Fable | `scope-rebind` so the registry accepts workload subjects `["oidc", issuer, id, workflow_ref]` (`docs/spec/registry.md:34`) from fank. | Any CI issuer. |

### 7.3 Order of dispatch

Now, in parallel: `place-create` (both sides), 3953 addenda into the design note, `front-app-route`, `compile-evaluate`, `archive` release, scope rebind, v0.4.4-pre (6236 is on main). `place-exec-grant` blocks nothing in fank and launches whenever Compiler has a slot. When 3942 lands: `std-process-pty` and the client cutover.

### 7.4 `Exec` on a served Place (`place-exec-grant`)

Ruling (Sam, 2026-11-30): Hirsel gives the building blocks and does not ban `Exec` on Places. A served Place may take `Exec` when the operator passes `--grant 'Exec=FILE NAME'`, and it then runs in its own dedicated OS process, never packed with sibling Places, as with `Secret` and `Foreign`.

State on `origin/main` at `7a003371`:

| Where | Says | Verdict |
|---|---|---|
| `docs/spec/launch.md:2344` | "A Place runs in a dedicated OS process if it reaches Foreign or Exec" | right |
| `docs/spec/launch.md:554–559` | a recipe granting `Exec=FILE NAME` is deployed only when the request passes that grant; preview, prepare and serving each check the digest | right; says "the place's working directory" where `exec.md:80` says "the launch's working directory" |
| `docs/spec/exec.md:78–79`, `:102–105` | `hirsel deploy` takes `--grant 'Exec=…'` and refuses an `Exec` binding without the same string | right |
| `docs/spec/exec.md:72–74` | "A native entry that reaches the toolchain Runner is a Place and cannot take an `Exec` parameter, including when assembled from a release recipe." | wrong; contradicts the lines above in the same file |
| `crates/hirsel-core-driver/src/native_entry.rs:392–399` (`with_place`) | refuses with "served Place cannot take Exec parameter" | wrong |
| `crates/hirsel-core-driver/src/startup_native.rs:277` | asserts that refusal text | deleted with the refusal |

The change, in one lane (Compiler; `/wholehog`: the refusal and its assertion are deleted, nothing is put behind a flag):

1. Delete the refusal in `with_place` and the assertion at `startup_native.rs:277`.
2. Replace `exec.md:72–74` with: a native entry that reaches the toolchain Runner is a Place; it takes an `Exec` parameter only under the operator's explicit `Exec=FILE NAME` grant and then runs in a dedicated OS process.
3. Make `launch.md:554–559` say "the launch's working directory", and name `Foreign` and `Exec` beside the secret-bearing capabilities in `packing.md:20–23`, so all three specs give one list.
4. Serving side, already queued in Runtime as one-path slice 5: executor selection sends an `Exec`-granted recipe to a dedicated process. The pack host's PACK-7 mask already refuses `exec` rows, and a module that reaches an `exec` row is already `Unsupported` (`packing.md:234`), so nothing can pack such a Place by accident.

Bug law, as cases in the harness that already covers FFI-4's deploy rule for `Foreign=D` (no new file): a Place recipe with an `Exec` binding (a) is refused before admission when the request lacks the same `Exec=FILE NAME` string, (b) with it, serves from its own process and a spawn outside the policy is refused, (c) is never placed in a pack host. Oracle: `exec.md` and PACK-7. The bug it catches is an `Exec`-granted Place sharing a process with another owner's Place.

fank does not use this (D11).

---

## 8. New repository blueprint and phased build plan

### 8.1 Layout of `hirsel-lang/fank`

One Hirsel workspace (`hirsel.hcfg` lists every member) plus one Rust crate.

```
fank/
  HIRSEL-PIN  hirsel.hcfg  hirsel.lock
  iface/               hirsel.ai/fank/iface: wire types Forge, ForgeEvent, Effect, SlotEvent, PackRef, StepRef, StepSpec, BrokerPolicy
  plan/                hirsel.ai/fank_plan@1 (published): Event, Plan, Step, Glob, builders (no grants)
  pipeline/            hirsel.ai/fank/pipeline@1: the head package a pipeline is evaluated in (depends on fank_plan alone)
  kernel/repo/         pure Repo kernel: tables, transitions, effects, packing, cache keys, timings and step_daily
  kernel/directory/    pure Directory kernel: slots, quota windows, host capacity, catalog, members, fleet rollups
  token/               fank tokens: mint with FleetDirectory's Ed25519 key, verify with its public half (§1.3)
  places/repo/         the Repo Place's interface: entries over the Repo kernel, 3953 queues, triggers; what a client binds (§1.3, §3.5, §4.2)
  places/repo/serving/ the Repo Place's serving side: its start, wire bind and pipeline evaluation, the only part that holds `Compiler` (§1.3, §2.2)
  places/repo/serve/   the Repo Place program: a class child started from its `places.Seed` (§1.1)
  places/directory/    the FleetDirectory Place: wire bind, entries over the Directory kernel, the `work` queue (§1.3, §3.7)
  places/directory/work/  the Directory's worker: claims `work` and each Repo Place's `directory` queue, and its outside: tenancy, git reads, pack tokens, offers and the Boat driver (§1.3, §4.1, §4.3)
  places/directory/serve/ the FleetDirectory program: the Place and its worker in one process, and the signing key (§1.3)
  evaluator/           Stop, validate, authority, admit, diff (pure); corpus/ runs pipelines/ through the Repo Place's evaluation
  logs/                offset-addressed log table: append, resume read, cap, retention (§5.1)
  redact/              hirsel.ai/redact@1 (published): format-pattern log scrubber
  boat/                hirsel.ai/boat@1 (published): Fleet's harbour/boat_api lifted, plus the F1 fields
  gitread/             git smart-HTTP v2 fetch, pack parse, tree diff (D13)
  broker/              fank-broker (native entry)
  webhook/             HMAC intake, delivery-id keys, push and PR body parse (§3.3)
  cli/                 fank CLI: login, run, logs, repo, members, secret
  ui/                  observatory views on html@1 + datastar@2, Hirsel-site tokens; the one vendored terminal script
  agent/               fank-agent (native entry, Exec), static image under the runtime-only launcher
  fcd/                 Rust crate: fank-fcd (own Cargo.toml; not a workspace member)
  laws/                sim.hirsel and the models
  laws/wire/           laws over loopback wire sessions: the Repo Place with the agent's link and the CLI as callers, and FleetDirectory's Place with its worker
  .github/workflows/laws.yml   bootstrap CI until fank runs itself (§8.5)
```

Added by later lanes, each in the change that first needs it: `hostd/`, `images/`, `deploy/`, `.fank/pipeline.hirsel`.

Reusable packages:

| Package | Where | Contents | Second user |
|---|---|---|---|
| `hirsel.ai/fank_plan` | `fank/plan` | The pipeline SDK | every repository with a pipeline |
| `hirsel.ai/boat` | `fank/boat` | Fleet's `harbour/boat_api` lifted: OAuth, create with idempotency, find by label, delete with confirmation, deletion operations, limits; plus the F1 fields | Fleet |
| `hirsel.ai/redact` | `fank/redact` | Format-pattern scrubber for known token shapes | any log pipeline |
| `hirsel.ai/archive` | `hirsel-lang/archive` | exists; its release and publication are a Network lane | — |

Publishing `fank_plan`, `boat` and `redact` under `hirsel.ai/` needs publish subjects for `hirsel-lang/fank` from Verification (§7.2).

### 8.2 Law suites

| Harness | Laws | Where |
|---|---|---|
| `laws/sim.hirsel` | the laws of §3.8 | fank |
| `evaluator/laws.hirsel` | `admission_is_monotone` (adding an atom never turns `NeedsApproval` into `Admitted`, and a `Member` plan grown by one atom needs approval for that atom); `untrusted_ceiling` (no `Untrusted` admission contains an atom outside the ceiling, over generated plans; oracle: the plan's fields); `needs_form_a_dag` | fank |
| `evaluator/refused.sh` over `evaluator/pipelines/`, run by `evaluator/corpus` through the `Repo` Place's evaluation | `forge_never_reaches_a_pipeline` (a pipeline that reads event text or turns the name of one into a `String` is a checker diagnostic under the named rule, and the encoded `Event` holds none of the corpus event's texts, before or after the host answers; oracle: the data shape of §2.3). `declared_patterns_are_answered_by_the_host` (the accepted controls have exactly the steps their patterns select for the corpus event; oracle: by hand from that event). `an_over_limit_pipeline_is_stopped` (a pipeline that loops, over-allocates or fails ends with the canonical stop of §2.2 step 3 and no plan). | fank |
| `logs/laws.hirsel` | `log_is_exact_prefix` at the table level, over arbitrary resend, overlap and gap sequences (oracle: the model byte string) | fank |
| `broker/laws.hirsel` | `no_credential_off_route` (over generated requests and policies, an upstream model receives the credential only when host, method and path match, and an echoed credential reaches the guest as `***` however the body is cut; oracle: the policy evaluated by a separate naive matcher, and the credential's spelling built by hand); `connect_refuses_private` (including the bucket's own `host:port`); `cas_urls_end_with_their_authority_and_quota_bounds_writes` (oracle: the URL's own `X-Amz-Date` and `X-Amz-Expires` against the lease end) | fank |
| `agent/laws.hirsel` `a_long_secret_is_hidden_whole` | §5.4 | fank |
| `webhook/laws.hirsel` | `bad_signature_writes_nothing`; signature cases against GitHub's and Gitea's published HMAC examples | fank |
| `gitread/laws.hirsel` | pack parse and tree diff against packs and diffs produced by `git` itself (recorded fixtures; oracle: `git diff-tree` output recorded beside them) | fank |
| `boat/laws.hirsel` | request bodies and deletion receipts against the F1 captures | fank |
| `places/directory/serve/laws.hirsel` | `a_later_start_signs_with_the_first_key` (a token signed at the first start verifies under the key a later start publishes, and a key file that does not open under the key-encryption key refuses the start and is not replaced; oracle: Ed25519 verification under the published key) | fank |
| `fcd` (Rust tests) | `destroy_then_create_is_gone`; `failed_create_leaves_nothing` (fault injected at each of the five steps; oracle: listing TAPs, tables, cgroups and the jail directory) | fank |

No test per function, no snapshot of rendered HTML, no re-pinned counts.

### 8.3 fank lanes (one orchestrator, Fank)

| Lane | Milestone | Model | Scope | Depends on |
|---|---|---|---|---|
| 10000 scaffold, `iface`, spec | M0 | Opus | This spec's 2026-12-01 rulings; repository, pins, workspace with every first-wave member, wire types, bootstrap CI | — |
| 10001 Repo kernel + sim laws | M0 | Fable | §3.2–3.6 Repo side, `timings`, `step_daily`, the Repo laws of §3.8, F5 | 10000 |
| 10002 Directory kernel + quota ledger + stats rollups + sim laws | M0 | Fable | Slots, quota windows, capacity, catalog, members, `slot_spans`, `fleet_timings`, `fleet_daily`, the Directory laws of §3.8 | 10000 |
| 10003 `redact` + offset-addressed log table + laws | M0 | Fable | §5.1, §5.4 | 10000 |
| 10004 pipeline model, frozen `Plan`, authority diff (evaluator) + laws | M0 | Fable | `plan/` SDK, §2 | 10000; `compile-evaluate` (§7.2) |
| 10005 `boat` client + F1 + laws | M0 | Opus | Lift `harbour/boat_api` from Fleet (`/tmp/ref-fleet`), F1 | 10000 |
| 10006 egress broker + HMAC webhook intake + CLI `fank run` | M0 → M1 | Fable | §4.5, §3.3, §6.5 CLI, `gitread` (D13), F2, F7 | 10000 |
| 10007 observatory UI | M1 | Opus | §6 on html@1 + datastar@2 with the Hirsel-site tokens | 10000; `html@1`, datastar@2, `front-app-route` for production routing |
| 10008 static guest agent | M0 → M1 | Fable | §4.1–4.2; first against a local `Repo` Place and `Host(label)` | 10001; 3953 design note; 6236 (main) |
| 10009 Rust Firecracker daemon + contract laws | M2 | Opus | §4.4 `fank-fcd` contract and its Rust tests | 10000; KVM host for the live run |
| 10010 Places wiring | M1 | Fable | Entries, triggers, queues, creation, sessions, F3, F4 | 10001, 10002; 3953; `place-create` |
| 10011 Boat driver | M1 | Opus | §4.3 | 10002, 10005 |
| 10012 hostd + guest image | M2 | Fable | §4.4 | 10009 |
| 10013 shell | M2 | Fable | §5.5 | `std-process-pty`, 3942, 3943, 3948, 3949, client cutover |
| 10014 Hirsel pipeline + CI cutover | M3 | Fable | §8.5 | M1 or M2 |
| 10015 OIDC issuer, provenance | M3 | Fable | Issuer keys, `/oidc/token`, SLSA statement from the run's rows | registry trust lane |

### 8.4 Milestones

| Milestone | Exit: this is true and shown | Platform lanes it needs |
|---|---|---|
| **M0** kernel and parts | All §8.2 laws are green. An agent started by hand with `Host(label)` against two locally deployed Places runs a three-step plan from a recorded signed `push` delivery, with logs committed and resumed exactly. F1–F7 answered. | none beyond main |
| **M1** Boat end to end, watched live | A push to `hirsel-lang/fank` reaches `/hooks/<id>` as a signed webhook and runs on Boat VMs through the deployed origin: webhook → `Fetch` over smart-HTTP → plan → packs → broker-only egress → live DAG, waterfall and log tail in the observatory → final state and stats rows. A same-repository pull request whose plan grows authority waits on the authority page until a maintainer approves. Force-push supersedes. A killed VM yields `Lost` and a retried `pure` step. Quota windows hold under a 30-run burst, visible on the gauges. Google sign-in and `fank run` work. | 3947 → 3953 with addenda, 6236, v0.4.4-pre, 9012, one-path slices 3–4, `front-app-route`, `place-create`, `html@1` + datastar@2, `archive`, scope rebind, runner-base snapshot |
| **M2** Firecracker and live shell | The same push runs on a KVM host with `Firecracker(cpu, mem)`: cold boot under 5 s to first `claim`; the egress counter shows zero packets outside the two allowed addresses; destroy is confirmed and a re-create of the id is `410`. A maintainer attaches a terminal to a `Held` attempt; the transcript is in stream `1`; the attempt is tainted and its dependent publish step is skipped; the lease expires and both members are withdrawn. | KVM host, `std-process-pty`, 3942, 3943, 3948, 3949, client cutover |
| **M3** dogfood | Hirsel's Linux CI is required on fank and `linux-ci.yml` is deleted (§8.5). Then releases: `release-validate`, `release` with OIDC to the registry and provenance. | registry trust lane |

### 8.5 Moving Hirsel's Linux CI

Today (`.github/workflows/linux-ci.yml`): jobs `core` (45 min), `cargo` (30), `proofs` (15) on pull request, schedule and manual; concurrency per ref with cancel-in-progress.

1. **Pipeline.** `.fank/pipeline.hirsel` in the Hirsel repository: three steps `core`, `cargo`, `proofs`, each `Boat(default)` at first, image = the runner-base digest, `timeout_s` 2700/1800/900, group `Supersede` on `pr/<n>`, egress = built-in routes plus the Kiln read-only route, no secrets. All three are `pure`, so each is retried on `Lost` and each is cacheable with `cache.inputs` naming its source roots.
2. **Budget.** Three starts per push gives 66 pushes a day inside 200 starts, before nightly work. Two measures make room: the step cache (an unchanged `proofs` or `cargo` input set starts no VM), and the packer, which puts `proofs` and `cargo` in one pack when their summed timeout fits. Expected: 1–2 starts per push. After M2 the default driver for `Trusted` and `Member` runs becomes `Firecracker` on the KVM host, and Boat is the overflow chosen by the fail-fast probe.
3. **Shadow.** Add the Hirsel repository to fank (`fank repo add`) and its signed webhook. fank runs every push and pull request and is not required; `linux-ci.yml` stays required. This is measurement, not a compatibility path: nothing reads both.
4. **Gate.** 100 consecutive pull-request runs where each fank step's verdict equals the matching Actions job's verdict, with p50 push-to-verdict no worse than Actions and zero `Ambiguous` or `Blocked` slots, read off the observatory's stats. Disagreements are triaged as fank bugs or flaky tests and reset the count.
5. **Cutover, one change.** `linux-ci.yml` is deleted and fank's verdict on `main` becomes the merge rule (lanes land on `main` only when the fank run of their commit is green, read with `fank run --wait`). No workflow is kept disabled.
6. **Next, in order:** `core-twins`, `rust-advisories`, `tree-sitter`; nightly VOPR and perf (replacing `tools/boat-dispatch`); `darwin-antirot`; `release-validate` and `release` (M3, `Serialize` group, brokered registry credential then OIDC); `mac-ci` last, on `Host(label)` on an enrolled Mac.
7. **Kept outside fank:** one small scheduled GitHub Actions workflow that installs the latest release and runs a smoke test, so a fank outage cannot hide a broken release.

Bootstrapping: fank is built by a pinned Hirsel toolchain (`HIRSEL-PIN`), and fank's own pipeline runs on the previous fank release. Until M1, `.github/workflows/laws.yml` in fank runs its laws.

**Measures recorded from M1 on**, all from observatory rows: push to first log byte; queue wait p50 and p95 by reason; boot to first `claim`; starts per run; share of steps served from cache; bucket requests per attempt-minute.

---

## 9. Calls left for Sam

Only what is irreversible, outward-facing, or changes one of his own rules. Each names the `/wholehog` option. Ruled 2026-12-01 and folded into the text: the name (`hirsel-lang/fank`), no forge App (D12), brokered-only secrets on Boat guests (§2.4, §4.5), unattended Boat creates inside the ledger (§3.6), anonymous read of public repositories (D10).

| # | Call | `/wholehog` option | Recommendation |
|---|---|---|---|
| 1 | The public origin `ci.hirsel.ai` and the Google OAuth client for it | One origin, one identity provider | Yes. Needed before M1's exit; M0 uses recorded deliveries and a loopback origin. |
| 2 | Which machine is the KVM host for M2 | — | A bare-metal box with `/dev/kvm`; a VPS without nested virtualisation cannot serve. Needed at M2 start. |
