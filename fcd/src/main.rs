//! fank-fcd: the one privileged daemon on a KVM host (docs/SPEC.md §4.4). It owns
//! `/dev/kvm`, the jailer, TAPs, nftables tables, scratch files and tombstones, and
//! serves HTTP/1.1 on `<run dir>/fcd.sock`, a directory `root:<group> 0750` that is
//! hostd's UnixRoot. It sees no token, secret or job content.
//!
//! Panics abort (release profile): a half-applied step is never served from memory;
//! the restart reconciles from the host.
#![forbid(unsafe_code)]

mod daemon;
#[cfg(test)]
mod fake;
mod host;
mod http;
#[cfg(test)]
mod laws;
mod real;

use std::fs;
use std::os::unix::fs::{PermissionsExt, chown};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use daemon::Fcd;
use real::{Config, RealHost};

const USAGE: &str = "usage: fank-fcd --jail-uid <uid> --jail-gid <gid> --broker-port <port>
  [--state-dir /var/lib/fank] [--run-dir /run/fank/fcd] [--parent-cgroup fank]
  [--firecracker /usr/local/bin/firecracker] [--jailer /usr/local/bin/jailer]
The jail gid is hostd's group: it owns the run directory and reaches each api.sock.";

const SWEEP_EVERY: Duration = Duration::from_secs(60);

fn parse(args: &[String]) -> Result<Config, String> {
    let mut cfg = Config {
        state_dir: "/var/lib/fank".into(),
        run_dir: "/run/fank/fcd".into(),
        firecracker: "/usr/local/bin/firecracker".into(),
        jailer: "/usr/local/bin/jailer".into(),
        jail_uid: 0,
        jail_gid: 0,
        parent_cgroup: "fank".into(),
        broker_port: 0,
    };
    let (mut uid, mut gid, mut port) = (None, None, None);
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let value = it.next().ok_or_else(|| format!("{flag} needs a value"))?;
        let num = |v: &str| {
            v.parse::<u32>()
                .map_err(|_| format!("{flag}: not a number"))
        };
        match flag.as_str() {
            "--jail-uid" => uid = Some(num(value)?),
            "--jail-gid" => gid = Some(num(value)?),
            "--broker-port" => {
                port = Some(
                    value
                        .parse::<u16>()
                        .map_err(|_| format!("{flag}: not a port"))?,
                )
            }
            "--state-dir" => cfg.state_dir = PathBuf::from(value),
            "--run-dir" => cfg.run_dir = PathBuf::from(value),
            "--parent-cgroup" => cfg.parent_cgroup = value.clone(),
            "--firecracker" => cfg.firecracker = PathBuf::from(value),
            "--jailer" => cfg.jailer = PathBuf::from(value),
            _ => return Err(format!("unknown flag {flag}")),
        }
    }
    cfg.jail_uid = uid
        .filter(|u| *u != 0)
        .ok_or("--jail-uid is required and not 0")?;
    cfg.jail_gid = gid
        .filter(|g| *g != 0)
        .ok_or("--jail-gid is required and not 0")?;
    cfg.broker_port = port
        .filter(|p| *p != 0)
        .ok_or("--broker-port is required")?;
    Ok(cfg)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = match parse(&args) {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("fank-fcd: {e}\n{USAGE}");
            std::process::exit(2);
        }
    };
    if let Err(e) = serve(cfg) {
        eprintln!("fank-fcd: {e}");
        std::process::exit(1);
    }
}

fn serve(cfg: Config) -> Result<(), String> {
    let run_dir = cfg.run_dir.clone();
    fs::create_dir_all(&run_dir).map_err(|e| format!("{}: {e}", run_dir.display()))?;
    chown(&run_dir, Some(0), Some(cfg.jail_gid))
        .map_err(|e| format!("{}: {e}", run_dir.display()))?;
    fs::set_permissions(&run_dir, fs::Permissions::from_mode(0o750)).map_err(|e| e.to_string())?;

    let host = RealHost::new(cfg).map_err(|e| e.to_string())?;
    let fcd = Arc::new(Mutex::new(Fcd::open(host).map_err(|e| e.to_string())?));

    let socket = run_dir.join("fcd.sock");
    match fs::remove_file(&socket) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("{}: {e}", socket.display()));
        }
        _ => {}
    }
    let listener = UnixListener::bind(&socket).map_err(|e| format!("{}: {e}", socket.display()))?;
    fs::set_permissions(&socket, fs::Permissions::from_mode(0o660)).map_err(|e| e.to_string())?;

    let ticker = Arc::clone(&fcd);
    thread::spawn(move || {
        let mut swept = Instant::now();
        loop {
            thread::sleep(Duration::from_secs(1));
            let mut fcd = ticker.lock().unwrap_or_else(|p| p.into_inner());
            fcd.reap();
            if swept.elapsed() >= SWEEP_EVERY {
                if let Err(e) = fcd.sweep() {
                    eprintln!("fank-fcd: sweep: {e}");
                }
                swept = Instant::now();
            }
        }
    });

    for stream in listener.incoming() {
        let stream = match stream {
            Ok(s) => s,
            Err(e) => {
                eprintln!("fank-fcd: accept: {e}");
                continue;
            }
        };
        let fcd = Arc::clone(&fcd);
        thread::spawn(move || {
            if let Err(e) = http::serve(&fcd, stream) {
                eprintln!("fank-fcd: connection: {e}");
            }
        });
    }
    Ok(())
}
