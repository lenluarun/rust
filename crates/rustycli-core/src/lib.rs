//! Run developer tools with their original arguments and exit status.
//!
//! Use [`runner::SystemRunner`] to launch processes on the local machine.
//!
//! Select a built-in profile, feed it lines, and flush its delayed output.
//!
//! ```
//! use rustycli_core::{config::{Config, LocalFiles}, engine::{Engine, Line, Stream}};
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let config = Config::load(&LocalFiles, &[])?;
//! let profile = config.select(None, "cargo", &["build".into()])?;
//! let mut engine = Engine::new(profile, false)?;
//! let mut output = Vec::new();
//! let mut collect = |line: Line| { output.push(line.text); Ok(()) };
//! engine.push(Line::new(Stream::Err, "   Compiling demo v1.0.0".into()), &mut collect)?;
//! engine.push(Line::new(Stream::Err, "error: missing input".into()), &mut collect)?;
//! engine.finish(&mut collect)?;
//! assert_eq!(output, ["error: missing input"]);
//! # Ok(()) }
//! ```
#![warn(missing_docs)]
pub mod capture;
pub mod config;
pub mod engine;
pub mod profile;
pub mod runner;
pub mod stats;
pub mod tokens;
