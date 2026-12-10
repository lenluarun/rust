use crate::mascot::MASCOT;
use rustycli_core::{capture, engine::Stream, profile::Profile};
use std::{
    cell::Cell,
    io::{self, IsTerminal, Write},
    time::Duration,
};
use tokio::process::Child;

/// Clear the six terminal rows before the first child output is rendered.
fn clear(visible: &Cell<bool>) {
    if visible.replace(false) {
        let mut stderr = io::stderr().lock();
        let _ = write!(stderr, "\r\x1b[2K{}", "\x1b[1A\r\x1b[2K".repeat(5));
    }
}
pub async fn run(
    child: &mut Child,
    profile: Option<&Profile>,
    mut output: impl FnMut(Stream, &[u8]) -> io::Result<()>,
) -> io::Result<capture::Outcome> {
    let enabled = profile.is_some()
        && io::stderr().is_terminal()
        && std::env::var_os("NO_COLOR").is_none()
        && std::env::var_os("TERM").is_none_or(|t| t != "dumb");
    let visible = Cell::new(false);
    let job = capture::run(child, profile, |s, b| {
        clear(&visible);
        output(s, b)
    });
    tokio::pin!(job);
    let result = tokio::select! {
        result=&mut job=>result,
        _=tokio::time::sleep(Duration::from_millis(300)),if enabled=>{
            let _=write!(io::stderr().lock(),"{MASCOT}");visible.set(true);job.await
        }
    };
    clear(&visible);
    result
}
