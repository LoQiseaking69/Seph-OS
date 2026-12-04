//! Privileged launcher: the only component allowed to start sandboxed Tulpa units.
//!
//! Unprivileged callers cannot start system transient units, and polkit cannot restrict
//! `manage-units` to a unit-name prefix for transient units, so a polkit grant would let any
//! member start arbitrary root services. Instead a root daemon (`sephos-tulpa launcherd`, socket
//! `/run/sephos/tulpa-launcher.sock`, mode 0660 root:sephos-tulpa) accepts one request per
//! connection and:
//!
//! 1. identifies the caller with `SO_PEERCRED` (uid/gid/pid from the kernel, not the client);
//! 2. resolves the caller's groups from the account database, not from the request;
//! 3. re-runs classification and the policy decision itself, with its own interlock reading;
//! 4. writes the audit record as root;
//! 5. starts the unit with `--uid/--gid` of the caller (without systemd, simulation-only
//!    requests run directly after dropping to the caller's uid/gid with no supplementary groups), wiring the caller's stdin/stdout/stderr,
//!    received over the socket with `SCM_RIGHTS`, straight into the unit;
//! 6. stops the unit if the interlock engages (hardware sessions) or the caller disconnects.
//!
//! The client sends only data it is entitled to choose: arguments, working directory, a
//! principal (which can only reduce rights) and allow-listed environment variables.

use crate::capability::classify;
use crate::policy::{decide, Context, Policy};
use crate::sandbox::{self, Kind};
use crate::{audit, interlock, toolchain, EXIT_DENIED, EXIT_UNAVAILABLE};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const DEFAULT_SOCKET: &str = "/run/sephos/tulpa-launcher.sock";
const MAX_REQUEST: usize = 256 * 1024;

pub fn socket_path() -> PathBuf {
    std::env::var_os("SEPHOS_TULPA_SOCKET")
        .map(PathBuf::from)
        .unwrap_or_else(|| DEFAULT_SOCKET.into())
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub principal: String,
    pub args: Vec<String>,
    pub cwd: String,
    pub env: Vec<(String, String)>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct Response {
    pub code: i32,
    pub messages: Vec<String>,
}

// ------------------------------------------------------------------ SCM_RIGHTS plumbing

fn send_with_fds(sock: &UnixStream, data: &[u8], fds: &[RawFd]) -> std::io::Result<()> {
    let mut iov = libc::iovec {
        iov_base: data.as_ptr() as *mut _,
        iov_len: data.len(),
    };
    let fd_bytes = std::mem::size_of_val(fds);
    let space = unsafe { libc::CMSG_SPACE(fd_bytes as u32) } as usize;
    let mut cbuf = vec![0u8; space];
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = cbuf.as_mut_ptr() as *mut _;
    msg.msg_controllen = space as _;
    unsafe {
        let c = libc::CMSG_FIRSTHDR(&msg);
        (*c).cmsg_level = libc::SOL_SOCKET;
        (*c).cmsg_type = libc::SCM_RIGHTS;
        (*c).cmsg_len = libc::CMSG_LEN(fd_bytes as u32) as _;
        std::ptr::copy_nonoverlapping(fds.as_ptr() as *const u8, libc::CMSG_DATA(c), fd_bytes);
        if libc::sendmsg(sock.as_raw_fd(), &msg, libc::MSG_NOSIGNAL) < 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(())
}

fn recv_with_fds(sock: &UnixStream) -> std::io::Result<(Vec<u8>, Vec<OwnedFd>)> {
    let mut buf = vec![0u8; MAX_REQUEST];
    let mut iov = libc::iovec {
        iov_base: buf.as_mut_ptr() as *mut _,
        iov_len: buf.len(),
    };
    let space = unsafe { libc::CMSG_SPACE((3 * std::mem::size_of::<RawFd>()) as u32) } as usize;
    let mut cbuf = vec![0u8; space];
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = cbuf.as_mut_ptr() as *mut _;
    msg.msg_controllen = space as _;
    let n = unsafe { libc::recvmsg(sock.as_raw_fd(), &mut msg, libc::MSG_CMSG_CLOEXEC) };
    if n < 0 {
        return Err(std::io::Error::last_os_error());
    }
    let mut fds = Vec::new();
    unsafe {
        let mut c = libc::CMSG_FIRSTHDR(&msg);
        while !c.is_null() {
            if (*c).cmsg_level == libc::SOL_SOCKET && (*c).cmsg_type == libc::SCM_RIGHTS {
                let payload = (*c).cmsg_len as usize - libc::CMSG_LEN(0) as usize;
                let count = payload / std::mem::size_of::<RawFd>();
                let p = libc::CMSG_DATA(c) as *const RawFd;
                for i in 0..count {
                    fds.push(OwnedFd::from_raw_fd(std::ptr::read_unaligned(p.add(i))));
                }
            }
            c = libc::CMSG_NXTHDR(&msg, c);
        }
    }
    if msg.msg_flags & (libc::MSG_TRUNC | libc::MSG_CTRUNC) != 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "request truncated",
        ));
    }
    buf.truncate(n as usize);
    Ok((buf, fds))
}

