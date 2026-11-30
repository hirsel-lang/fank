//! fank-fcd: the one privileged daemon on a KVM host (docs/SPEC.md §4.4). It owns
//! `/dev/kvm`, the jailer, TAPs, nftables tables, scratch files and tombstones, and
//! serves HTTP/1.1 on `/run/fank/fcd/fcd.sock`. Lane 10009 fills it.

fn main() {
    eprintln!("fank-fcd: not implemented yet (lane 10009)");
    std::process::exit(2);
}
