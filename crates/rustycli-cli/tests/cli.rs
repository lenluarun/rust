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
