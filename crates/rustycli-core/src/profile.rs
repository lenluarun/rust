//! Declarative command matchers and ordered line filters.
use serde::Deserialize;
use std::{ffi::OsString, path::Path};

/// One named set of command selectors and rules.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    /// Name accepted by `run --profile`.
    pub name: String,
    /// Command basename optionally followed by one literal subcommand.
    #[serde(rename = "match")]
    pub commands: Vec<String>,
    /// Patterns tested on the original line with terminal colors removed.
    #[serde(default)]
    pub always_keep: Vec<String>,
    /// Shared output allowance, measured in estimated tokens.
    pub max_output_tokens: usize,
    /// Rules applied in declaration order.
    #[serde(default)]
    pub rules: Vec<Rule>,
}
/// A single operation or a combined head and tail window.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum Rule {
    /// Select an operation by its TOML key.
    Op(Operation),
    /// Keep first and last lines in one operation.
    Window(Window),
}
/// Streaming head and tail selection. At least one bound is required.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    /// First lines to retain.
    pub head: Option<usize>,
    /// Last lines to retain.
    pub tail: Option<usize>,
}
/// Supported scalar rules.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    /// Discard matching lines.
    DropLinesMatching(String),
    /// Discard lines which do not match.
    KeepLinesMatching(String),
    /// Condense adjacent matching lines on one stream.
    CollapseRepeated(String),
    /// Keep the first of adjacent duplicates.
    DedupeConsecutive(bool),
    /// Remove ANSI control sequences.
    StripAnsi(bool),
    /// Limit a line to this many Unicode scalar values including the ellipsis.
    TruncateLine(usize),
    /// Append a diagnostic count summary to stderr.
    Summarize(String),
}
/// Normalize an executable for matching and privacy-preserving statistics.
pub fn basename(program: &std::ffi::OsStr) -> String {
    let name = Path::new(program)
        .file_name()
        .unwrap_or(program)
        .to_string_lossy();
    if name.to_ascii_lowercase().ends_with(".exe") {
        name[..name.len() - 4].to_owned()
    } else {
        name.into_owned()
    }
}
impl Profile {
    /// Specificity of the strongest matching selector (wildcard, tool, tool + verb).
    pub fn score(&self, name: &str, args: &[OsString]) -> Option<usize> {
        self.commands
            .iter()
            .filter_map(|selector| {
                let mut words = selector.split_whitespace();
                match (words.next(), words.next()) {
                    (Some("*"), None) => Some(0),
                    (Some(tool), None) if tool == name => Some(1),
                    (Some(tool), Some(verb))
                        if tool == name && args.first().is_some_and(|s| s == verb) =>
                    {
                        Some(2)
                    }
                    _ => None,
                }
            })
            .max()
    }
}
