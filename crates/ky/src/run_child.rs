use std::{
    io,
    process::{Command, ExitStatus},
};

#[cfg(unix)]
pub fn run(command: &mut Command) -> io::Result<ExitStatus> {
    use signal_hook::{
        consts::{SIGINT, SIGTERM},
        flag,
        low_level::unregister,
    };
    use std::{
        os::unix::process::ExitStatusExt,
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        },
        time::Duration,
    };
    // The CLI may receive a signal directly from its editor or a supervisor.
    let signal = Arc::new(AtomicUsize::new(0));
    let interrupt = flag::register_usize(SIGINT, signal.clone(), SIGINT as usize)?;
    let result = (|| {
        let terminate = flag::register_usize(SIGTERM, signal.clone(), SIGTERM as usize)?;
        let result = (|| {
            let mut child = command.spawn()?;
            // Short commands finish during startup. Back off for servers and
            // other long-lived children while keeping signal handling responsive.
            let mut delay = Duration::from_micros(250);
            loop {
                if let Some(status) = child.try_wait()? {
                    return Ok(match status.signal() {
                        Some(n) => ExitStatus::from_raw((128 + n) << 8),
                        None => status,
                    });
                }
                let n = signal.load(Ordering::Relaxed);
                if n != 0 {
                    let _ = child.kill();
                    child.wait()?;
                    return Ok(ExitStatus::from_raw((128 + n as i32) << 8));
                }
                std::thread::sleep(delay);
                delay = (delay * 2).min(Duration::from_millis(20));
            }
        })();
        unregister(terminate);
        result
    })();
    unregister(interrupt);
    result
}

#[cfg(not(unix))]
pub fn run(command: &mut Command) -> io::Result<ExitStatus> {
    command.status()
}
