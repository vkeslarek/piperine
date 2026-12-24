//! The program `piperine-mcu`; its commands are `piperine_mcu::command`.

use std::process::ExitCode;

use piperine_mcu::command::ProgramCommand;

/// Runs the command of the arguments, or prints how it is used.
fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match ProgramCommand::parse(&arguments) {
        Ok(command) => command.run(),
        Err(usage) => {
            eprintln!("{usage}");
            ExitCode::FAILURE
        }
    }
}