/// Kernel-reported credentials of the peer: (pid, uid, gid).
pub fn peer_cred(sock: &UnixStream) -> std::io::Result<(i32, u32, u32)> {
    let mut cred: libc::ucred = unsafe { std::mem::zeroed() };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    let r = unsafe {
        libc::getsockopt(
            sock.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            &mut cred as *mut _ as *mut _,
            &mut len,
        )
    };
    if r != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok((cred.pid, cred.uid, cred.gid))
}

/// Group names of `uid` (primary `gid` plus supplementary memberships) from the account files.
pub fn user_groups(uid: u32, gid: u32, passwd: &str, group: &str) -> Vec<String> {
    let user = passwd.lines().find_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        (f.len() > 2 && f[2].parse::<u32>().ok() == Some(uid)).then(|| f[0].to_string())
    });
    group
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            if f.len() < 4 {
                return None;
            }
            let primary = f[2].parse::<u32>().ok() == Some(gid);
            let member = user
                .as_deref()
                .is_some_and(|u| f[3].split(',').any(|m| m == u));
            (primary || member).then(|| f[0].to_string())
        })
        .collect()
}

// ------------------------------------------------------------------ client

/// Send a request to the launcher. `None` when no launcher socket exists.
pub fn request(socket: &Path, principal: &str, args: &[String]) -> Option<Response> {
    let sock = UnixStream::connect(socket).ok()?;
    let req = Request {
        principal: principal.into(),
        args: args.to_vec(),
        cwd: std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "/".into()),
        env: sandbox::scrubbed_env(principal),
    };
    let mut data = serde_json::to_vec(&req).ok()?;
    data.push(b'\n');
    if let Err(e) = send_with_fds(&sock, &data, &[0, 1, 2]) {
        return Some(Response {
            code: EXIT_UNAVAILABLE,
            messages: vec![format!("launcher: {e}")],
        });
    }
    let mut line = String::new();
    match BufReader::new(&sock).read_line(&mut line) {
        Ok(n) if n > 0 => Some(serde_json::from_str(&line).unwrap_or(Response {
            code: EXIT_UNAVAILABLE,
            messages: vec!["launcher sent an invalid response".into()],
        })),
        _ => Some(Response {
            code: EXIT_UNAVAILABLE,
            messages: vec!["launcher closed the connection".into()],
        }),
    }
}

// ------------------------------------------------------------------ server

fn reply(sock: &UnixStream, r: &Response) {
    let mut line = serde_json::to_vec(r).unwrap_or_default();
    line.push(b'\n');
    let _ = (&*sock).write_all(&line);
}

/// True once the client has hung up (EOF or error on a non-blocking peek).
fn client_gone(sock: &UnixStream) -> bool {
    let mut b = [0u8; 1];
    let n = unsafe {
        libc::recv(
            sock.as_raw_fd(),
            b.as_mut_ptr() as *mut _,
            1,
            libc::MSG_PEEK | libc::MSG_DONTWAIT,
        )
    };
    n == 0 || (n < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::WouldBlock)
}

