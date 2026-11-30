//! An in-memory host for the contract laws. Each create step does its side effect
//! first and then fails if a fault is armed for it, which is the worst case: the
//! failed step leaves part of itself behind. A crash fault also makes every later
//! call fail, as if the machine lost power, until [`FakeHost::reboot`].

use std::collections::{BTreeMap, BTreeSet};

use crate::daemon::Step;
use crate::host::{
    Host, HostError, HostInfo, HostResult, ImageKind, Ingest, JailPlan, NetPlan, VmPlan,
};

#[derive(Debug, Clone, Copy)]
pub struct Fault {
    pub step: Step,
    pub crash: bool,
}

#[derive(Default)]
pub struct FakeHost {
    images: BTreeSet<String>,
    jails: BTreeSet<String>,
    taps: BTreeSet<String>,
    tables: BTreeSet<String>,
    cgroups: BTreeSet<String>,
    records: BTreeMap<String, Vec<u8>>,
    tombstones: BTreeSet<String>,
    pub now_unix_ms: u64,
    pub fault: Option<Fault>,
    down: bool,
}

impl FakeHost {
    pub fn with_images(images: &[&str]) -> Self {
        Self {
            images: images.iter().map(|s| (*s).to_owned()).collect(),
            now_unix_ms: 1_000,
            ..Self::default()
        }
    }

    /// Power returns: calls work again; durable and kernel state is as the crash left it.
    pub fn reboot(&mut self) {
        self.down = false;
        self.fault = None;
    }

    /// Everything a VM can hold on the host, as a listing would show it.
    pub fn live(&self) -> Vec<String> {
        let mut out = Vec::new();
        out.extend(self.jails.iter().map(|x| format!("jail {x}")));
        out.extend(self.taps.iter().map(|x| format!("tap {x}")));
        out.extend(self.tables.iter().map(|x| format!("table fank_{x}")));
        out.extend(self.cgroups.iter().map(|x| format!("cgroup {x}")));
        out.extend(self.records.keys().map(|x| format!("record {x}")));
        out
    }

    pub fn tombstoned(&self, id: &str) -> bool {
        self.tombstones.contains(id)
    }

    fn up(&self) -> HostResult<()> {
        if self.down {
            Err(HostError::new("host", "down"))
        } else {
            Ok(())
        }
    }

    /// Called after a step's side effect.
    fn fault_at(&mut self, step: Step) -> HostResult<()> {
        match self.fault {
            Some(f) if f.step == step => {
                self.down |= f.crash;
                Err(HostError::new(
                    format!("step {}", step as u8),
                    "injected fault",
                ))
            }
            _ => Ok(()),
        }
    }
}

impl Host for FakeHost {
    fn info(&self) -> HostInfo {
        HostInfo {
            vcpus: 32,
            mem_mib: 128_000,
            firecracker: "fake".into(),
            kvm: true,
        }
    }

    fn now_unix_ms(&self) -> u64 {
        self.now_unix_ms
    }

    fn ingest_image(&mut self, _kind: ImageKind, _file: &str, sha256: &str) -> HostResult<Ingest> {
        self.up()?;
        let bytes = 1;
        Ok(if self.images.insert(sha256.to_owned()) {
            Ingest::Stored { bytes }
        } else {
            Ingest::Present { bytes }
        })
    }

    fn image_present(&self, sha256: &str) -> HostResult<bool> {
        self.up()?;
        if self.fault.is_some_and(|f| f.step == Step::Images) {
            return Err(HostError::new("step 1", "injected fault"));
        }
        Ok(self.images.contains(sha256))
    }

    fn create_jail(&mut self, id: &str, _plan: &JailPlan) -> HostResult<()> {
        self.up()?;
        self.jails.insert(id.to_owned());
        self.fault_at(Step::Jail)
    }

    fn remove_jail(&mut self, id: &str) -> HostResult<()> {
        self.up()?;
        self.jails.remove(id);
        Ok(())
    }

    fn create_network(&mut self, id: &str, plan: &NetPlan) -> HostResult<()> {
        self.up()?;
        self.taps.insert(plan.tap.clone());
        self.fault_at(Step::Network)?;
        self.tables.insert(id.to_owned());
        Ok(())
    }

    fn remove_table(&mut self, id: &str) -> HostResult<()> {
        self.up()?;
        self.tables.remove(id);
        Ok(())
    }

    fn remove_tap(&mut self, tap: &str) -> HostResult<()> {
        self.up()?;
        self.taps.remove(tap);
        Ok(())
    }

    fn start_vm(&mut self, id: &str, _plan: &VmPlan) -> HostResult<()> {
        self.up()?;
        self.cgroups.insert(id.to_owned());
        self.fault_at(Step::Start)
    }

    fn kill_vm(&mut self, id: &str) -> HostResult<()> {
        self.up()?;
        self.cgroups.remove(id);
        Ok(())
    }

    fn write_record(&mut self, id: &str, record: &[u8]) -> HostResult<()> {
        self.up()?;
        self.records.insert(id.to_owned(), record.to_vec());
        self.fault_at(Step::Arm)
    }

    fn remove_record(&mut self, id: &str) -> HostResult<()> {
        self.up()?;
        self.records.remove(id);
        Ok(())
    }

    fn list_records(&self) -> HostResult<Vec<(String, Vec<u8>)>> {
        self.up()?;
        Ok(self
            .records
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect())
    }

    fn has_tombstone(&self, id: &str) -> HostResult<bool> {
        self.up()?;
        Ok(self.tombstones.contains(id))
    }

    fn write_tombstone(&mut self, id: &str) -> HostResult<()> {
        self.up()?;
        self.tombstones.insert(id.to_owned());
        Ok(())
    }

    fn list_jails(&self) -> HostResult<Vec<String>> {
        self.up()?;
        Ok(self.jails.iter().cloned().collect())
    }

    fn list_tables(&self) -> HostResult<Vec<String>> {
        self.up()?;
        Ok(self.tables.iter().cloned().collect())
    }

    fn list_cgroups(&self) -> HostResult<Vec<String>> {
        self.up()?;
        Ok(self.cgroups.iter().cloned().collect())
    }

    fn list_taps(&self) -> HostResult<Vec<String>> {
        self.up()?;
        Ok(self.taps.iter().cloned().collect())
    }
}
