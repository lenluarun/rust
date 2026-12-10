use anyhow::Result;
use clap::{Parser, Subcommand};
use rustycli_core::runner::{self, CommandRunner, RunError, SystemRunner};
use rustycli_core::{capture, config, engine::Stream, profile::basename};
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
    /// Execute a program and preserve its exit status.
    Run {
        #[arg(long)]
        raw: bool,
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
        Commands::Run {
            command,
            raw,
            profile,
        } => {
            let name = basename(&command[0]);
            let passthrough =
                raw || io::stdin().is_terminal() && runner::interactive(&name, &command[1..]);
            if passthrough {
                let mut child = SystemRunner.spawn(&command[0], &command[1..], false)?;
                return Ok(runner::wait(&mut child).await?);
            }
            let cfg = config::current()?;
            let selected = cfg.select(profile.as_deref(), &name, &command[1..])?;
            let mut child = SystemRunner.spawn(&command[0], &command[1..], true)?;
            Ok(capture::run(&mut child, selected, output).await?)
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
