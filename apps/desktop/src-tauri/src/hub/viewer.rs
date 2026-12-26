//! What came from a hub was made by others, perhaps to do harm. So a second process of the app reads
//! it and lays out its pages. That can be ended at any time, and whatever happens there, the app
//! itself goes on.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use personafix_core::language::Names;
use personafix_core::say;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;
use tokio::sync::Semaphore;

use super::client::error;
use super::snapshot;
use crate::commands::sheets::Preview;
use crate::error::AppError;
use crate::pages::Paper;

/// With this the app is only the second process.
pub const ARGUMENT: &str = "--lay-out-pages-of-a-hub";
/// The largest characters take a few seconds.
const MOST_TIME: Duration = Duration::from_secs(20);
#[cfg(any(target_os = "linux", windows))]
const MOST_MEMORY: usize = 1536 << 20;
/// More than any preview.
const MOST_ANSWER: u64 = 256 << 20;

#[derive(Serialize, Deserialize)]
pub struct Wanted {
    pub content: String,
    pub language: String,
    /// Of the game data, in that language.
    pub names: Names,
    pub paper: Paper,
}

type Answer = Result<Preview, AppError>;

static PROGRAM: OnceLock<PathBuf> = OnceLock::new();

/// For tests, whose own program isn't the app.
pub fn use_program(path: PathBuf) {
    let _ = PROGRAM.set(path);
}

fn ended() -> AppError {
    let said = say!(
        "The app gave up on this character: its pages take too much time or memory. It may be \
         damaged, or made to do harm"
    );
    error("hub_too_much", said)
}

/// One at a time. Whoever drops this ends it.
pub async fn pages(wanted: &Wanted) -> Answer {
    static ONE: Semaphore = Semaphore::const_new(1);
    let _one = ONE.acquire().await;
    let input = serde_json::to_vec(wanted)?;
    let program = match PROGRAM.get() {
        Some(path) => path.clone(),
        None if cfg!(test) => return here(input).await,
        None => std::env::current_exe()?,
    };
    let mut command = Command::new(program);
    command.arg(ARGUMENT);
    let output = run(command, &input, MOST_TIME).await?;
    serde_json::from_slice::<Answer>(&output).map_err(|_| ended())?
}

async fn run(mut command: Command, input: &[u8], most: Duration) -> Result<Vec<u8>, AppError> {
    use std::process::Stdio;
    command.stdin(Stdio::piped()).stdout(Stdio::piped());
    command.kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    let cannot = |why: &dyn std::fmt::Display| {
        let why = why.to_string();
        AppError::validation(say!(
            "The pages can't be made: {why}. Start the app again",
            why
        ))
    };
    let mut child = command.spawn().map_err(|e| cannot(&e))?;
    let (Some(mut to), Some(from)) = (child.stdin.take(), child.stdout.take()) else {
        return Err(cannot(&"it can't be spoken with"));
    };
    let talk = async {
        let send = async {
            // If it ends before it has read all, its answer shows that.
            let _ = to.write_all(input).await;
            drop(to);
        };
        let mut output = vec![];
        let mut from = from.take(MOST_ANSWER);
        let ((), heard) = tokio::join!(send, from.read_to_end(&mut output));
        heard?;
        let status = child.wait().await?;
        Ok::<_, std::io::Error>((status, output))
    };
    match tokio::time::timeout(most, talk).await {
        Ok(Ok((status, output))) if status.success() => Ok(output),
        Ok(Err(e)) => Err(cannot(&e)),
        Ok(Ok(_)) | Err(_) => Err(ended()),
    }
}

/// The same without a second process.
async fn here(input: Vec<u8>) -> Answer {
    let work = move || {
        let mut output = vec![];
        work(&input[..], &mut output).map(|()| output)
    };
    let done = tokio::task::spawn_blocking(work).await;
    let output = done.map_err(|e| AppError::validation(e.to_string()))??;
    serde_json::from_slice::<Answer>(&output)?
}

