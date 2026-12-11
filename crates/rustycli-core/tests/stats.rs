use rustycli_core::{
    engine::Stream,
    stats::{Clock, JsonLog, Record, StatsStore},
    tokens::{ByteCounter, Estimator, TokenCounter},
};
use std::{
    ffi::OsStr,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
struct Fixed;
impl Clock for Fixed {
    fn now(&self) -> SystemTime {
        UNIX_EPOCH
    }
}
#[test]
fn local_log_is_aggregate_only() {
    let dir = tempfile::tempdir().unwrap();
    let log = JsonLog(dir.path().join("runs"));
    assert_eq!(log.report().unwrap().saved, 0);
    let row = Record::new(
        &Fixed,
        OsStr::new("/private/build"),
        50,
        20,
        Duration::from_millis(7),
    );
    log.append(&row).unwrap();
    log.append(&row).unwrap();
    let data = std::fs::read_to_string(&log.0).unwrap();
    assert!(!data.contains("private"));
    let report = log.report().unwrap();
    assert_eq!(report.commands["build"], 60);
    assert_eq!(report.days["1970-01-01"], 60);
}
#[test]
fn unicode_split_across_reads() {
    let mut c = ByteCounter::default();
    for b in "é🌳abc".as_bytes() {
        c.add(Stream::Out, &[*b]);
    }
    assert_eq!(c.total(), Estimator.count("é🌳abc") as u64);
}
#[test]
fn concurrent_writers_append_complete_records() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("runs");
    std::thread::scope(|scope| {
        for _ in 0..4 {
            let path = path.clone();
            scope.spawn(move || {
                let log = JsonLog(path);
                let row = Record::new(&Fixed, OsStr::new("demo"), 3, 2, Duration::ZERO);
                for _ in 0..20 {
                    log.append(&row).unwrap();
                }
            });
        }
    });
    assert_eq!(JsonLog(path).report().unwrap().saved, 80);
}

#[test]
fn dashboard_aggregates_legacy_records_by_day_and_command() {
    let dir = tempfile::tempdir().unwrap();
    let log = JsonLog(dir.path().join("stats.jsonl"));
    assert!(log.command_days().unwrap().is_empty());
    let line = r#"{"timestamp":"2026-12-10T23:15:00-02:00","command":"git","before":10,"after":12,"duration_ms":3}"#;
    std::fs::write(&log.0, format!("{line}\n{line}\n")).unwrap();
    let rows = log.command_days().unwrap();
    assert_eq!(rows.len(), 1);
    let r = &rows[0];
    assert_eq!(r.day, "2026-12-11");
    assert_eq!(r.command, "git");
    assert_eq!((r.runs, r.before, r.after), (2, 20, 24));
}
