//! The host as it is: files under the state directory, `jailer`, `ip`, `nft` and
//! cgroup v2. Nothing here decides; `daemon.rs` does.
//!
//! Layout (state directory `S`, default `/var/lib/fank`; run directory `R`, default
//! `/run/fank/fcd`):
//!
//! | Path | What |
//! |---|---|
//! | `S/incoming/<file>` | written by hostd, read by `POST /v1/images` |
//! | `S/images/<sha256>` | root-owned `0444` image store |
//! | `S/jail/firecracker/<id>/root/` | the jailer's chroot: `vmlinux`, `rootfs.ext4` (hard links), `scratch.ext4`, `api.sock` |
//! | `R/vm/<id>` | symlink to that chroot, so `api_socket` is `vm/<id>/api.sock` inside hostd's UnixRoot `R` |
//! | `S/vms/<id>.json` | the VM record (step 5) |
//! | `S/tombstones/<id>` | one empty file per destroyed id |
//! | `<cgroup root>/<id>` | the VM's cgroup, made by the jailer under `--parent-cgroup` |

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt, chown, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

use crate::daemon::{is_vm_id, parse_cidr};
use crate::host::{
    Host, HostError, HostInfo, HostResult, ImageKind, Ingest, JailPlan, NetPlan, VmPlan,
};

const MIB: u64 = 1024 * 1024;
/// Firecracker's own memory on top of guest RAM, for the cgroup limit.
const VMM_OVERHEAD_MIB: u64 = 256;
const CGROUP_DRAIN: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
pub struct Config {
    pub state_dir: PathBuf,
    pub run_dir: PathBuf,
    pub firecracker: PathBuf,
    pub jailer: PathBuf,
    /// The jailed VMM's uid; the TAP and the scratch file belong to it.
    pub jail_uid: u32,
    /// The jailed VMM's gid: hostd's group, so hostd reaches `api.sock`.
    pub jail_gid: u32,
    /// The `--parent-cgroup` given to the jailer, under `/sys/fs/cgroup`.
    pub parent_cgroup: String,
    /// The one port a guest may reach on its gateway (the broker).
    pub broker_port: u16,
}

pub struct RealHost {
    cfg: Config,
    firecracker_version: String,
}

fn err(resource: impl Into<String>) -> impl FnOnce(io::Error) -> HostError {
    let resource = resource.into();
    move |e| HostError::new(resource, e)
}

