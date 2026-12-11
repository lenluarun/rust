use super::{render, Options, Summary};
use crate::branding;
use anyhow::{Context, Result};
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute, queue,
    terminal::{
        self, Clear, ClearType, DisableLineWrap, EnableLineWrap, EnterAlternateScreen,
        LeaveAlternateScreen,
    },
};
use rustycli_core::stats::{CommandDay, JsonLog};
use std::{
    io::{self, Write},
    path::Path,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant, SystemTime},
};
use time::OffsetDateTime;

pub(super) fn size() -> (usize, usize) {
    let (w, h) = terminal::size().unwrap_or((80, 24));
    (usize::from(w.max(1)), usize::from(h.max(1)))
}
pub(super) fn read_log(log: &JsonLog) -> Receiver<io::Result<Vec<CommandDay>>> {
    let log = JsonLog(log.0.clone());
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(log.command_days());
    });
    receiver
}
struct Screen;
impl Screen {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let guard = Self;
        execute!(io::stdout(), EnterAlternateScreen, DisableLineWrap, Hide)?;
        Ok(guard)
    }
}
impl Drop for Screen {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), Show, EnableLineWrap, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}
fn stamp(path: &Path) -> io::Result<Option<(u64, Option<SystemTime>)>> {
    match path.metadata() {
        Ok(m) => Ok(Some((m.len(), m.modified().ok()))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
fn paint(
    summary: &Summary,
    opts: &Options,
    color: bool,
    loading: Option<usize>,
    has_data: bool,
    scroll: &mut usize,
) -> io::Result<()> {
    let (width, height) = size();
    let mut lines = Vec::new();
    if color && width >= 44 && height >= 24 {
        lines.extend(
            branding::banner("rustycli   /   Live stats", "Lenlu Groups")
                .split("\r\n")
                .map(str::to_owned),
        );
    } else {
        lines.push("rustycli   /   Live stats   ·   Lenlu Groups".into());
    }
    if let Some(frame) = loading {
        lines.push(format!(
            "{} Reading local statistics…",
            branding::SPINNER[frame % branding::SPINNER.len()]
        ));
    }
    if has_data {
        lines.extend(render::body(summary, opts, width, color));
    }
    let mut frame = Vec::new();
    queue!(frame, MoveTo(0, 0), Clear(ClearType::All))?;
    *scroll = (*scroll).min(lines.len().saturating_sub(height.saturating_sub(1)));
    for (n, line) in lines
        .iter()
        .skip(*scroll)
        .take(height.saturating_sub(1))
        .enumerate()
    {
        queue!(frame, MoveTo(0, n as u16))?;
        write!(frame, "{line}")?;
    }
    queue!(frame, MoveTo(0, (height - 1) as u16))?;
    write!(frame, "Q quit   R refresh   Tab period   ↑↓ scroll")?;
    let mut out = io::stdout().lock();
    out.write_all(&frame)?;
    out.flush()
}
pub(super) fn show(log: JsonLog, mut opts: Options) -> Result<()> {
    let _screen = Screen::enter()?;
    let color = branding::color_supported();
    let mut rows = Vec::new();
    let mut today = OffsetDateTime::now_utc().date();
    let mut summary = Summary::new(&rows, &opts, today);
    let mut last_stamp = stamp(&log.0)?;
    let mut scroll = 0usize;
    paint(&summary, &opts, color, Some(0), false, &mut scroll)?;
    let mut scan = Some(read_log(&log));
    let mut check = Instant::now();
    let mut tick = 0;
    let mut has_data = false;
    let mut redraw = true;
    loop {
        if let Some(rx) = &scan {
            match rx.try_recv() {
                Ok(result) => {
                    rows = result.with_context(|| format!("reading {}", log.0.display()))?;
                    summary = Summary::new(&rows, &opts, today);
                    scan = None;
                    has_data = true;
                    redraw = true;
                }
                Err(TryRecvError::Empty) => {
                    tick += 1;
                    redraw = true;
                }
                Err(TryRecvError::Disconnected) => anyhow::bail!("local stats reader stopped"),
            }
        }
        if redraw {
            paint(
                &summary,
                &opts,
                color,
                scan.as_ref().map(|_| tick),
                has_data,
                &mut scroll,
            )?;
            redraw = false;
        }
        if event::poll(Duration::from_millis(100))? {
            match event::read()? {
                Event::Resize(_, _) => redraw = true,
                Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
                    KeyCode::Char('q' | 'Q') | KeyCode::Esc => break,
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,
                    KeyCode::Char('r' | 'R') if scan.is_none() => {
                        scan = Some(read_log(&log));
                        redraw = true;
                    }
                    KeyCode::Down => {
                        scroll = scroll.saturating_add(1);
                        redraw = true;
                    }
                    KeyCode::Up => {
                        scroll = scroll.saturating_sub(1);
                        redraw = true;
                    }
                    KeyCode::Home => {
                        scroll = 0;
                        redraw = true;
                    }
                    KeyCode::Tab => {
                        scroll = 0;
                        opts.period = opts.period.next();
                        summary = Summary::new(&rows, &opts, today);
                        redraw = true;
                    }
                    _ => (),
                },
                _ => (),
            }
        }
        if scan.is_none() && check.elapsed() >= Duration::from_secs(2) {
            check = Instant::now();
            let current = stamp(&log.0)?;
            let date = OffsetDateTime::now_utc().date();
            if current != last_stamp || date != today {
                last_stamp = current;
                today = date;
                scan = Some(read_log(&log));
                redraw = true;
            }
        }
    }
    Ok(())
}
