use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

#[cfg(windows)]
mod windows;

const PROCESS_POLL: Duration = Duration::from_millis(5);

#[derive(Default)]
pub(crate) struct Cancellation(AtomicBool);

impl Cancellation {
    pub(crate) fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

pub(super) enum Output {
    Success(Vec<u8>),
    Failed,
    TimedOut,
}

pub(super) struct ProcessBudget<'a> {
    deadline: Instant,
    cancellation: &'a Cancellation,
}

impl<'a> ProcessBudget<'a> {
    pub(super) fn new(timeout: Duration, cancellation: &'a Cancellation) -> Self {
        Self {
            deadline: Instant::now() + timeout,
            cancellation,
        }
    }

    pub(super) fn expired(&self) -> bool {
        self.cancellation.is_cancelled() || Instant::now() >= self.deadline
    }

    pub(super) fn run(&self, command: &mut Command, output_limit: usize) -> Output {
        if self.expired() {
            return Output::TimedOut;
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        let Ok((mut child, _job)) = windows::spawn_in_job(command) else {
            return Output::Failed;
        };
        #[cfg(not(windows))]
        let Ok(mut child) = command.spawn() else {
            return Output::Failed;
        };
        let Some(mut stdout) = child.stdout.take() else {
            terminate(&mut child);
            return Output::Failed;
        };
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let mut kept = Vec::new();
            let mut chunk = [0; 8192];
            // Drain the pipe even after reaching the cap so the subprocess can finish.
            loop {
                match stdout.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        let retain = n.min(output_limit.saturating_sub(kept.len()));
                        kept.extend_from_slice(&chunk[..retain]);
                    }
                    Err(_) => return,
                }
            }
            let _ = sender.send(kept);
        });

        loop {
            if self.expired() {
                terminate(&mut child);
                return Output::TimedOut;
            }
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break,
                Ok(Some(_)) => return Output::Failed,
                Ok(None) => std::thread::sleep(PROCESS_POLL),
                Err(_) => {
                    terminate(&mut child);
                    return Output::Failed;
                }
            }
        }

        while !self.expired() {
            let remaining = self.deadline.saturating_duration_since(Instant::now());
            match receiver.recv_timeout(remaining.min(PROCESS_POLL)) {
                Ok(bytes) if !self.expired() => return Output::Success(bytes),
                Ok(_) => break,
                Err(RecvTimeoutError::Disconnected) => return Output::Failed,
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
        terminate(&mut child);
        Output::TimedOut
    }
}

fn terminate(child: &mut Child) {
    #[cfg(unix)]
    {
        let pid = child.id();
        if pid > 1 {
            let pgid = format!("-{pid}");
            let _ = Command::new("kill")
                .args(["-s", "KILL", "--", &pgid])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}
