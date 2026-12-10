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
