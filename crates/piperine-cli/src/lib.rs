//! # piperine-cli
//!
//! The command line: a shell over `piperine-api` (MD-20). It parses the arguments with `clap`'s
//! builder interface, calls the host library, lays out the text a user reads and returns an
//! exit code. Every rule that decides what a user sees lives in `piperine-api`.
//!
//! - [`cli`]: the command tree, its parse into one [`cli::Invocation`] and its execution.
//! - [`commands`]: one struct per command.
//! - [`exit`]: the exit codes.
//! - `interrupt`: what an interrupt of the terminal does to the run of the command.
//! - [`render`]: the text a user reads: tables, numbers, record lines and failures.
//!
//! Data path: `Cli` → `Invocation` → a command of `commands` → `CliExit`.

#![deny(missing_docs)]

pub mod cli;
pub mod commands;
pub mod exit;
mod interrupt;
pub mod render;

pub use cli::{Cli, Invocation};
pub use exit::CliExit;
