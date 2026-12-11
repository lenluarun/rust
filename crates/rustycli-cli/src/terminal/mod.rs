//! Terminal entry points share the browser dashboard's UTC command/day measurements.
mod render;
mod watch;

use crate::branding;
use anyhow::{bail, Context, Result};
use clap::{Args, ValueEnum};
use rustycli_core::stats::{CommandDay, JsonLog};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    io::{self, IsTerminal, Write},
    num::NonZeroUsize,
    time::Duration,
};
use time::{Date, OffsetDateTime};

#[derive(Args)]
pub(crate) struct Options {
    /// Limit statistics to a trailing UTC date range.
    #[arg(long, value_enum, default_value = "all")]
    period: Period,
    /// Include only this executable basename.
    #[arg(long)]
    command: Option<String>,
    /// Maximum number of ranked commands to display.
    #[arg(long, default_value = "5")]
    top: NonZeroUsize,
    /// Refresh while new commands are recorded. Q exits.
    #[arg(long,conflicts_with_all=["json","plain"])]
    watch: bool,
    /// Emit machine-readable totals and breakdowns.
    #[arg(long, conflicts_with = "plain")]
    json: bool,
    /// Use plain text, including on interactive terminals.
    #[arg(long)]
    plain: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            period: Period::All,
            command: None,
            top: NonZeroUsize::new(5).unwrap_or(NonZeroUsize::MIN),
            watch: false,
            json: false,
            plain: false,
        }
    }
}
#[derive(Clone, Copy, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
enum Period {
    All,
    Today,
    Week,
    Month,
}
impl Period {
    fn days(self) -> Option<i64> {
        match self {
            Self::All => None,
            Self::Today => Some(1),
            Self::Week => Some(7),
            Self::Month => Some(30),
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::All => "All time",
            Self::Today => "Today (UTC)",
            Self::Week => "Last 7 UTC days",
            Self::Month => "Last 30 UTC days",
        }
    }
    fn next(self) -> Self {
        match self {
            Self::All => Self::Today,
            Self::Today => Self::Week,
            Self::Week => Self::Month,
            Self::Month => Self::All,
        }
    }
}
#[derive(Default, Serialize, Copy, Clone)]
struct Totals {
    runs: u128,
    before: u128,
    after: u128,
    saved: i128,
}
impl Totals {
    fn add(&mut self, row: &CommandDay) {
        self.runs += u128::from(row.runs);
        self.before += u128::from(row.before);
        self.after += u128::from(row.after);
        self.saved += i128::from(row.before) - i128::from(row.after);
    }
    fn reduction(&self) -> String {
        if self.before == 0 {
            return "n/a".into();
        }
        format!("{:.1}%", 100.0 * self.saved as f64 / self.before as f64)
    }
}
#[derive(Serialize)]
struct Summary {
    period: Period,
    command: Option<String>,
    totals: Totals,
    commands: BTreeMap<String, Totals>,
    days: BTreeMap<String, Totals>,
}
impl Summary {
    fn new(rows: &[CommandDay], options: &Options, today: Date) -> Self {
        let mut summary = Self {
            period: options.period,
            command: options.command.clone(),
            totals: Totals::default(),
            commands: BTreeMap::new(),
            days: BTreeMap::new(),
        };
        let end = today.to_string();
        let start = options.period.days().map(|days| {
            today
                .saturating_sub(time::Duration::days(days - 1))
                .to_string()
        });
        for row in rows {
            if options
                .command
                .as_ref()
                .is_some_and(|command| command != &row.command)
                || start
                    .as_ref()
                    .is_some_and(|start| row.day < *start || row.day > end)
            {
                continue;
            }
            summary.totals.add(row);
            summary
                .commands
                .entry(row.command.clone())
                .or_default()
                .add(row);
            summary.days.entry(row.day.clone()).or_default().add(row);
        }
        summary
    }
}
pub(crate) fn show(options: Options) -> Result<()> {
    let log = JsonLog::local()?;
    let tty = io::stdout().is_terminal();
    let capable = std::env::var_os("TERM").is_none_or(|t| t != "dumb");
    if options.watch {
        if !(tty && capable && io::stdin().is_terminal()) {
            bail!("stats --watch needs an interactive terminal. Use rustycli stats for a single report.")
        }
        return watch::show(log, options);
    }
    let rich = tty && capable && !options.plain && !options.json && branding::color_supported();
    let mut stdout = io::stdout().lock();
    if rich {
        writeln!(
            stdout,
            "{}",
            branding::banner("rustycli   /   Stats", "Lenlu Groups")
        )?;
        stdout.flush()?;
    }
    let rows = if rich {
        write!(
            stdout,
            "  {} Reading local statistics…",
            branding::SPINNER[0]
        )?;
        stdout.flush()?;
        let rx = watch::read_log(&log);
        let mut tick = 0;
        let result = loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(result) => break result,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    tick += 1;
                    write!(
                        stdout,
                        "\r  {} Reading local statistics…",
                        branding::SPINNER[tick % branding::SPINNER.len()]
                    )?;
                    stdout.flush()?;
                }
                Err(e) => break Err(io::Error::other(e)),
            }
        };
        write!(stdout, "\r\x1b[2K")?;
        stdout.flush()?;
        result
    } else {
        log.command_days()
    }
    .with_context(|| format!("reading {}", log.0.display()))?;
    let summary = Summary::new(&rows, &options, OffsetDateTime::now_utc().date());
    if options.json {
        serde_json::to_writer_pretty(&mut stdout, &summary)?;
        writeln!(stdout)?;
    } else {
        let width = if tty { watch::size().0 } else { 80 };
        if !rich {
            writeln!(stdout, "rustycli   /   Stats   ·   Lenlu Groups")?;
        }
        for line in render::body(&summary, &options, width, rich) {
            writeln!(stdout, "{line}")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekly_filter_includes_six_prior_days_and_preserves_expansion() {
        let row = |day: &str, command: &str| CommandDay {
            day: day.to_owned(),
            command: command.to_owned(),
            runs: 1,
            before: 10,
            after: 15,
        };
        let rows = [
            row("2026-12-04", "cargo"),
            row("2026-12-05", "cargo"),
            row("2026-12-11", "cargo"),
            row("2026-12-12", "cargo"),
            row("2026-12-11", "git"),
        ];
        let opts = Options {
            period: Period::Week,
            command: Some("cargo".into()),
            ..Default::default()
        };
        let date = Date::from_calendar_date(2026, time::Month::December, 11).unwrap();
        let report = Summary::new(&rows, &opts, date);
        assert_eq!(report.totals.runs, 2);
        assert_eq!(report.totals.saved, -10);
        assert_eq!(report.totals.reduction(), "-50.0%");
        assert_eq!(report.days.len(), 2);
    }
}
