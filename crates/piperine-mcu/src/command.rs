//! The program `piperine-mcu`: `runner <library>` runs a firmware in a process of its own, `size <elf> --limits <file>` holds
//! an ELF to a chip's limits, `limits <records>` prints the table of a run.

use std::process::ExitCode;

pub mod limits_table;
pub mod runner;
pub mod size;

/// What the program was asked to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProgramCommand {
    /// Run the firmware of a library, its link on the standard input of the process.
    Runner {
        /// The library.
        library: String,
    },
    /// The sections of an ELF against the limits of a chip.
    Size {
        /// The ELF.
        elf: String,
        /// The limits file of the chip.
        limits: String,
    },
    /// The table of limits of a run.
    Limits {
        /// The file of the stream `limits`.
        records: String,
    },
}

impl ProgramCommand {
    /// How the program is called.
    pub const USAGE: &'static str = "piperine-mcu runner <library> | size <elf> --limits <file> | limits <records>";

    /// The command of `arguments`, the program's name left out; the error is the usage.
    pub fn parse(arguments: &[String]) -> Result<ProgramCommand, String> {
        let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
        match words.as_slice() {
            ["runner", library] => Ok(ProgramCommand::Runner { library: library.to_string() }),
            ["size", elf, "--limits", file] => Ok(ProgramCommand::Size { elf: elf.to_string(), limits: file.to_string() }),
            ["limits", records] => Ok(ProgramCommand::Limits { records: records.to_string() }),
            _ => Err(format!("usage: {}", ProgramCommand::USAGE)),
        }
    }

    /// Does it, with its output on the standard output and its error on the standard error.
    pub fn run(&self) -> ExitCode {
        let done = match self {
            ProgramCommand::Runner { library } => runner::FirmwareRunner::run(library.as_ref()),
            ProgramCommand::Size { elf, limits } => size::ElfSize::table(elf.as_ref(), limits.as_ref()).map(|table| print!("{table}")),
            ProgramCommand::Limits { records } => limits_table::LimitsTable::of_records(records.as_ref()).map(|table| print!("{table}")),
        };
        match done {
            Ok(()) => ExitCode::SUCCESS,
            Err(reason) => {
                eprintln!("piperine-mcu: {reason}");
                ExitCode::FAILURE
            }
        }
    }
}