fn work(mut input: impl Read, mut output: impl Write) -> std::io::Result<()> {
    let mut wanted = vec![];
    input.read_to_end(&mut wanted)?;
    let wanted: Wanted = serde_json::from_slice(&wanted)?;
    let answer: Answer = snapshot::pages(wanted);
    serde_json::to_writer(&mut output, &answer)?;
    output.flush()
}

/// What the second process does. Whether it worked.
pub fn is_done() -> bool {
    // If the app is gone, nobody ends this.
    std::thread::spawn(|| {
        std::thread::sleep(MOST_TIME + Duration::from_secs(5));
        std::process::exit(1);
    });
    if let Err(why) = limit_memory() {
        eprintln!("Memory can't be limited: {why}");
        return false;
    }
    // The first thread has little room on Windows.
    let worker = std::thread::Builder::new().stack_size(16 << 20);
    let worker = worker.spawn(|| work(std::io::stdin(), std::io::stdout()));
    matches!(worker.map(|w| w.join()), Ok(Ok(Ok(()))))
}

#[cfg(target_os = "linux")]
fn limit_memory() -> std::io::Result<()> {
    use rustix::process::{Resource, Rlimit, setrlimit};
    let most = |n: usize| Rlimit {
        current: Some(n as u64),
        maximum: Some(n as u64),
    };
    // No picture of the memory on the disk either, when it ends.
    setrlimit(Resource::Core, most(0))?;
    Ok(setrlimit(Resource::Data, most(MOST_MEMORY))?)
}

#[cfg(windows)]
fn limit_memory() -> std::io::Result<()> {
    use windows_sys::Win32::System::Diagnostics::Debug::{
        SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION,
        JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags =
        JOB_OBJECT_LIMIT_PROCESS_MEMORY | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
    limits.ProcessMemoryLimit = MOST_MEMORY;
    let size = std::mem::size_of_val(&limits) as u32;
    // SAFETY: `limits` is what this kind of information is, and lives until the call is over. The
    // job stays open until the process ends.
    let done = unsafe {
        // No window that tells of the end.
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        let kind = JobObjectExtendedLimitInformation;
        !job.is_null()
            && SetInformationJobObject(job, kind, (&raw const limits).cast(), size) != 0
            && AssignProcessToJobObject(job, GetCurrentProcess()) != 0
    };
    match done {
        true => Ok(()),
        false => Err(std::io::Error::last_os_error()),
    }
}

/// macOS has no such limit. There is still the one for the time.
#[cfg(not(any(target_os = "linux", windows)))]
fn limit_memory() -> std::io::Result<()> {
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn shell(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    async fn after(script: &str) -> Result<Vec<u8>, AppError> {
        // Larger than what waits in a pipe.
        run(shell(script), &[b'a'; 1 << 20], Duration::from_millis(500)).await
    }

    #[tokio::test]
    async fn whatever_happens_there_the_app_goes_on() {
        assert_eq!(after("cat").await.unwrap().len(), 1 << 20);
        // Much later the script would end by itself.
        for bad in ["exec sleep 5", "kill -9 $$", "exit 3", "cat; exit 1", "yes"] {
            let started = std::time::Instant::now();
            assert_eq!(after(bad).await.unwrap_err().kind, "hub_too_much", "{bad}");
            assert!(started.elapsed().as_secs() < 4, "{bad}");
        }
        let nothing = Command::new("/nowhere/at/all");
        let error = run(nothing, b"", MOST_TIME).await.unwrap_err();
        assert!(error.message.contains("can't be made"), "{}", error.message);
    }

    /// Closing the view drops the work.
    #[tokio::test]
    async fn it_ends_when_nobody_waits_any_more() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("late");
        let script = format!("sleep 1; echo > '{}'", file.display());
        let work = run(shell(&script), b"", MOST_TIME);
        let soon = Duration::from_millis(200);
        assert!(tokio::time::timeout(soon, work).await.is_err());
        tokio::time::sleep(Duration::from_millis(1500)).await;
        assert!(!file.exists());
    }
}
