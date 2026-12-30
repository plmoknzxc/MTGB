//! Tiny Linux-only executable. Preserve Unity's existing one-process-per-table
//! stdio/exit/kill contract without mapping the full card catalog a second time.
use std::{
    env, fs,
    io::{self, BufRead, Write},
    os::{
        linux::net::SocketAddrExt,
        unix::net::{SocketAddr, UnixStream},
    },
    thread,
    time::{Duration, Instant},
};
fn main() -> io::Result<()> {
    let file = env::args_os().nth(1).expect("missing start file");
    let config = fs::read(file)?;
    let addr = SocketAddr::from_abstract_name(
        env::var("MTGB_SA_HOST")
            .expect("missing address")
            .as_bytes(),
    )?;
    let start = Instant::now();
    let mut socket = loop {
        match UnixStream::connect_addr(&addr) {
            Ok(s) => break s,
            Err(_) if start.elapsed() < Duration::from_secs(5) => {
                thread::sleep(Duration::from_millis(20))
            }
            Err(e) => return Err(e),
        }
    };
    socket.write_all(&u32::try_from(config.len()).unwrap().to_le_bytes())?;
    socket.write_all(&config)?;
    drop(config);
    let mut to_worker = socket.try_clone()?;
    thread::spawn(move || {
        let _ = io::copy(&mut io::stdin().lock(), &mut to_worker);
        let _ = to_worker.shutdown(std::net::Shutdown::Write);
    });
    let mut input = io::BufReader::new(socket);
    let mut out = io::stdout().lock();
    let mut line = Vec::new();
    loop {
        line.clear();
        if input.read_until(b'\n', &mut line)? == 0 {
            return Err(io::Error::other("SA worker disconnected"));
        }
        if line == b"@worker-done\n" {
            return Ok(());
        }
        out.write_all(&line)?;
        out.flush()?;
    }
}
