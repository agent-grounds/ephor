//! E2E-097-a-provider-wait-needs-nothing-a-sandbox-may-refuse: a person runs
//! `ephor status` inside an agent's sandbox, whose network filter refuses
//! `sendto` and `sendmsg` with `EPERM` and allows pipes and `write`. The
//! project's forge is a script on PATH, so nothing ephor is asked to do needs
//! the network, and the reading must come back as it does outside the sandbox:
//! waiting on a provider asks about the child and nothing else, installs no
//! process-wide signal handler, and a wait that fails is that provider's
//! failure rather than an abort (§FS-001-forge-interface.6.2). Port of the
//! agent-grounds/ephor#287 reproducer, whose C shim installs the same filter.

// Only the Linux case builds a world; elsewhere the module would be unused.
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[path = "../support.rs"]
mod support;

use std::time::Duration;

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
use support::*;

/// A forge that declares pull requests, has none, and logs every subcommand it
/// is asked, so a case can tell a reading that reached the data call from one
/// that died after the probe.
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
const QUIET_FORGE: &str = r#"#!/usr/bin/env bash
set -euo pipefail
cat > /dev/null
printf '%s\n' "${1:?subcommand}" >> "$HOME/forge.calls"
case "$1" in
  capabilities) printf '{"pull_requests":true}' ;;
  *) printf '[]' ;;
esac
"#;

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
fn sandboxed_world() -> World {
    let world = World::new();
    let forge = world.stub("ephor-forge-quietforge", QUIET_FORGE);
    settle(&forge);
    world.configure(serde_json::json!({
        "projects": { PROJECT: { "providers": [
            { "provider": "quietforge", "repos": ["app"] }
        ] } }
    }));
    world
}

/// SIGCHLD's current disposition in this process, read without changing it.
fn sigchld_disposition() -> libc::sighandler_t {
    unsafe {
        let mut current: libc::sigaction = std::mem::zeroed();
        assert_eq!(
            libc::sigaction(libc::SIGCHLD, std::ptr::null(), &mut current),
            0,
            "sigaction(SIGCHLD) can be queried"
        );
        current.sa_sigaction
    }
}

/// The cause, on every platform the suite runs on: running a provider through
/// the wait every provider shares leaves SIGCHLD as it found it. A handler
/// installed there is process-wide and outlives the wait, and the one
/// wait-timeout installs writes to a socket, which is what a sandbox refuses.
/// Run from the library because the question is about ephor's own process; no
/// other case in this binary runs a provider in process, and the case checks
/// the disposition first so a handler from elsewhere cannot pass for ephor's.
#[test]
fn a_provider_wait_leaves_sigchld_as_it_found_it() {
    assert_eq!(
        sigchld_disposition(),
        libc::SIG_DFL,
        "SIGCHLD was already handled before any provider ran"
    );
    let mut command = std::process::Command::new("sh");
    command.args(["-c", "cat >/dev/null; printf ok"]);
    let answer = ephor::feed::provider::run_capture_stdin(
        command,
        Some("{}".to_string()),
        Duration::from_secs(30),
        false,
    )
    .expect("the provider answers");
    assert_eq!(answer, "ok");
    assert_eq!(
        sigchld_disposition(),
        libc::SIG_DFL,
        "waiting on a provider installed a process-wide SIGCHLD handler \
         (§FS-001-forge-interface.6.2)"
    );
}

