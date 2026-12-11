<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/lenlu-groups/lenlu-groups-lockup-mono.svg">
    <img src="assets/lenlu-groups/lenlu-groups-lockup.svg" width="172" alt="Lenlu Groups">
  </picture>
</p>

# rustycli

A local Rust CLI for developers who feed command output to coding agents or CI
logs. Run the command you already use. rustycli removes repetitive progress,
retains protected diagnostics, and returns the child's exit code.

## A measured example

The included Cargo build fixture contains six lines and **55 estimated tokens**.

```text
   Compiling proc-macro2 v1.0.95
   Compiling unicode-ident v1.0.18
   Compiling quote v1.0.40
   Compiling syn v2.0.101
   Compiling sample v0.1.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.42s
```

With the `cargo-build` profile, the output takes **18 estimated tokens**, a 67% reduction.

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.42s
```

Reproduce the measurement from a Unix checkout with
`rustycli run --stats --profile cargo-build -- cat crates/rustycli-core/tests/fixtures/cargo/cargo-build-success.txt`.
The `test` command below replays the same fixture on all supported platforms.

## Install

### Windows x64

[Download the Windows ZIP](https://github.com/lenluarun/rust/releases/latest/download/rustycli-x86_64-pc-windows-msvc.zip).
Choose **Extract All**. Open the extracted folder, right-click the folder
background, and choose **Open in Terminal**. In PowerShell, use the leading
`.\` to run the executable in this folder.

```powershell
.\rustycli.exe --version
.\rustycli.exe run --stats -- .\rustycli.exe --help
.\rustycli.exe dashboard
```

The first command prints the version, the second records a run, and the third
opens the stats dashboard in your browser. You can also double-click **Open
dashboard.cmd** in the extracted folder. For a fresh snapshot, open it again
after running more commands.

### View stats in your terminal

![Terminal stats from five example runs](docs/terminal-stats.svg)

In the extracted Windows folder, double-click **Open terminal stats.cmd** to
open the live terminal dashboard. In PowerShell, you can also use:

```powershell
.\rustycli.exe stats
.\rustycli.exe stats --watch
.\rustycli.exe stats --period week --command git
.\rustycli.exe stats --json | ConvertFrom-Json
```

The Lenlu Groups mascot appears while rustycli reads the local log on a color
terminal. The report shows original and filtered volume, net savings, reduction,
run count, commands ranked by savings, and up to seven active UTC dates.
Negative savings indicate output expansion. `--period` accepts `all`, `today`,
`week` (7 days), or `month` (30 days). `--top N` sets the command table length.
JSON includes every matching command and day.

Live mode checks for log changes every two seconds. Press **Tab** to cycle
periods, **R** to refresh, **↑/↓** to scroll, **Home** to return to the top,
and **Q**, **Esc**, or **Ctrl+C** to return to your shell.
Use `--plain` for plain text. Redirection selects plain output automatically.
Running `rustycli` by itself in a terminal opens the one-time report.

### macOS, Linux and Cargo

With stable Rust and Cargo installed, build the CLI from GitHub.

```sh
cargo install --locked --git https://github.com/lenluarun/rust.git rustycli-cli
rustycli --version
```

From a local checkout, use `cargo install --locked --path crates/rustycli-cli`.
For prebuilt binaries, tagged releases publish archives named
`rustycli-<target>.tar.gz` or `rustycli-<target>.zip`. Choose the archive for
your OS and architecture, extract it, and put `rustycli` or `rustycli.exe` on
your PATH. [GitHub Releases](https://github.com/lenluarun/rust/releases)

## Quick start

```sh
rustycli run --stats -- cargo build
rustycli run -- git status
rustycli run --raw -- npm test
rustycli profiles
rustycli init
rustycli test cargo-build crates/rustycli-core/tests/fixtures/cargo/cargo-build-success.txt
rustycli report
```

| Command | Behavior |
| --- | --- |
| `run [--profile NAME] [--raw] [--stats] -- PROGRAM [ARGS...]` | Pass arguments directly, keep stdout and stderr distinct, and return the child status. A missing executable returns 127. |
| `init [--global]` | Write a starter TOML file containing all built-ins. An existing file is preserved. |
| `profiles` | List effective profiles and selectors. |
| `test PROFILE FILE` | Preview successful-exit filtering on a saved transcript. The file is treated as stdout. |
| `stats [--watch] [--period RANGE] [--command NAME] [--top N] [--plain or --json]` | View local token savings and command rankings in the terminal. |
| `report [--path]` | Print net savings, or locate your stats JSONL file. |
| `dashboard [--output FILE.html]` | Open a browser dashboard, or save a self-contained HTML snapshot. |
| `hook install bash\|zsh\|fish` | Print functions for git, cargo, npm, pytest and docker. Review and copy the desired functions into your shell configuration. |
| `completions SHELL` | Generate shell completion code for Bash, Zsh, Fish, Elvish or PowerShell. |
| `man` | Write the roff manual to stdout. Use `rustycli man > rustycli.1` to save it. |

## View stats from another installation

Download [the standalone dashboard](https://github.com/lenluarun/rust/releases/latest/download/rustycli-dashboard.html),
open the HTML file in your browser, and choose **Open stats file**. Existing
JSONL logs work, including logs from rustycli 0.1.0. In Windows, paste
`%LOCALAPPDATA%\rustycli\stats.jsonl` into the file picker. In newer versions
`rustycli report --path` prints the exact location on each platform.

The dashboard reads files locally and displays activity by UTC date.
Reopen the dashboard from the CLI, or choose the
log file again, to include newer runs. When a report is empty, try the wrapped
help command above and check that the active configuration enables statistics.

## Profiles and configuration

The built-ins cover git status/log/diff/push/pull, cargo build/test/clippy, npm
install/test, pytest, docker build/ps, and a generic fallback. Selectors match
the executable basename and an optional literal first argument. Flags before
the subcommand can change automatic selection. Use `--profile` to select explicitly.

Configuration precedence runs from built-ins to global config to
`.rustycli.toml` in the current working directory. A matching name replaces the
entire profile. More specific selectors win, with later definitions breaking ties.
The global path is `rustycli/config.toml` under the platform config directory
(e.g. `~/.config` on Linux). `init --global` prints the resolved path.

### Write a profile

Put this in `.rustycli.toml`, save a transcript to `build.txt`, and run
`rustycli test local-build build.txt`. The selector below overrides the built-in
Cargo build match.

```toml
[stats]
enabled = false

