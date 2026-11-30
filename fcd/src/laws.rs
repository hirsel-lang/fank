//! Contract laws of docs/SPEC.md §4.4 (§8.2), run through the HTTP router against
//! the fake host. Oracle: the spec's status codes, and the host's own listing of
//! jails, TAPs, tables, cgroups and records.

use crate::daemon::{Fcd, Step};
use crate::fake::{FakeHost, Fault};
use crate::http::route;

const KERNEL: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const ROOTFS: &str = "2222222222222222222222222222222222222222222222222222222222222222";
const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn create_body() -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "kernel": KERNEL, "rootfs": ROOTFS, "vcpus": 4, "mem_mib": 8192, "scratch_mib": 40960,
        "egress": [{"cidr": "10.90.0.1/32", "port": 443, "proto": "tcp"}],
        "deadline_unix_ms": 1_796_083_200_000u64,
    }))
    .unwrap()
}

fn status(fcd: &mut Fcd<FakeHost>, method: &str, id: &str) -> u16 {
    let body = if method == "PUT" {
        create_body()
    } else {
        Vec::new()
    };
    route(fcd, method, &format!("/v1/vms/{id}"), &body).status
}

fn restart(fcd: Fcd<FakeHost>) -> Fcd<FakeHost> {
    Fcd::open(fcd.into_host()).unwrap()
}

/// Bug: a destroyed id can be created again (tombstone missing, kept only in memory,
/// or not written for an id that was never created), so a late `PUT` from a lost
/// lease starts a second VM after the slot was fenced.
#[test]
fn destroy_then_create_is_gone() {
    let mut fcd = Fcd::open(FakeHost::with_images(&[KERNEL, ROOTFS])).unwrap();
    assert_eq!(status(&mut fcd, "PUT", A), 201);
    assert_eq!(status(&mut fcd, "PUT", A), 200, "replay of the same body");
    assert_eq!(status(&mut fcd, "DELETE", A), 200);
    assert_eq!(fcd.host_mut().live(), Vec::<String>::new());
    assert_eq!(status(&mut fcd, "PUT", A), 410);
    assert_eq!(status(&mut fcd, "GET", A), 410);
    assert_eq!(status(&mut fcd, "DELETE", A), 200, "destroy is idempotent");

    // An id that was never created.
    assert_eq!(status(&mut fcd, "DELETE", B), 200);
    assert_eq!(status(&mut fcd, "PUT", B), 410);

    // Tombstones outlive the daemon.
    let mut fcd = restart(fcd);
    assert_eq!(status(&mut fcd, "PUT", A), 410);
    assert_eq!(status(&mut fcd, "PUT", B), 410);
    assert_eq!(fcd.host_mut().live(), Vec::<String>::new());
}

/// Bug: a create that fails at some step leaks what that step or an earlier one
/// made (the failed step's partial work is not undone, an earlier step is skipped,
/// or debris of a crash mid-create is never swept), or it leaves a tombstone so the
/// retried create is `410`. A crash sends no reply, so after it the create is all or
/// nothing: either every resource of a VM that `GET` reports, or none.
#[test]
fn failed_create_leaves_nothing() {
    let whole = |id: &str| -> Vec<String> {
        let mut v = vec![
            format!("jail {id}"),
            "tap fk0".into(),
            format!("table fank_{id}"),
        ];
        v.extend([format!("cgroup {id}"), format!("record {id}")]);
        v
    };
    for step in [
        Step::Images,
        Step::Jail,
        Step::Network,
        Step::Start,
        Step::Arm,
    ] {
        for crash in [false, true] {
            let case = format!("fault at step {} (crash: {crash})", step as u8);
            let mut fcd = Fcd::open(FakeHost::with_images(&[KERNEL, ROOTFS])).unwrap();
            fcd.host_mut().fault = Some(Fault { step, crash });
            let failed = status(&mut fcd, "PUT", A);
            if crash {
                let mut host = fcd.into_host();
                host.reboot();
                fcd = Fcd::open(host).unwrap();
            } else {
                assert_eq!(failed, 500, "{case}");
                fcd.host_mut().fault = None;
            }
            let mut live = fcd.host_mut().live();
            live.sort();
            let mut expected = whole(A);
            expected.sort();
            match status(&mut fcd, "GET", A) {
                200 if crash => assert_eq!(live, expected, "{case}"),
                404 => assert_eq!(live, Vec::<String>::new(), "{case}"),
                other => panic!("{case}: GET is {other}"),
            }
            assert!(!fcd.host_mut().tombstoned(A), "{case}");
            assert!(
                matches!(status(&mut fcd, "PUT", A), 200 | 201),
                "{case}: retry after the failure"
            );
            assert_eq!(status(&mut fcd, "DELETE", A), 200, "{case}");
            assert_eq!(fcd.host_mut().live(), Vec::<String>::new(), "{case}");
        }
    }
}