fn run(resource: &str, program: &Path, args: &[&str], stdin: Option<&str>) -> HostResult<String> {
    let mut cmd = Command::new(program);
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    cmd.stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    let mut child = cmd
        .spawn()
        .map_err(err(format!("{resource} ({})", program.display())))?;
    if let (Some(input), Some(mut pipe)) = (stdin, child.stdin.take()) {
        pipe.write_all(input.as_bytes()).map_err(err(resource))?;
    }
    let out = child.wait_with_output().map_err(err(resource))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(HostError::new(
            resource,
            format!("{} {}: {}", program.display(), out.status, stderr.trim()),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn sync_dir(dir: &Path) -> io::Result<()> {
    File::open(dir)?.sync_all()
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn ids_in(dir: &Path) -> io::Result<Vec<String>> {
    match fs::read_dir(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
        Ok(entries) => {
            let mut ids = Vec::new();
            for entry in entries {
                let name = entry?.file_name().to_string_lossy().into_owned();
                if is_vm_id(&name) {
                    ids.push(name);
                }
            }
            Ok(ids)
        }
    }
}

impl RealHost {
    pub fn new(cfg: Config) -> HostResult<Self> {
        let version = run("firecracker", &cfg.firecracker, &["--version"], None)?;
        let firecracker_version = version.lines().next().unwrap_or("").trim().to_owned();
        let host = Self {
            cfg,
            firecracker_version,
        };
        for (dir, mode) in [
            (host.images(), 0o755),
            (host.cfg.state_dir.join("vms"), 0o700),
            (host.cfg.state_dir.join("tombstones"), 0o700),
            (host.jail_base(), 0o711),
            (host.cfg.run_dir.join("vm"), 0o750),
        ] {
            fs::create_dir_all(&dir).map_err(err(dir.display().to_string()))?;
            fs::set_permissions(&dir, fs::Permissions::from_mode(mode))
                .map_err(err(dir.display().to_string()))?;
        }
        let vm_links = host.cfg.run_dir.join("vm");
        chown(&vm_links, Some(0), Some(host.cfg.jail_gid))
            .map_err(err(vm_links.display().to_string()))?;
        Ok(host)
    }

    fn images(&self) -> PathBuf {
        self.cfg.state_dir.join("images")
    }
    fn jail_base(&self) -> PathBuf {
        self.cfg.state_dir.join("jail")
    }
    fn jail(&self, id: &str) -> PathBuf {
        self.jail_base().join("firecracker").join(id)
    }
    fn record(&self, id: &str) -> PathBuf {
        self.cfg.state_dir.join("vms").join(format!("{id}.json"))
    }
    fn tombstone(&self, id: &str) -> PathBuf {
        self.cfg.state_dir.join("tombstones").join(id)
    }
    fn cgroup(&self, id: &str) -> PathBuf {
        Path::new("/sys/fs/cgroup")
            .join(&self.cfg.parent_cgroup)
            .join(id)
    }
    fn nft(&self) -> &'static Path {
        Path::new("nft")
    }
    fn ip(&self) -> &'static Path {
        Path::new("ip")
    }

    fn ruleset(&self, id: &str, plan: &NetPlan) -> String {
        let (tap, guest, gw) = (&plan.tap, plan.guest, plan.gateway);
        let mut allow = String::new();
        for e in &plan.egress {
            let (addr, len) = parse_cidr(&e.cidr).expect("validated by the daemon");
            allow.push_str(&format!(
                "    iifname \"{tap}\" ip saddr {guest} ip daddr {addr}/{len} {} dport {} accept\n",
                e.proto, e.port
            ));
        }
        format!(
            "table inet fank_{id} {{\n\
             \x20 chain forward {{\n\
             \x20   type filter hook forward priority filter - 10; policy accept;\n\
             \x20   iifname \"{tap}\" ip daddr 172.20.0.0/16 counter drop\n\
             {allow}\
             \x20   iifname \"{tap}\" counter drop\n\
             \x20   oifname \"{tap}\" ct state established,related accept\n\
             \x20   oifname \"{tap}\" counter drop\n\
             \x20 }}\n\
             \x20 chain input {{\n\
             \x20   type filter hook input priority filter - 10; policy accept;\n\
             \x20   iifname \"{tap}\" ip saddr {guest} ip daddr {gw} tcp dport {} accept\n\
             \x20   iifname \"{tap}\" counter drop\n\
             \x20 }}\n\
             \x20 chain postrouting {{\n\
             \x20   type nat hook postrouting priority srcnat; policy accept;\n\
             \x20   ip saddr {guest} oifname != \"{tap}\" masquerade\n\
             \x20 }}\n\
             }}\n",
            self.cfg.broker_port
        )
    }
}

impl Host for RealHost {
    fn info(&self) -> HostInfo {
        let vcpus = thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(1);
        let mem_kib = fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|m| {
                m.lines()
                    .find_map(|l| l.strip_prefix("MemTotal:"))
                    .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
            })
            .unwrap_or(0);
        HostInfo {
            vcpus,
            mem_mib: mem_kib / 1024,
            firecracker: self.firecracker_version.clone(),
            kvm: Path::new("/dev/kvm").exists(),
        }
    }

    fn now_unix_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64)
    }

    fn ingest_image(&mut self, _kind: ImageKind, file: &str, sha256: &str) -> HostResult<Ingest> {
        let dest = self.images().join(sha256);
        if let Ok(m) = fs::metadata(&dest) {
            return Ok(Ingest::Present { bytes: m.len() });
        }
        let source = self.cfg.state_dir.join("incoming").join(file);
        let mut input = match File::open(&source) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Ingest::NoSuchFile),
            other => other.map_err(err("incoming file"))?,
        };
        // Hash what is copied, not what is on disk, so the file cannot change between.
        let tmp = self.images().join(format!(".incoming-{sha256}"));
        remove_if_present(&tmp).map_err(err("image store"))?;
        let mut out = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o444)
            .open(&tmp)
            .map_err(err("image store"))?;
        let (mut hasher, mut bytes, mut buf) = (Sha256::new(), 0u64, vec![0u8; 1 << 20]);
        loop {
            let n = input.read(&mut buf).map_err(err("incoming file"))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            out.write_all(&buf[..n]).map_err(err("image store"))?;
            bytes += n as u64;
        }
        let digest: String = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if digest != sha256 {
            drop(out);
            remove_if_present(&tmp).map_err(err("image store"))?;
            return Ok(Ingest::DigestMismatch);
        }
        out.sync_all().map_err(err("image store"))?;
        fs::rename(&tmp, &dest).map_err(err("image store"))?;
        sync_dir(&self.images()).map_err(err("image store"))?;
        Ok(Ingest::Stored { bytes })
    }

    fn image_present(&self, sha256: &str) -> HostResult<bool> {
        match fs::metadata(self.images().join(sha256)) {
            Ok(m) => Ok(m.is_file()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(HostError::new("image store", e)),
        }
    }

    fn create_jail(&mut self, id: &str, plan: &JailPlan) -> HostResult<()> {
        let jail = self.jail(id);
        let root = jail.join("root");
        let res = || format!("jail {id}");
        fs::create_dir_all(jail.parent().expect("jail has a parent")).map_err(err(res()))?;
        fs::create_dir(&jail).map_err(err(res()))?;
        fs::create_dir(&root).map_err(err(res()))?;
        fs::hard_link(self.images().join(&plan.kernel), root.join("vmlinux"))
            .map_err(err(res()))?;
        fs::hard_link(self.images().join(&plan.rootfs), root.join("rootfs.ext4"))
            .map_err(err(res()))?;
        let scratch = root.join("scratch.ext4");
        let f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&scratch)
            .map_err(err(res()))?;
        f.set_len(plan.scratch_mib * MIB).map_err(err(res()))?;
        drop(f);
        let path = scratch.to_string_lossy().into_owned();
        run(
            &res(),
            Path::new("mkfs.ext4"),
            &["-q", "-F", "-E", "nodiscard", &path],
            None,
        )?;
        let (uid, gid) = (self.cfg.jail_uid, self.cfg.jail_gid);
        chown(&scratch, Some(uid), Some(gid)).map_err(err(res()))?;
        chown(&root, Some(uid), Some(gid)).map_err(err(res()))?;
        fs::set_permissions(&root, fs::Permissions::from_mode(0o750)).map_err(err(res()))?;
        symlink(&root, self.cfg.run_dir.join("vm").join(id)).map_err(err(res()))?;
        Ok(())
    }

    fn remove_jail(&mut self, id: &str) -> HostResult<()> {
        let res = format!("jail {id}");
        let link = self.cfg.run_dir.join("vm").join(id);
        if fs::symlink_metadata(&link).is_ok() {
            fs::remove_file(&link).map_err(err(res.clone()))?;
        }
        match fs::remove_dir_all(self.jail(id)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(HostError::new(res, e)),
            _ => Ok(()),
        }
    }

    fn create_network(&mut self, id: &str, plan: &NetPlan) -> HostResult<()> {
        let tap = plan.tap.as_str();
        let res = format!("tap {tap}");
        let (uid, gid) = (self.cfg.jail_uid.to_string(), self.cfg.jail_gid.to_string());
        run(
            &res,
            self.ip(),
            &[
                "tuntap", "add", "dev", tap, "mode", "tap", "user", &uid, "group", &gid,
            ],
            None,
        )?;
        let gw = format!("{}/30", plan.gateway);
        run(&res, self.ip(), &["addr", "add", &gw, "dev", tap], None)?;
        run(&res, self.ip(), &["link", "set", "dev", tap, "up"], None)?;
        run(
            &format!("table fank_{id}"),
            self.nft(),
            &["-f", "-"],
            Some(&self.ruleset(id, plan)),
        )?;
        Ok(())
    }

    fn remove_table(&mut self, id: &str) -> HostResult<()> {
        if self.list_tables()?.iter().any(|t| t == id) {
            run(
                &format!("table fank_{id}"),
                self.nft(),
                &["delete", "table", "inet", &format!("fank_{id}")],
                None,
            )?;
        }
        Ok(())
    }

    fn remove_tap(&mut self, tap: &str) -> HostResult<()> {
        if Path::new("/sys/class/net").join(tap).exists() {
            run(
                &format!("tap {tap}"),
                self.ip(),
                &["link", "del", "dev", tap],
                None,
            )?;
        }
        Ok(())
    }

    fn start_vm(&mut self, id: &str, plan: &VmPlan) -> HostResult<()> {
        let fc = self.cfg.firecracker.to_string_lossy().into_owned();
        let base = self.jail_base().to_string_lossy().into_owned();
        let (uid, gid) = (self.cfg.jail_uid.to_string(), self.cfg.jail_gid.to_string());
        let cpu = format!("cpu.max={} 100000", u64::from(plan.vcpus) * 100_000);
        let mem = format!("memory.max={}", (plan.mem_mib + VMM_OVERHEAD_MIB) * MIB);
        let args = [
            "--id",
            id,
            "--exec-file",
            &fc,
            "--uid",
            &uid,
            "--gid",
            &gid,
            "--chroot-base-dir",
            &base,
            "--cgroup-version",
            "2",
            "--parent-cgroup",
            &self.cfg.parent_cgroup,
            "--cgroup",
            &cpu,
            "--cgroup",
            &mem,
            "--daemonize",
            "--",
            "--api-sock",
            "/api.sock",
        ];
        run(&format!("vm {id}"), &self.cfg.jailer, &args, None)?;
        Ok(())
    }

    fn kill_vm(&mut self, id: &str) -> HostResult<()> {
        let cg = self.cgroup(id);
        let res = format!("cgroup {id}");
        if !cg.exists() {
            return Ok(());
        }
        fs::write(cg.join("cgroup.kill"), "1").map_err(err(res.clone()))?;
        let start = Instant::now();
        loop {
            let events = fs::read_to_string(cg.join("cgroup.events")).map_err(err(res.clone()))?;
            if events.lines().any(|l| l == "populated 0") {
                break;
            }
            if start.elapsed() > CGROUP_DRAIN {
                return Err(HostError::new(res, "processes remain after cgroup.kill"));
            }
            thread::sleep(Duration::from_millis(20));
        }
        fs::remove_dir(&cg).map_err(err(res))
    }

    fn write_record(&mut self, id: &str, record: &[u8]) -> HostResult<()> {
        let path = self.record(id);
        let tmp = path.with_extension("json.tmp");
        let res = format!("record {id}");
        let mut f = File::create(&tmp).map_err(err(res.clone()))?;
        f.write_all(record).map_err(err(res.clone()))?;
        f.sync_all().map_err(err(res.clone()))?;
        fs::rename(&tmp, &path).map_err(err(res.clone()))?;
        sync_dir(path.parent().expect("record has a parent")).map_err(err(res))
    }

    fn remove_record(&mut self, id: &str) -> HostResult<()> {
        let path = self.record(id);
        let res = format!("record {id}");
        remove_if_present(&path.with_extension("json.tmp")).map_err(err(res.clone()))?;
        remove_if_present(&path).map_err(err(res.clone()))?;
        sync_dir(path.parent().expect("record has a parent")).map_err(err(res))
    }

    fn list_records(&self) -> HostResult<Vec<(String, Vec<u8>)>> {
        let dir = self.cfg.state_dir.join("vms");
        let mut out = Vec::new();
        for entry in fs::read_dir(&dir).map_err(err("records"))? {
            let name = entry
                .map_err(err("records"))?
                .file_name()
                .to_string_lossy()
                .into_owned();
            if let Some(id) = name.strip_suffix(".json").filter(|id| is_vm_id(id)) {
                let bytes = fs::read(dir.join(&name)).map_err(err(format!("record {id}")))?;
                out.push((id.to_owned(), bytes));
            }
        }
        Ok(out)
    }

    fn has_tombstone(&self, id: &str) -> HostResult<bool> {
        match fs::symlink_metadata(self.tombstone(id)) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(HostError::new(format!("tombstone {id}"), e)),
        }
    }

    fn write_tombstone(&mut self, id: &str) -> HostResult<()> {
        let path = self.tombstone(id);
        let res = format!("tombstone {id}");
        File::create(&path)
            .and_then(|f| f.sync_all())
            .map_err(err(res.clone()))?;
        sync_dir(path.parent().expect("tombstone has a parent")).map_err(err(res))
    }

    fn list_jails(&self) -> HostResult<Vec<String>> {
        ids_in(&self.jail_base().join("firecracker")).map_err(err("jails"))
    }

    fn list_tables(&self) -> HostResult<Vec<String>> {
        let out = run("tables", self.nft(), &["list", "tables", "inet"], None)?;
        Ok(out
            .lines()
            .filter_map(|l| l.trim().strip_prefix("table inet fank_"))
            .filter(|id| is_vm_id(id))
            .map(str::to_owned)
            .collect())
    }

    fn list_cgroups(&self) -> HostResult<Vec<String>> {
        ids_in(&Path::new("/sys/fs/cgroup").join(&self.cfg.parent_cgroup)).map_err(err("cgroups"))
    }

    fn list_taps(&self) -> HostResult<Vec<String>> {
        let mut taps = Vec::new();
        for entry in fs::read_dir("/sys/class/net").map_err(err("taps"))? {
            let name = entry
                .map_err(err("taps"))?
                .file_name()
                .to_string_lossy()
                .into_owned();
            let slot = name.strip_prefix("fk").and_then(|n| n.parse::<u8>().ok());
            if slot.is_some_and(|s| format!("fk{s}") == name) {
                taps.push(name);
            }
        }
        Ok(taps)
    }
}