[[profiles]]
name = "local-build"
match = ["cargo build"]
always_keep = ['(?i)\b(error|warning|failed|panicked)\b', '^\s*--> ']
max_output_tokens = 1200
rules = [
  { strip_ansi = true },
  { drop_lines_matching = '^\s*Compiling ' },
  { collapse_repeated = '^\s*Downloading ' },
  { dedupe_consecutive = true },
  { head = 50, tail = 12 },
  { summarize = "{errors} error lines, {warnings} warning lines" },
]
```

| Rule | Effect |
| --- | --- |
| `drop_lines_matching`, `keep_lines_matching` | Apply a Rust regex to each line as it reaches this stage. |
| `collapse_repeated` | Replace two or more adjacent matching lines from the same stream with `... N similar lines`. Retain isolated matches. |
| `head`, `tail` | Keep the first or last N lines. Set both in one table for their union. A zero bound is valid. |
| `dedupe_consecutive` | Keep one copy of adjacent identical lines from the same stream. |
| `strip_ansi` | Remove ANSI CSI sequences and terminated OSC sequences. |
| `truncate_line` | Limit ordinary lines to N Unicode scalar values, including the ellipsis. |
| `summarize` | Append a summary on stderr. `{errors}` and `{warnings}` count input lines containing common diagnostic words. |

Rules run in declaration order. Protected patterns match original lines with
ANSI colors removed. Protected text survives trimming, truncation and deduplication.
A failed run additionally protects the two observed lines on either side of a
protected diagnostic. Head/tail windows apply to the observed sequence across
both streams. The minimum budget is 16 estimated tokens. The engine reserves
12 for a budget omission marker. Protected diagnostics and their failure context
can exceed the budget. A profile can contain up to 64 rules and 1,024 total tail slots.

## Privacy

The executable operates offline. A child retains its own network behavior.
Aggregate logging is on by default. Use `[stats]` with `enabled = false` to
disable persistence. `--stats` can still print the measurement for that run.

The JSONL fields are `timestamp` (UTC), `command` (executable basename),
`before` and `after` (estimated tokens), and `duration_ms`. Arguments,
working directories and output are excluded. The file lives at
`rustycli/stats.jsonl` under the local data directory, e.g.
`${XDG_DATA_HOME:-~/.local/share}` on Linux or `%LOCALAPPDATA%` on Windows.
Delete the log to reset the report. Concurrent writers take a file lock.

## FAQ and limitations

**When does output appear?** Filtered runs drain both pipes concurrently into a
private temporary file, then replay completed lines after the exit status is
known. This allows conservative failure handling and recovery from filter
errors. Temporary disk use scales with the transcript and staged output.
`--raw` streams immediately and preserves bytes. The branded loader appears on
an interactive stderr after 300 ms and clears before output. `NO_COLOR` disables it.

**What about interactive commands?** Recognized editors, shells, pagers and
other interactive invocations inherit terminal handles when stdin is a TTY.
Use `--raw` for an unrecognized prompt or terminal UI. Fully inherited streams
provide no token measurements. Separate pipes offer no global write-order
guarantee. rustycli uses observed arrival and completed-line order.

**What information is lost?** Git log hides author/date metadata. Git diff hides
unchanged context. Docker ps keeps a head/tail sample on large listings.
Filtered lines use UTF-8 with replacement and normalized newlines. A line larger
than 64 KiB triggers byte-for-byte replay of the entire captured run. Choose
`--raw` for binary protocols, complete inventories and scripts that parse output.

**How accurate are the counts?** The default estimate is one token per four
Unicode scalar values, rounded per stream. The byte-stream counter approximates
malformed UTF-8. Actual model tokenizers, languages and source formats differ.

**What does the benchmark measure?** Criterion measures profile compilation and
filtering 10,000 Cargo build lines. Process startup, capture, disk I/O and
terminal rendering are outside the timed loop. Run
`cargo bench -p rustycli-core --bench filtering` on your hardware.

## Project

The workspace contains the `rustycli-core` library and the `rustycli-cli` binary
crate. Both use Rust 2021. The code is available under MIT or Apache-2.0.
[Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Roadmap](ROADMAP.md)

---

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/lenlu-groups/lenlu-groups-lockup-mono.svg">
    <img src="assets/lenlu-groups/lenlu-groups-lockup.svg" width="136" alt="Lenlu Groups">
  </picture><br>
  rustycli by Lenlu Groups
</p>
