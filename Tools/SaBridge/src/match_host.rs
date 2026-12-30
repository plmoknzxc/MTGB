//! Linux-only. No client data enters the single-threaded parent. Each accepted
//! connection gets a separate process, pipes and copy-on-write catalog.
use std::{
    env, fs,
    io::{self, Read, Write},
    os::{
        fd::AsRawFd,
        linux::net::SocketAddrExt,
        unix::net::{SocketAddr, UnixListener, UnixStream},
    },
    time::Duration,
};

extern "C" {
    fn fork() -> i32;
    fn dup2(from: i32, to: i32) -> i32;
    fn getppid() -> i32;
    fn waitpid(pid: i32, status: *mut i32, opts: i32) -> i32;
    fn kill(pid: i32, sig: i32) -> i32;
    fn poll(fds: *mut PollFd, n: usize, timeout: i32) -> i32;
}
#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

fn play(mut socket: UnixStream) -> Result<(), Box<dyn std::error::Error>> {
    socket.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut size = [0; 4];
    socket.read_exact(&mut size)?;
    let n = u32::from_le_bytes(size) as usize;
    if n == 0 || n > 16 * 1024 * 1024 {
        return Err("invalid start size".into());
    }
    let mut config = vec![0; n];
    socket.read_exact(&mut config)?;
    socket.set_read_timeout(None)?;
    // The child never takes commands from the supervisor's stdin.
    let fd = socket.as_raw_fd();
    if unsafe { dup2(fd, 0) < 0 || dup2(fd, 1) < 0 } {
        return Err(io::Error::last_os_error().into());
    }
    crate::wire::run_config(std::str::from_utf8(&config)?)?;
    io::stdout().flush()?;
    socket.write_all(b"@worker-done\n")?;
    Ok(())
}

pub fn serve() -> io::Result<()> {
    // A random, per-server abstract address disappears automatically at exit.
    // Require the launcher on the other end to be a child of this Unity server.
    let unity = unsafe { getppid() };
    let addr = SocketAddr::from_abstract_name(
        env::var("MTGB_SA_HOST")
            .expect("missing address")
            .as_bytes(),
    )?;
    let listener = UnixListener::bind_addr(&addr)?;
    listener.set_nonblocking(true)?;
    crate::practice::prepare_host();
    if fs::read_dir("/proc/self/task")?.count() != 1 {
        return Err(io::Error::other("multi-threaded SA host"));
    }
    let mut active: Vec<(i32, UnixStream)> = Vec::new();
    loop {
        let mut events = vec![PollFd {
            fd: listener.as_raw_fd(),
            events: 1,
            revents: 0,
        }];
        // POLLHUP even if the worker is stuck and no longer consuming input.
        events.extend(active.iter().map(|(_, s)| PollFd {
            fd: s.as_raw_fd(),
            events: 0,
            revents: 0,
        }));
        let rc = unsafe { poll(events.as_mut_ptr(), events.len(), 500) };
        if rc < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return Err(io::Error::last_os_error());
        }
        let stopping = unsafe { getppid() } != unity;
        for i in (0..active.len()).rev() {
            let pid = active[i].0;
            // WNOHANG. Only this thread reaps, so an unreaped pid cannot be reused.
            let status = unsafe { waitpid(pid, std::ptr::null_mut(), 1) };
            if status == pid {
                active.swap_remove(i);
            } else if status == 0 && (stopping || events[i + 1].revents & 0x18 != 0) {
                unsafe {
                    kill(pid, 9);
                }
                // Close hung peer to avoid repeated POLLHUP while reaping.
                if unsafe { waitpid(pid, std::ptr::null_mut(), 0) } == pid {
                    active.swap_remove(i);
                }
            }
        }
        if stopping {
            return Ok(());
        }
        if events[0].revents & 1 == 0 {
            continue;
        }
        let (stream, _) = match listener.accept() {
            Ok(s) => s,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
                ) =>
            {
                continue
            }
            Err(e) => return Err(e),
        };
        if !same_server(&stream, unity) {
            continue;
        }
        // SAFETY: the supervisor never starts threads or retains player state.
        // Close every inherited peer in the child before reading its first byte.
        match unsafe { fork() } {
            -1 => eprintln!("SA fork failed: {}", io::Error::last_os_error()),
            0 => {
                drop(active);
                drop(listener);
                if let Err(e) = play(stream) {
                    eprintln!("SA session failed: {e}");
                    std::process::exit(1);
                }
                std::process::exit(0);
            }
            pid => active.push((pid, stream)),
        }
    }
}

fn same_server(stream: &UnixStream, unity: i32) -> bool {
    // Linux SO_PEERCRED returns struct ucred { pid_t pid; uid_t uid; gid_t gid; }.
    extern "C" {
        fn getsockopt(fd: i32, level: i32, opt: i32, cred: *mut [u32; 3], len: *mut u32) -> i32;
        fn geteuid() -> u32;
    }
    let mut cred = [0; 3];
    let mut size = 12;
    if unsafe { getsockopt(stream.as_raw_fd(), 1, 17, &mut cred, &mut size) } != 0
        || size != 12
        || cred[1] != unsafe { geteuid() }
    {
        return false;
    }
    fs::read_to_string(format!("/proc/{}/status", cred[0])).is_ok_and(|s| {
        s.lines().any(|l| {
            l.strip_prefix("PPid:")
                .is_some_and(|n| n.trim().parse() == Ok(unity))
        })
    })
}
