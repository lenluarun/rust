use anyhow::{anyhow, Context, Result};
use rustycli_core::stats::JsonLog;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const PAGE: &str = include_str!("dashboard.html");
const INITIAL: &str = r#"{"source":"file","rows":[]}"#;

pub fn show(output: Option<PathBuf>) -> Result<()> {
    let log = JsonLog::local()?;
    let rows = log
        .command_days()
        .with_context(|| format!("reading {}", log.0.display()))?;
    let mut data = serde_json::json!({"source":"local","rows":rows});
    if output.is_none() {
        data["path"] = serde_json::Value::String(log.0.display().to_string());
    }
    // A command name may contain markup. Keep JSON inside its script element.
    let json = serde_json::to_string(&data)?.replace('<', "\\u003c");
    let page = PAGE.replacen(INITIAL, &json, 1);
    let launch = output.is_none();
    let path = output.unwrap_or_else(|| log.0.with_file_name("dashboard.html"));
    if path
        .extension()
        .is_none_or(|v| !v.eq_ignore_ascii_case("html"))
    {
        return Err(anyhow!("choose an output filename ending in .html"));
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(page.as_bytes())?;
    file.persist(&path)
        .with_context(|| format!("writing {}", path.display()))?;
    let path = std::path::absolute(path)?;
    println!("Dashboard saved to {}", path.display());
    if launch {
        if let Err(err) = open::that(&path) {
            eprintln!("Open the saved HTML file in your browser. The system browser launcher reported: {err}");
        }
    }
    Ok(())
}