pub fn handle(sock: UnixStream, policy_path: Option<&Path>) -> Response {
    let fail = |code, m: String| Response {
        code,
        messages: vec![m],
    };
    let (pid, uid, gid) = match peer_cred(&sock) {
        Ok(c) => c,
        Err(e) => return fail(EXIT_DENIED, format!("cannot identify caller: {e}")),
    };
    let (data, mut fds) = match recv_with_fds(&sock) {
        Ok(x) => x,
        Err(e) => return fail(EXIT_DENIED, format!("bad request: {e}")),
    };
    if fds.len() != 3 {
        return fail(
            EXIT_DENIED,
            "request must carry stdin, stdout and stderr".into(),
        );
    }
    let req: Request = match serde_json::from_slice(data.trim_ascii_end()) {
        Ok(r) => r,
        Err(e) => return fail(EXIT_DENIED, format!("bad request: {e}")),
    };
    let cwd = PathBuf::from(&req.cwd);
    if !cwd.is_absolute() || !cwd.is_dir() {
        return fail(
            EXIT_DENIED,
            format!(
                "working directory {:?} is not an absolute directory",
                req.cwd
            ),
        );
    }
    let loaded = match policy_path {
        Some(p) => Policy::load_from(p),
        None => Policy::load(),
    };
    let (policy, policy_file) = match loaded {
        Ok(p) => p,
        Err(e) => return fail(EXIT_DENIED, e),
    };

    let creq = classify(&req.args);
    let physical = creq.caps.iter().any(|c| c.is_physical());
    let groups = user_groups(
        uid,
        gid,
        &std::fs::read_to_string("/etc/passwd").unwrap_or_default(),
        &std::fs::read_to_string("/etc/group").unwrap_or_default(),
    );
    let il = interlock::read(&policy.interlock);
    let systemd = sandbox::use_systemd(&policy, sandbox::systemd_available());
    let ctx = Context {
        interlock_released: il.is_released(),
        interlock_detail: il.detail(),
        in_hw_group: policy
            .hardware
            .require_group
            .as_ref()
            .is_none_or(|g| groups.contains(g)),
        sandbox_available: systemd,
    };
    let d = decide(&policy, &req.principal, &creq, &ctx);
    let base = json!({
        "via": "launcher", "uid": uid, "gid": gid, "pid": pid,
        "principal": req.principal, "command": creq.command, "files": creq.files,
        "needed": creq.caps.iter().map(|c| c.name()).collect::<Vec<_>>(),
        "policy": policy_file.map(|p| p.display().to_string()), "cwd": req.cwd,
    });
    if !d.allowed {
        let mut ev = base;
        ev["event"] = json!("deny");
        ev["reasons"] = json!(d.reasons);
        let _ = audit::append(&policy.audit_log, ev);
        return Response {
            code: EXIT_DENIED,
            messages: d.reasons.iter().map(|r| format!("denied: {r}")).collect(),
        };
    }
    if !systemd && physical {
        return fail(
            EXIT_DENIED,
            "denied: hardware sessions require the systemd sandbox".into(),
        );
    }
    let tc = match toolchain::discover() {
        Ok(t) => t,
        Err(e) => return fail(EXIT_UNAVAILABLE, e.to_string()),
    };
    let env: Vec<(String, String)> = req
        .env
        .into_iter()
        .filter(|(k, _)| sandbox::ENV_ALLOW.contains(&k.as_str()) && k != "PATH")
        .chain([("SEPHOS_PRINCIPAL".to_string(), req.principal.clone())])
        .collect();
    let plan = sandbox::plan_with_env(
        &policy,
        &creq,
        &tc.path,
        &req.args,
        &req.principal,
        &cwd,
        systemd,
        Some((uid, gid)),
        env,
    );
    let mut ev = base;
    ev["event"] = json!("launch");
    ev["tulpa"] = json!(tc.path.display().to_string());
    ev["tulpa_version"] = json!(tc.version.to_string());
    ev["sandbox"] = json!(if plan.kind == Kind::Systemd {
        "systemd"
    } else {
        "none"
    });
    ev["unit"] = json!(plan.unit);
    ev["properties"] = json!(plan.properties);
    if let Err(e) = audit::append(&policy.audit_log, ev) {
        return fail(EXIT_DENIED, format!("denied: audit log unavailable ({e})"));
    }

    let stderr = fds.pop().unwrap();
    let stdout = fds.pop().unwrap();
    let stdin = fds.pop().unwrap();
    let mut cmd = Command::new(&plan.program);
    cmd.args(&plan.args)
        .current_dir(&cwd)
        .stdin(Stdio::from(stdin))
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    if plan.kind == Kind::Direct {
        // No sandbox (simulation only): drop to the caller's identity before exec.
        use std::os::unix::process::CommandExt;
        cmd.env_clear().envs(plan.env.iter().map(|(k, v)| (k, v)));
        if unsafe { libc::geteuid() } == 0 {
            cmd.uid(uid).gid(gid);
            unsafe {
                cmd.pre_exec(|| {
                    if libc::setgroups(0, std::ptr::null()) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
        }
    }
    let code =
        match crate::runner::execute_command(cmd, &plan, &policy, physical, &|| client_gone(&sock))
        {
            Ok(c) => c,
            Err(e) => return fail(EXIT_UNAVAILABLE, e),
        };
    let _ = audit::append(
        &policy.audit_log,
        json!({"event": "exit", "via": "launcher", "uid": uid, "unit": plan.unit, "code": code}),
    );
    Response {
        code,
        messages: vec![],
    }
}

/// Accept connections forever, one thread per request.
pub fn serve(listener: UnixListener, policy_path: Option<PathBuf>) -> ! {
    for conn in listener.incoming() {
        let Ok(sock) = conn else { continue };
        let pp = policy_path.clone();
        std::thread::spawn(move || {
            let s2 = match sock.try_clone() {
                Ok(s) => s,
                Err(_) => return,
            };
            let r = handle(sock, pp.as_deref());
            reply(&s2, &r);
        });
    }
    unreachable!("listener.incoming() never ends")
}

/// Bind the socket: remove a stale one, mode 0660, group `group` if it exists.
pub fn bind(path: &Path, group: Option<&str>) -> std::io::Result<UnixListener> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let _ = std::fs::remove_file(path);
    let l = UnixListener::bind(path)?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o660))?;
    if let Some(g) = group {
        let gid = std::fs::read_to_string("/etc/group").ok().and_then(|etc| {
            etc.lines().find_map(|l| {
                let f: Vec<&str> = l.split(':').collect();
                (f.len() > 2 && f[0] == g)
                    .then(|| f[2].parse::<u32>().ok())
                    .flatten()
            })
        });
        if let Some(gid) = gid {
            let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
            if unsafe { libc::chown(c.as_ptr(), 0, gid) } != 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
    }
    Ok(l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_come_from_account_files() {
        let passwd = "root:x:0:0::/root:/bin/bash\nana:x:1000:1000::/home/ana:/bin/bash\nbo:x:1001:1001::/home/bo:/bin/sh\n";
        let group =
            "root:x:0:\nana:x:1000:\nbo:x:1001:\nsephos-hw:x:990:ana\nsephos-tulpa:x:991:ana,bo\n";
        let mut g = user_groups(1000, 1000, passwd, group);
        g.sort();
        assert_eq!(g, vec!["ana", "sephos-hw", "sephos-tulpa"]);
        assert_eq!(
            user_groups(1001, 1001, passwd, group),
            vec!["bo", "sephos-tulpa"]
        );
        assert!(user_groups(4242, 4242, passwd, group).is_empty());
    }

    #[test]
    fn fds_and_creds_cross_a_socketpair() {
        let (a, b) = UnixStream::pair().unwrap();
        let tmp = std::env::temp_dir().join(format!("sephos-scm-{}", std::process::id()));
        std::fs::write(&tmp, "payload").unwrap();
        let f = std::fs::File::open(&tmp).unwrap();
        send_with_fds(&a, b"{\"x\":1}\n", &[f.as_raw_fd(), 1, 2]).unwrap();
        let (data, fds) = recv_with_fds(&b).unwrap();
        assert_eq!(data, b"{\"x\":1}\n");
        assert_eq!(fds.len(), 3);
        let mut s = String::new();
        use std::io::Read;
        std::fs::File::from(fds.into_iter().next().unwrap())
            .read_to_string(&mut s)
            .unwrap();
        assert_eq!(s, "payload");
        let (_, uid, _) = peer_cred(&b).unwrap();
        assert_eq!(uid, unsafe { libc::getuid() });
    }
}