/// The symptom, where the filter can be installed: `ephor status` under a
/// filter refusing `sendto`/`sendmsg` exits on its own with the forge's
/// answer, rather than dying of a panic that cannot unwind (exit 134).
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[test]
fn status_under_a_filter_refusing_sendto_reads_the_forge() {
    use std::os::unix::process::{CommandExt, ExitStatusExt};

    let world = sandboxed_world();
    let mut command = world.ephor_raw();
    command.args(["status", PROJECT, "--json"]);
    // Applies to ephor and everything it summons, as the sandbox does.
    unsafe {
        command.pre_exec(net_deny::install);
    }
    let output = match command.output() {
        Ok(output) => output,
        Err(err) => {
            eprintln!(
                "skipped: the sendto-refusing seccomp filter cannot be installed here: {err}"
            );
            return;
        }
    };
    let stderr = without_frames(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(
        output.status.signal(),
        None,
        "ephor was killed by a signal under the filter (§FS-001-forge-interface.6.2): {stderr}"
    );
    assert!(
        !stderr.contains("cannot unwind"),
        "ephor panicked where it cannot unwind: {stderr}"
    );
    assert!(output.status.success(), "{:?}: {stderr}", output.status);
    let calls = world.read("forge.calls");
    assert!(
        calls.lines().any(|line| line == "pull-requests"),
        "the forge was not asked for its pull requests, only: {calls:?}"
    );
}

/// ephor's stderr without stack frames: a panic that cannot unwind prints its
/// backtrace whatever `RUST_BACKTRACE` says, and the frames bury the two panic
/// lines that are the evidence.
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
fn without_frames(stderr: &str) -> String {
    stderr
        .lines()
        .filter(|line| {
            let line = line.trim_start();
            let frame = line
                .split(':')
                .next()
                .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
            !frame && !line.starts_with("at ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The network filter of Codex's restricted-network Linux sandbox, cut to the
/// two calls the case is about: `sendto` and `sendmsg` fail with `EPERM`, and
/// everything else — `write` on the same socket included — is allowed.
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod net_deny {
    use std::io;

    // linux/filter.h, linux/seccomp.h and linux/audit.h, spelled out so the
    // case does not depend on which of them a libc release exports.
    const BPF_LD_W_ABS: u16 = 0x20; // BPF_LD | BPF_W | BPF_ABS
    const BPF_JMP_JEQ_K: u16 = 0x15; // BPF_JMP | BPF_JEQ | BPF_K
    const BPF_RET_K: u16 = 0x06; // BPF_RET | BPF_K
    const SECCOMP_RET_ALLOW: u32 = 0x7fff_0000;
    const SECCOMP_RET_ERRNO: u32 = 0x0005_0000;
    const OFFSET_NR: u32 = 0;
    const OFFSET_ARCH: u32 = 4;
    #[cfg(target_arch = "x86_64")]
    const THIS_ARCH: u32 = 0xc000_003e;
    #[cfg(target_arch = "aarch64")]
    const THIS_ARCH: u32 = 0xc000_00b7;

    fn stmt(code: u16, k: u32) -> libc::sock_filter {
        libc::sock_filter {
            code,
            jt: 0,
            jf: 0,
            k,
        }
    }

    fn jump(k: u32, jt: u8, jf: u8) -> libc::sock_filter {
        libc::sock_filter {
            code: BPF_JMP_JEQ_K,
            jt,
            jf,
            k,
        }
    }

    /// Runs between fork and exec, so it allocates nothing.
    pub fn install() -> io::Result<()> {
        let eperm = SECCOMP_RET_ERRNO | libc::EPERM as u32;
        let mut code = [
            stmt(BPF_LD_W_ABS, OFFSET_ARCH),
            jump(THIS_ARCH, 1, 0),
            stmt(BPF_RET_K, SECCOMP_RET_ALLOW),
            stmt(BPF_LD_W_ABS, OFFSET_NR),
            jump(libc::SYS_sendto as u32, 0, 1),
            stmt(BPF_RET_K, eperm),
            jump(libc::SYS_sendmsg as u32, 0, 1),
            stmt(BPF_RET_K, eperm),
            stmt(BPF_RET_K, SECCOMP_RET_ALLOW),
        ];
        let program = libc::sock_fprog {
            len: code.len() as u16,
            filter: code.as_mut_ptr(),
        };
        unsafe {
            if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
                return Err(io::Error::last_os_error());
            }
            if libc::prctl(
                libc::PR_SET_SECCOMP,
                libc::SECCOMP_MODE_FILTER,
                &program as *const libc::sock_fprog,
            ) != 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }
}
