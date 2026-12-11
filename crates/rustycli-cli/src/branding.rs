use crate::mascot::MASCOT;
use rustycli_core::{capture, engine::Stream, profile::Profile};
use std::{
    cell::Cell,
    io::{self, IsTerminal, Write},
    time::Duration,
};
use tokio::process::Child;

pub(crate) const SPINNER: [&str; 8] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧"];
pub(crate) fn color_supported() -> bool {
    #[cfg(windows)]
    let supports_ansi = crossterm::ansi_support::supports_ansi();
    #[cfg(not(windows))]
    let supports_ansi = true;
    supports_ansi
        && std::env::var_os("NO_COLOR").is_none()
        && std::env::var_os("TERM").is_none_or(|t| t != "dumb")
}
pub(crate) fn banner(title: &str, detail: &str) -> String {
    MASCOT
        .split("\r\n")
        .enumerate()
        .map(|(i, row)| match i {
            2 => format!("{row}  \x1b[1;38;5;81m{title}\x1b[0m"),
            3 => format!("{row}  {detail}"),
            _ => row.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("\r\n")
}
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
        && color_supported()
        && crossterm::terminal::size().map_or(true, |(width, _)| width == 0 || width >= 40);
    let visible = Cell::new(false);
    let job = capture::run(child, profile, |s, b| {
        clear(&visible);
        output(s, b)
    });
    tokio::pin!(job);
    let mut animation = tokio::time::interval_at(
        tokio::time::Instant::now() + Duration::from_millis(300),
        Duration::from_millis(120),
    );
    let mut tick = 0;
    let result = loop {
        tokio::select! {
            result = &mut job => break result,
            _ = animation.tick(), if enabled => {
                let mut err=io::stderr().lock();
                if !visible.replace(true) {
                    let _ = write!(err, "{}", banner("rustycli · Lenlu Groups", "Running command…"));
                }
                let _ = write!(err, "\r\x1b[13C{}", SPINNER[tick % SPINNER.len()]);
                let _ = err.flush();
                tick += 1;
            }
        }
    };
    clear(&visible);
    result
}
