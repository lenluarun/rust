use anyhow::Result;
use clap::{Parser, Subcommand};
use rustycli_core::runner::{self, CommandRunner, RunError, SystemRunner};
use rustycli_core::stats::{JsonLog, Record, StatsStore, SystemClock};
use rustycli_core::{capture, config, engine::Stream, profile::basename};
use std::time::Instant;
use std::{
    ffi::OsString,
    io::{self, IsTerminal, Write},
};

#[derive(Parser)]
#[command(
    name = "rustycli",
    version,
    about = "Condense developer command output",
    after_help = "rustycli by Lenlu Groups"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}
#[derive(Subcommand)]
enum Commands {
    /// Show net token savings per command and per UTC day.
    Report,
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
    match cli.command {
        Commands::Report => {
            let r = JsonLog::local()?.report()?;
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
            let r = capture::run(&mut child, selected, output).await?;
            if stats {
                eprintln!("rustycli: {} → {} estimated tokens", r.before, r.after);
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
