//! Private, append-only local run statistics and UTC daily aggregates.
use crate::profile::basename;
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs::{self, OpenOptions},
    io::{self, BufRead, BufReader, Seek, SeekFrom, Write},
    path::PathBuf,
    time::{Duration, SystemTime},
};
use time::OffsetDateTime;

/// Wall-clock boundary for recording runs.
pub trait Clock {
    /// Return the current wall-clock instant.
    fn now(&self) -> SystemTime;
}
/// Operating system wall clock.
pub struct SystemClock;
impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}
/// Only these fields are serialized. Command identity is an executable basename.
#[derive(Debug, Serialize, Deserialize)]
pub struct Record {
    #[serde(with = "time::serde::rfc3339")]
    timestamp: OffsetDateTime,
    command: String,
    before: u64,
    after: u64,
    duration_ms: u64,
}
impl Record {
    /// Construct a record from aggregate measurements.
    pub fn new(
        clock: &impl Clock,
        program: &OsStr,
        before: u64,
        after: u64,
        duration: Duration,
    ) -> Self {
        Self {
            timestamp: clock.now().into(),
            command: basename(program),
            before,
            after,
            duration_ms: duration.as_millis().min(u64::MAX as u128) as u64,
        }
    }
}
/// Aggregated net token savings, including expansion caused by summaries.
#[derive(Default)]
pub struct Report {
    /// Total net estimated savings.
    pub saved: i128,
    /// Savings by command basename.
    pub commands: BTreeMap<String, i128>,
    /// Savings by UTC date.
    pub days: BTreeMap<String, i128>,
}
/// Statistics storage boundary.
pub trait StatsStore {
    /// Append a completed run.
    fn append(&self, record: &Record) -> io::Result<()>;
    /// Aggregate records without buffering the log.
    fn report(&self) -> io::Result<Report>;
}
/// JSONL storage at a user-configurable path.
pub struct JsonLog(pub PathBuf);
impl JsonLog {
    /// Resolve the platform-specific per-user log.
    pub fn local() -> io::Result<Self> {
        directories::BaseDirs::new()
            .map(|d| Self(d.data_local_dir().join("rustycli/stats.jsonl")))
            .ok_or_else(|| io::Error::other("user data directory unavailable"))
    }
}
impl StatsStore for JsonLog {
    fn append(&self, record: &Record) -> io::Result<()> {
        if let Some(dir) = self.0.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut options = OpenOptions::new();
        // Windows file locking requires a generic read/write handle.
        // Seeking under the exclusive lock serializes concurrent appends.
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&self.0)?;
        FileExt::lock_exclusive(&file)?;
        let mut bytes = serde_json::to_vec(record)?;
        bytes.push(b'\n');
        let original_len = file.seek(SeekFrom::End(0))?;
        if let Err(e) = file.write_all(&bytes) {
            file.set_len(original_len)?;
            return Err(e);
        }
        Ok(())
    }
    fn report(&self) -> io::Result<Report> {
        let mut report = Report::default();
        let f = match fs::File::open(&self.0) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(report),
            Err(e) => return Err(e),
        };
        FileExt::lock_shared(&f)?;
        for (n, line) in BufReader::new(f).lines().enumerate() {
            let r: Record = serde_json::from_str(&line?).map_err(|e| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("invalid stats record on line {}: {e}", n + 1),
                )
            })?;
            let diff = i128::from(r.before) - i128::from(r.after);
            report.saved += diff;
            *report.commands.entry(r.command).or_default() += diff;
            *report
                .days
                .entry(r.timestamp.date().to_string())
                .or_default() += diff;
        }
        Ok(report)
    }
}
