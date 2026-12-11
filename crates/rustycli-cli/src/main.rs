mod branding;
mod dashboard;
mod mascot;
mod terminal;
use anyhow::Result;
use clap::CommandFactory;
use clap::{Parser, Subcommand};
use rustycli_core::runner::{self, CommandRunner, RunError, SystemRunner};
use rustycli_core::stats::{JsonLog, Record, StatsStore, SystemClock};
use rustycli_core::{capture, config, engine::Stream, profile::basename};
use std::time::Instant;
use std::{
    ffi::OsString,
    io::{self, IsTerminal, Write},
};
use std::{fs::File, path::PathBuf};

#[derive(Parser)]
#[command(
    name = "rustycli",
    version,
    about = "Condense developer command output",
    after_help = "rustycli by Lenlu Groups"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}
#[derive(Subcommand)]
enum Commands {
    /// Show a terminal stats dashboard, optionally with live updates.
    Stats(terminal::Options),
    /// Write a starter configuration with all built-in profiles.
    Init {
        #[arg(long)]
        global: bool,
    },
    /// List profiles and their command selectors.
    Profiles,
    /// Apply a named profile to a saved output file.
    Test { profile: String, file: PathBuf },
    /// Print shell integration snippets for review.
    Hook {
        #[command(subcommand)]
        action: Hook,
    },
    /// Generate a shell completion script.
    Completions { shell: clap_complete::Shell },
    /// Print the roff manual page.
    Man,
    /// Show net token savings per command and per UTC day.
    Report {
        /// Print the resolved stats log location.
        #[arg(long)]
        path: bool,
    },
    /// Open an offline browser dashboard from your local stats log.
    Dashboard {
        /// Save an HTML snapshot here without opening a browser.
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Execute a program and preserve its exit status.
    Run {
        #[arg(long)]
        raw: bool,
        /// Print estimated token counts on stderr.
        #[arg(long)]
        stats: bool,
        #[arg(long)]
        profile: Option<String>,
        #[arg(last=true,required=true,num_args=1..)]
        command: Vec<OsString>,
    },
}
#[derive(Subcommand)]
enum Hook {
    /// Print command wrappers for a shell.
    Install { shell: HookShell },
}
#[derive(Clone, clap::ValueEnum)]
enum HookShell {
    Bash,
    Zsh,
    Fish,
}
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let result = execute(Cli::parse()).await;
    let code = match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("rustycli: {e:#}");
            if matches!(e.downcast_ref(), Some(RunError::Missing(_))) {
                127
            } else {
                1
            }
        }
    };
    std::process::exit(code);
}
async fn execute(cli: Cli) -> Result<i32> {
    let command = match cli.command {
        Some(command) => command,
        None if io::stdout().is_terminal() => Commands::Stats(Default::default()),
        None => {
            Cli::command().print_help()?;
            return Ok(2);
        }
    };
    match command {
        Commands::Stats(options) => {
            terminal::show(options)?;
            Ok(0)
        }
        Commands::Init { global } => {
            println!("Created {}", config::init(global)?.display());
            Ok(0)
        }
        Commands::Profiles => {
            for p in config::current()?.profiles {
                println!("{}\t{}", p.name, p.commands.join(", "));
            }
            Ok(0)
        }
        Commands::Test { profile, file } => {
            let cfg = config::current()?;
            capture::preview(
                File::open(file)?,
                cfg.select(Some(&profile), "", &[])?,
                output,
            )?;
            Ok(0)
        }
        Commands::Completions { shell } => {
            clap_complete::generate(shell, &mut Cli::command(), "rustycli", &mut io::stdout());
            Ok(0)
        }
        Commands::Man => {
            clap_mangen::Man::new(Cli::command()).render(&mut io::stdout())?;
            Ok(0)
        }
        Commands::Hook {
            action: Hook::Install { shell },
        } => {
            for tool in ["git", "cargo", "npm", "pytest", "docker"] {
                match shell {
                    HookShell::Bash | HookShell::Zsh => {
                        println!("{tool}() {{ command rustycli run -- {tool} \"$@\"; }}")
                    }
                    HookShell::Fish => {
                        println!("function {tool}\n    command rustycli run -- {tool} $argv\nend")
                    }
                }
            }
            Ok(0)
        }
        Commands::Dashboard { output } => {
            dashboard::show(output)?;
            Ok(0)
        }
        Commands::Report { path } => {
            let log = JsonLog::local()?;
            if path {
                println!("{}", log.0.display());
                return Ok(0);
            }
            if io::stdout().is_terminal() {
                terminal::show(Default::default())?;
                return Ok(0);
            }
            let r = log.report()?;
            if r.days.is_empty() {
                println!("No runs recorded yet. Wrap a command with rustycli run --stats -- PROGRAM, then run rustycli dashboard.");
                println!("Stats file: {}", log.0.display());
                return Ok(0);
            }
            println!("Net estimated tokens saved  {}", r.saved);
            for (label, group) in [("Command", r.commands), ("UTC day", r.days)] {
                println!("\n{label}");
                for (key, n) in group {
                    println!("{key}\t{n}");
                }
            }
            Ok(0)
        }
        Commands::Run {
            command,
            raw,
            profile,
            stats,
        } => {
            let name = basename(&command[0]);
            if io::stdin().is_terminal() && (raw || runner::interactive(&name, &command[1..])) {
                if stats {
                    eprintln!("rustycli: token counts unavailable for inherited terminal streams");
                }
                let mut child = SystemRunner.spawn(&command[0], &command[1..], false)?;
                return Ok(runner::wait(&mut child).await?);
            }
            let cfg = match config::current() {
                Ok(c) => Some(c),
                Err(_) if raw => None,
                Err(e) => return Err(e.into()),
            };
            let selected = if raw {
                None
            } else {
                cfg.as_ref()
                    .map(|c| c.select(profile.as_deref(), &name, &command[1..]))
                    .transpose()?
            };
            let start = Instant::now();
            let mut child = SystemRunner.spawn(&command[0], &command[1..], true)?;
            let r = branding::run(&mut child, selected, output).await?;
            if stats {
                if io::stderr().is_terminal() && branding::color_supported() {
                    let saved = i128::from(r.before) - i128::from(r.after);
                    eprintln!("\x1b[1;38;5;81mrustycli\x1b[0m  {} → {} estimated tokens   ·   {saved} saved   ·   {:.2}s",r.before,r.after,start.elapsed().as_secs_f64());
                } else {
                    eprintln!("rustycli: {} → {} estimated tokens", r.before, r.after);
                }
            }
            if stats && cfg.as_ref().is_some_and(|c| !c.stats) {
                eprintln!("rustycli: local logging is disabled by [stats] enabled = false");
            }
            if cfg.is_some_and(|c| c.stats) {
                let row = Record::new(
                    &SystemClock,
                    &command[0],
                    r.before,
                    r.after,
                    start.elapsed(),
                );
                if let Err(e) = JsonLog::local().and_then(|log| log.append(&row)) {
                    if stats {
                        eprintln!("rustycli: saving statistics: {e}");
                    }
                }
            }
            Ok(r.code)
        }
    }
}
fn output(s: Stream, b: &[u8]) -> io::Result<()> {
    match s {
        Stream::Out => {
            let mut w = io::stdout().lock();
            w.write_all(b)?;
            w.flush()
        }
        Stream::Err => io::stderr().lock().write_all(b),
    }
}
