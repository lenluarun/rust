//! Child process execution and platform exit conventions.
use std::{
    ffi::{OsStr, OsString},
    io,
    process::{ExitStatus, Stdio},
};
use thiserror::Error;
use tokio::process::{Child, Command};

/// An error starting or communicating with a child.
#[derive(Error, Debug)]
pub enum RunError {
    /// The executable could not be located.
    #[error("command not found: {0}")]
    Missing(String),
    /// An operating system operation failed.
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Process creation boundary. Arguments are passed to the OS as separate values.
pub trait CommandRunner {
    /// Spawn a child with inherited stdin and optionally piped output.
    fn spawn(&self, program: &OsStr, args: &[OsString], capture: bool) -> Result<Child, RunError>;
}

/// Default local process runner.
pub struct SystemRunner;
impl CommandRunner for SystemRunner {
    fn spawn(&self, program: &OsStr, args: &[OsString], capture: bool) -> Result<Child, RunError> {
        let path = which::which(program).unwrap_or_else(|_| program.into());
        let mut cmd = Command::new(path);
        cmd.args(args).kill_on_drop(true);
        if capture {
            cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
        }
        cmd.spawn().map_err(|err| {
            if err.kind() == io::ErrorKind::NotFound {
                RunError::Missing(program.to_string_lossy().into_owned())
            } else {
                err.into()
            }
        })
    }
}
/// Wait for a foreground child. Terminal interrupts reach its foreground group.
/// The wrapper keeps waiting to collect the child's own interrupt status.
pub async fn wait(child: &mut Child) -> io::Result<i32> {
    loop {
        tokio::select! {
            status = child.wait() => return status.map(exit_code),
            result = tokio::signal::ctrl_c() => {result?;}
        }
    }
}
/// Translate a process status using the shell convention for Unix signals.
pub fn exit_code(status: ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        status
            .code()
            .unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
    }
    #[cfg(not(unix))]
    {
        status.code().unwrap_or(1)
    }
}
