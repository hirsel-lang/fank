//! Every side effect fank-fcd has goes through [`Host`]. The daemon logic in
//! `daemon.rs` (ordering, undo, tombstones, idempotency, capacity) is written once
//! against this trait; `real.rs` shells to `jailer`, `ip` and `nft`, and the contract
//! laws run against the in-memory fake in `fake.rs`.
//!
//! Every `remove_*` is idempotent: removing what is already gone succeeds. Every
//! `create_*` may fail part-way and leave part of its own resources behind; the daemon
//! undoes a failed step as well as the steps before it.

use std::fmt;
use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};

/// A side effect that did not happen, naming the resource it was about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostError {
    pub resource: String,
    pub detail: String,
}

impl HostError {
    pub fn new(resource: impl Into<String>, detail: impl fmt::Display) -> Self {
        Self {
            resource: resource.into(),
            detail: detail.to_string(),
        }
    }
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.resource, self.detail)
    }
}

pub type HostResult<T> = Result<T, HostError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostInfo {
    pub vcpus: u32,
    pub mem_mib: u64,
    pub firecracker: String,
    pub kvm: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    Kernel,
    Rootfs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ingest {
    /// Hashed, verified and placed in the image store.
    Stored {
        bytes: u64,
    },
    /// Already in the image store; the incoming file was not read.
    Present {
        bytes: u64,
    },
    NoSuchFile,
    DigestMismatch,
}

/// One allowed egress destination of a guest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Egress {
    pub cidr: String,
    pub port: u16,
    pub proto: String,
}

/// Step 2: the jail directory and what goes into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JailPlan {
    pub kernel: String,
    pub rootfs: String,
    pub scratch_mib: u64,
}

/// Step 3: one TAP in its own /30 and the table `fank_<id>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetPlan {
    pub tap: String,
    pub gateway: Ipv4Addr,
    pub guest: Ipv4Addr,
    pub egress: Vec<Egress>,
}

/// Step 4: the jailed Firecracker process and its cgroup limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VmPlan {
    pub vcpus: u32,
    pub mem_mib: u64,
}

pub trait Host: Send {
    fn info(&self) -> HostInfo;
    fn now_unix_ms(&self) -> u64;

    /// `POST /v1/images`: hash `file` from the incoming directory while copying it
    /// into the image store, and keep it only if the digest is `sha256`.
    fn ingest_image(&mut self, kind: ImageKind, file: &str, sha256: &str) -> HostResult<Ingest>;
    /// Step 1.
    fn image_present(&self, sha256: &str) -> HostResult<bool>;

    /// Step 2: jail directory, read-only hard links of both images, formatted sparse scratch.
    fn create_jail(&mut self, id: &str, plan: &JailPlan) -> HostResult<()>;
    fn remove_jail(&mut self, id: &str) -> HostResult<()>;

    /// Step 3: the TAP and the table `fank_<id>`.
    fn create_network(&mut self, id: &str, plan: &NetPlan) -> HostResult<()>;
    fn remove_table(&mut self, id: &str) -> HostResult<()>;
    fn remove_tap(&mut self, tap: &str) -> HostResult<()>;

    /// Step 4: Firecracker under the jailer, in its own cgroup.
    fn start_vm(&mut self, id: &str, plan: &VmPlan) -> HostResult<()>;
    /// Kill every process of the VM's cgroup, wait until it is empty, remove it.
    fn kill_vm(&mut self, id: &str) -> HostResult<()>;

    /// Step 5 persists the VM record (which carries the kill deadline), durably.
    fn write_record(&mut self, id: &str, record: &[u8]) -> HostResult<()>;
    fn remove_record(&mut self, id: &str) -> HostResult<()>;
    fn list_records(&self) -> HostResult<Vec<(String, Vec<u8>)>>;

    fn has_tombstone(&self, id: &str) -> HostResult<bool>;
    /// Written and fsynced (file and directory) before it returns.
    fn write_tombstone(&mut self, id: &str) -> HostResult<()>;

    /// Ids of jail directories, tables and cgroups, and names of TAPs, as the host
    /// sees them now. Start-up and the periodic sweep remove those no record owns.
    fn list_jails(&self) -> HostResult<Vec<String>>;
    fn list_tables(&self) -> HostResult<Vec<String>>;
    fn list_cgroups(&self) -> HostResult<Vec<String>>;
    fn list_taps(&self) -> HostResult<Vec<String>>;
}
