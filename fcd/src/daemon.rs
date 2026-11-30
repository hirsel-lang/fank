//! The daemon's contract (docs/SPEC.md §4.4), written once against [`Host`].
//!
//! Create is five steps, all or nothing: a failure at step k undoes step k (which
//! may be partial) and every step before it, and leaves no tombstone. Destroy is
//! confirmed: `200` only once the cgroup, TAP, table, jail and record are gone and
//! the tombstone is durable. A record exists only for a VM whose five steps all
//! succeeded; anything on the host that no record owns is debris of an interrupted
//! create or destroy, and [`Fcd::reconcile`] removes it.

use std::collections::{BTreeMap, BTreeSet};
use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::host::{Egress, Host, HostError, ImageKind, Ingest, JailPlan, NetPlan, VmPlan};

/// Guests live in 172.20.<slot>.0/30: gateway .1, guest .2, TAP `fk<slot>`.
const SLOTS: u16 = 256;
const MAX_EGRESS: usize = 16;
const MAX_VCPUS: u32 = 32;
const MIN_MEM_MIB: u64 = 128;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateRequest {
    pub kernel: String,
    pub rootfs: String,
    pub vcpus: u32,
    pub mem_mib: u64,
    pub scratch_mib: u64,
    pub egress: Vec<Egress>,
    pub deadline_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    request: CreateRequest,
    slot: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct ImageRequest {
    sha256: String,
    kind: String,
    file: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: Value,
}

impl Reply {
    fn ok(status: u16, body: Value) -> Self {
        Self { status, body }
    }
    fn err(status: u16, code: &str, detail: impl std::fmt::Display) -> Self {
        Self {
            status,
            body: json!({"error": code, "detail": detail.to_string()}),
        }
    }
}

pub struct Fcd<H: Host> {
    host: H,
    vms: BTreeMap<String, Record>,
    /// Ids whose teardown started and has not been confirmed.
    destroying: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Images = 1,
    Jail = 2,
    Network = 3,
    Start = 4,
    Arm = 5,
}

impl<H: Host> Fcd<H> {
    /// Load the records, then destroy every VM past its deadline and remove debris.
    pub fn open(host: H) -> Result<Self, HostError> {
        let mut vms = BTreeMap::new();
        for (id, bytes) in host.list_records()? {
            let record: Record = serde_json::from_slice(&bytes)
                .map_err(|e| HostError::new(format!("record {id}"), e))?;
            vms.insert(id, record);
        }
        let mut fcd = Self {
            host,
            vms,
            destroying: BTreeSet::new(),
        };
        fcd.reconcile();
        Ok(fcd)
    }

    #[cfg(test)]
    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    #[cfg(test)]
    pub fn into_host(self) -> H {
        self.host
    }

    /// Destroy expired and half-destroyed VMs; remove resources no record owns.
    /// Runs at start. While serving, [`Fcd::reap`] runs every second and
    /// [`Fcd::sweep`] every minute. Failures are logged and retried next time.
    pub fn reconcile(&mut self) {
        self.reap();
        if let Err(e) = self.sweep() {
            eprintln!("fank-fcd: sweep: {e}");
        }
    }

    pub fn reap(&mut self) {
        let now = self.host.now_unix_ms();
        let due: Vec<String> = self
            .vms
            .iter()
            .filter(|(id, r)| {
                r.request.deadline_unix_ms <= now
                    || self.destroying.contains(*id)
                    || self.host.has_tombstone(id).unwrap_or(false)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in due {
            if let Err(e) = self.destroy(&id) {
                eprintln!("fank-fcd: reap {id}: {e}");
            }
        }
    }

    pub fn sweep(&mut self) -> Result<(), HostError> {
        let mut ids = BTreeSet::new();
        ids.extend(self.host.list_cgroups()?);
        ids.extend(self.host.list_tables()?);
        ids.extend(self.host.list_jails()?);
        for id in ids.iter().filter(|id| !self.vms.contains_key(*id)) {
            self.host.kill_vm(id)?;
            self.host.remove_table(id)?;
            self.host.remove_jail(id)?;
        }
        let owned: BTreeSet<String> = self.vms.values().map(|r| tap_name(r.slot)).collect();
        for tap in self.host.list_taps()? {
            if !owned.contains(&tap) {
                self.host.remove_tap(&tap)?;
            }
        }
        Ok(())
    }

    pub fn info(&self) -> Reply {
        let i = self.host.info();
        Reply::ok(
            200,
            json!({"api": 1, "vcpus": i.vcpus, "mem_mib": i.mem_mib,
                   "firecracker": i.firecracker, "kvm": i.kvm}),
        )
    }

    pub fn add_image(&mut self, body: &[u8]) -> Reply {
        let req: ImageRequest = match serde_json::from_slice(body) {
            Ok(r) => r,
            Err(e) => return Reply::err(400, "bad_request", e),
        };
        let kind = match req.kind.as_str() {
            "kernel" => ImageKind::Kernel,
            "rootfs" => ImageKind::Rootfs,
            _ => return Reply::err(400, "bad_request", "kind is kernel or rootfs"),
        };
        if !is_sha256(&req.sha256) {
            return Reply::err(400, "bad_request", "sha256 is 64 lowercase hex digits");
        }
        if !is_plain_name(&req.file) {
            return Reply::err(
                400,
                "bad_request",
                "file is a plain name in the incoming directory",
            );
        }
        match self.host.ingest_image(kind, &req.file, &req.sha256) {
            Ok(Ingest::Stored { bytes }) => {
                Reply::ok(201, json!({"sha256": req.sha256, "bytes": bytes}))
            }
            Ok(Ingest::Present { bytes }) => {
                Reply::ok(200, json!({"sha256": req.sha256, "bytes": bytes}))
            }
            Ok(Ingest::NoSuchFile) => Reply::err(404, "no_such_file", &req.file),
            Ok(Ingest::DigestMismatch) => Reply::err(422, "digest_mismatch", &req.sha256),
            Err(e) => Reply::err(500, "image_store", e),
        }
    }

    pub fn get_vm(&self, id: &str) -> Reply {
        match self.host.has_tombstone(id) {
            Ok(true) => return Reply::err(410, "gone", id),
            Ok(false) => {}
            Err(e) => return Reply::err(500, "tombstone", e),
        }
        match self.vms.get(id) {
            Some(r) => Reply::ok(200, self.document(id, r)),
            None => Reply::err(404, "unknown", id),
        }
    }

    pub fn list_vms(&self) -> Reply {
        let vms: Vec<Value> = self
            .vms
            .iter()
            .map(|(id, r)| self.document(id, r))
            .collect();
        Reply::ok(200, json!({ "vms": vms }))
    }

    pub fn put_vm(&mut self, id: &str, body: &[u8]) -> Reply {
        let req: CreateRequest = match serde_json::from_slice(body) {
            Ok(r) => r,
            Err(e) => return Reply::err(400, "bad_request", e),
        };
        if let Err(detail) = validate(&req) {
            return Reply::err(400, "bad_request", detail);
        }
        match self.host.has_tombstone(id) {
            Ok(true) => return Reply::err(410, "gone", id),
            Ok(false) => {}
            Err(e) => return Reply::err(500, "tombstone", e),
        }
        if let Some(existing) = self.vms.get(id) {
            return if existing.request == req {
                Reply::ok(200, self.document(id, existing))
            } else {
                Reply::err(409, "conflict", "id exists with a different body")
            };
        }
        let Some(slot) = self.free_slot() else {
            return Reply::err(507, "no_capacity", "no free network slot");
        };
        let info = self.host.info();
        let (vcpus, mem) = self.vms.values().fold((0u64, 0u64), |(c, m), r| {
            (c + u64::from(r.request.vcpus), m + r.request.mem_mib)
        });
        if vcpus + u64::from(req.vcpus) > u64::from(info.vcpus) || mem + req.mem_mib > info.mem_mib
        {
            return Reply::err(507, "no_capacity", "vcpus or memory exhausted");
        }
        let record = Record { request: req, slot };
        match self.create(id, &record) {
            Ok(()) => {
                let doc = self.document(id, &record);
                self.vms.insert(id.to_owned(), record);
                Reply::ok(201, doc)
            }
            Err((Step::Images, None)) => Reply::err(
                422,
                "unknown_image",
                "kernel or rootfs not in the image store",
            ),
            Err((step, Some(e))) => {
                Reply::err(500, "create_failed", format!("step {}: {e}", step as u8))
            }
            Err((step, None)) => Reply::err(500, "create_failed", format!("step {}", step as u8)),
        }
    }

    /// Steps 1–5. On failure every step up to and including the failed one is undone.
    fn create(&mut self, id: &str, record: &Record) -> Result<(), (Step, Option<HostError>)> {
        let req = &record.request;
        for sha in [&req.kernel, &req.rootfs] {
            match self.host.image_present(sha) {
                Ok(true) => {}
                Ok(false) => return Err((Step::Images, None)),
                Err(e) => return Err((Step::Images, Some(e))),
            }
        }
        let bytes = serde_json::to_vec(record).expect("a record serializes");
        let jail = JailPlan {
            kernel: req.kernel.clone(),
            rootfs: req.rootfs.clone(),
            scratch_mib: req.scratch_mib,
        };
        let net = net_plan(record);
        let vm = VmPlan {
            vcpus: req.vcpus,
            mem_mib: req.mem_mib,
        };
        let steps = [Step::Jail, Step::Network, Step::Start, Step::Arm];
        for (n, step) in steps.into_iter().enumerate() {
            let done = match step {
                Step::Jail => self.host.create_jail(id, &jail),
                Step::Network => self.host.create_network(id, &net),
                Step::Start => self.host.start_vm(id, &vm),
                Step::Arm => self.host.write_record(id, &bytes),
                Step::Images => unreachable!(),
            };
            if let Err(e) = done {
                for undo in steps[..=n].iter().rev() {
                    let undone = match undo {
                        Step::Arm => self.host.remove_record(id),
                        Step::Start => self.host.kill_vm(id),
                        Step::Network => self
                            .host
                            .remove_table(id)
                            .and_then(|()| self.host.remove_tap(&net.tap)),
                        Step::Jail => self.host.remove_jail(id),
                        Step::Images => Ok(()),
                    };
                    if let Err(u) = undone {
                        // Left for the periodic sweep, which owns no record for it.
                        eprintln!("fank-fcd: undo of step {} for {id}: {u}", *undo as u8);
                    }
                }
                return Err((step, Some(e)));
            }
        }
        Ok(())
    }

    /// `DELETE /v1/vms/{id}`: valid for any well-formed id, created or not.
    pub fn delete_vm(&mut self, id: &str) -> Reply {
        match self.destroy(id) {
            Ok(()) => Reply::ok(200, json!({"id": id, "state": "destroyed", "wiped": true})),
            Err(e) => Reply::err(500, "teardown_incomplete", e),
        }
    }

    fn destroy(&mut self, id: &str) -> Result<(), HostError> {
        self.destroying.insert(id.to_owned());
        let tap = self.vms.get(id).map(|r| tap_name(r.slot));
        self.host.kill_vm(id)?;
        self.host.remove_table(id)?;
        if let Some(tap) = &tap {
            self.host.remove_tap(tap)?;
        }
        self.host.remove_jail(id)?;
        self.host.write_tombstone(id)?;
        self.host.remove_record(id)?;
        self.vms.remove(id);
        self.destroying.remove(id);
        Ok(())
    }

    fn free_slot(&self) -> Option<u8> {
        let used: BTreeSet<u8> = self.vms.values().map(|r| r.slot).collect();
        (0..SLOTS).map(|s| s as u8).find(|s| !used.contains(s))
    }

    fn document(&self, id: &str, r: &Record) -> Value {
        let net = net_plan(r);
        let state = if self.destroying.contains(id) {
            "destroying"
        } else {
            "prepared"
        };
        json!({
            "id": id,
            "state": state,
            "api_socket": format!("vm/{id}/api.sock"),
            "guest_ip": net.guest.to_string(),
            "gateway_ip": net.gateway.to_string(),
            "guest_mac": format!("06:00:ac:14:{:02x}:02", r.slot),
            "tap": net.tap,
            "drives": {"rootfs": "rootfs.ext4", "scratch": "scratch.ext4", "kernel": "vmlinux"},
        })
    }
}

fn tap_name(slot: u8) -> String {
    format!("fk{slot}")
}

fn net_plan(r: &Record) -> NetPlan {
    NetPlan {
        tap: tap_name(r.slot),
        gateway: Ipv4Addr::new(172, 20, r.slot, 1),
        guest: Ipv4Addr::new(172, 20, r.slot, 2),
        egress: r.request.egress.clone(),
    }
}

pub fn is_vm_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

fn is_sha256(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_plain_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 255
        && s != "."
        && s != ".."
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// `a.b.c.d/n` with no host bits set.
pub fn parse_cidr(s: &str) -> Option<(Ipv4Addr, u8)> {
    let (addr, len) = s.split_once('/')?;
    let addr: Ipv4Addr = addr.parse().ok()?;
    let len: u8 = len.parse().ok()?;
    if len > 32 {
        return None;
    }
    let mask = if len == 0 { 0 } else { u32::MAX << (32 - len) };
    (u32::from(addr) & !mask == 0).then_some((addr, len))
}

fn validate(r: &CreateRequest) -> Result<(), String> {
    if !is_sha256(&r.kernel) || !is_sha256(&r.rootfs) {
        return Err("kernel and rootfs are sha256 hex digests".into());
    }
    if r.vcpus == 0 || r.vcpus > MAX_VCPUS {
        return Err(format!("vcpus is 1..={MAX_VCPUS}"));
    }
    if r.mem_mib < MIN_MEM_MIB {
        return Err(format!("mem_mib is at least {MIN_MEM_MIB}"));
    }
    if r.scratch_mib == 0 {
        return Err("scratch_mib is at least 1".into());
    }
    if r.egress.len() > MAX_EGRESS {
        return Err(format!("at most {MAX_EGRESS} egress entries"));
    }
    for e in &r.egress {
        if parse_cidr(&e.cidr).is_none() {
            return Err(format!(
                "egress cidr {:?} is not a.b.c.d/n without host bits",
                e.cidr
            ));
        }
        if e.port == 0 || !matches!(e.proto.as_str(), "tcp" | "udp") {
            return Err("egress port is 1..=65535 and proto is tcp or udp".into());
        }
    }
    Ok(())
}
