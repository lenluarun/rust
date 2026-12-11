use assert_cmd::cargo::cargo_bin_cmd;
use predicates::str::contains;

#[test]
fn missing_command() {
    cargo_bin_cmd!("rustycli")
        .args(["run", "--", "unlikely-rustycli-fixture-456"])
        .assert()
        .code(127)
        .stderr(contains("command not found"));
}
#[cfg(unix)]
#[test]
fn preserves_bytes_and_status() {
    cargo_bin_cmd!("rustycli")
        .args([
            "run",
            "--raw",
            "--",
            "sh",
            "-c",
            "printf 'out'; printf 'err' >&2; exit 23",
        ])
        .assert()
        .code(23)
        .stdout("out")
        .stderr("err");
}
#[test]
fn invalid_config_rejected_before_spawn() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(".rustycli.toml"), "[[bad").unwrap();
    cargo_bin_cmd!("rustycli")
        .current_dir(dir.path())
        .args(["run", "--", "unused"])
        .assert()
        .code(1)
        .stderr(contains(".rustycli.toml"));
}
#[test]
fn starter_preview_and_user_profile() {
    let dir = tempfile::tempdir().unwrap();
    cargo_bin_cmd!("rustycli")
        .current_dir(dir.path())
        .arg("init")
        .assert()
        .success();
    cargo_bin_cmd!("rustycli")
        .current_dir(dir.path())
        .arg("init")
        .assert()
        .failure();
    std::fs::write(
        dir.path().join(".rustycli.toml"),
        "[[profiles]]\nname='custom'\nmatch=['demo']\nmax_output_tokens=80\nrules=[{head=1}]",
    )
    .unwrap();
    std::fs::write(dir.path().join("out"), "one\ntwo").unwrap();
    cargo_bin_cmd!("rustycli")
        .current_dir(dir.path())
        .args(["test", "custom", "out"])
        .assert()
        .success()
        .stdout("one\n");
    cargo_bin_cmd!("rustycli")
        .current_dir(dir.path())
        .arg("profiles")
        .assert()
        .success()
        .stdout(contains("custom\tdemo"));
}
#[test]
fn generated_shell_and_man_output() {
    for (args, expected) in [
        (vec!["hook", "install", "bash"], "git()"),
        (vec!["hook", "install", "fish"], "function git"),
        (vec!["completions", "zsh"], "#compdef"),
        (vec!["man"], ".TH"),
    ] {
        cargo_bin_cmd!("rustycli")
            .args(args)
            .assert()
            .success()
            .stdout(contains(expected));
    }
}
#[cfg(windows)]
#[test]
fn preserves_windows_exit_status() {
    cargo_bin_cmd!("rustycli")
        .args(["run", "--", "cmd.exe", "/D", "/C", "exit", "/B", "23"])
        .assert()
        .code(23);
}
#[cfg(unix)]
#[test]
fn filtering_preserves_failed_status_and_streams() {
    let dir = tempfile::tempdir().unwrap();
    cargo_bin_cmd!("rustycli")
        .env("XDG_DATA_HOME", dir.path())
        .args([
            "run",
            "--stats",
            "--",
            "sh",
            "-c",
            "printf 'ready\\n'; printf 'fatal: no input\\n' >&2; exit 42",
        ])
        .assert()
        .code(42)
        .stdout("ready\n")
        .stderr(contains("fatal: no input\nrustycli:"));
}

#[test]
fn dashboard_exports_without_browser_and_report_locates_log() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("dashboard.html");
    cargo_bin_cmd!("rustycli")
        .args(["dashboard", "--output"])
        .arg(&file)
        .assert()
        .success();
    let html = std::fs::read_to_string(file).unwrap();
    assert!(html.contains("<title>Stats dashboard"));
    assert!(html.contains(r#""source":"local""#));
    cargo_bin_cmd!("rustycli")
        .args(["report", "--path"])
        .assert()
        .success()
        .stdout(contains("stats.jsonl"));
}

#[test]
fn stats_json_and_plain_are_pipe_friendly() {
    let missing = "rustycli-absent-command-test-830182";
    let result = cargo_bin_cmd!("rustycli")
        .args(["stats", "--command", missing, "--json"])
        .output()
        .unwrap();
    assert!(result.status.success());
    let summary: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(summary["totals"]["runs"], 0);
    assert_eq!(summary["command"], missing);
    let result = cargo_bin_cmd!("rustycli")
        .args(["stats", "--command", missing])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(!result.stdout.contains(&0x1b));
    cargo_bin_cmd!("rustycli")
        .args(["stats", "--watch"])
        .assert()
        .failure()
        .stderr(contains("interactive terminal"));
}
