//! Asking another program something: start it without a window, talk to it line by line, and be sure that it and everything it started
//! is gone afterwards.
use std::io::{BufRead, BufReader, Error, Read, Result, Write};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::Threading::{WaitForSingleObject, CREATE_NO_WINDOW};

/// More than any answer worth waiting for.
const MOST: u64 = 8 << 20;

/// What to do about a line the program printed.
pub enum Next {
    Listen,
    Say(String),
    /// That was all.
    End,
}

/// Programs that end together. Windows ends them when the last handle is closed, so also if this program dies.
struct Job(HANDLE);
impl Job {
    fn new() -> windows::core::Result<Job> {
        unsafe {
            let j = Job(CreateJobObjectW(None, PCWSTR::null())?);
            let mut i = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(j.0, JobObjectExtendedLimitInformation, &i as *const _ as _, size_of_val(&i) as u32)?;
            Ok(j)
        }
    }
    /// What the program starts from now on belongs to it as well.
    fn take(&self, p: &Child) -> windows::core::Result<()> {
        unsafe { AssignProcessToJobObject(self.0, HANDLE(p.as_raw_handle())) }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Run a program with exactly these arguments, no shell in between, for no longer than `time`. `first` is said to it at once; without it there
/// is nothing for it to read. `true` if it said all it had to.
pub fn talk(exe: &Path, args: &[&str], dir: &Path, time: Duration, first: Option<&str>, mut hear: impl FnMut(&str) -> Next) -> Result<bool> {
    let until = Instant::now() + time;
    let left = || until.saturating_duration_since(Instant::now());
    let job = Job::new().map_err(Error::other)?;
    let mut c = Command::new(exe);
    c.args(args).current_dir(dir).stdin(if first.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut p = c.creation_flags(CREATE_NO_WINDOW.0).spawn()?;
    // Nothing runs that could not be ended.
    if let Err(e) = job.take(&p) {
        let _ = p.kill();
        let _ = p.wait();
        return Err(Error::other(e));
    }
    let (tx, rx) = channel::<Vec<u8>>();
    if let Some(out) = p.stdout.take() {
        crate::util::thread("answer", move || {
            let mut out = BufReader::new(out.take(MOST));
            let mut line = vec![];
            // Ends with the last of the programs that could write here.
            while matches!(out.read_until(b'\n', &mut line), Ok(1..)) && tx.send(std::mem::take(&mut line)).is_ok() {}
        });
    }
    // Some programs end as soon as nobody can say anything more, so this stays open to the end.
    let mut mouth = p.stdin.take();
    let mut say = |t: &str| mouth.as_mut().is_some_and(|m| m.write_all(format!("{t}\n").as_bytes()).is_ok());
    let mut fine = first.is_none_or(&mut say);
    while fine {
        match rx.recv_timeout(left()) {
            Ok(line) => match hear(String::from_utf8_lossy(&line).trim()) {
                Next::Listen => {}
                Next::Say(t) => fine = say(&t),
                Next::End => break,
            },
            Err(RecvTimeoutError::Disconnected) => {
                fine = unsafe { WaitForSingleObject(HANDLE(p.as_raw_handle()), left().as_millis() as u32) }.0 == 0;
                break;
            }
            Err(RecvTimeoutError::Timeout) => fine = false,
        }
    }
    drop(job);
    let _ = p.wait();
    Ok(fine)
}
