//! `ReplLine`: one line of the shell, read.

/// One line of the shell.
#[derive(Debug, Clone, PartialEq)]
pub enum ReplLine {
    /// `open <run>`.
    Open(String),
    /// `set <path>=<value>`.
    Set {
        /// The param's path.
        path: String,
        /// The value as written.
        value: String,
    },
    /// `run`.
    Run,
    /// `continue <stop>`.
    Continue(f64),
    /// `print <path>`.
    Print(String),
    /// `info`.
    Info,
    /// `quit`.
    Quit,
    /// An empty line, or one that starts with `#`.
    Nothing,
}

impl ReplLine {
    /// The command of `line`; the `Err` is the message of a line that names no command or lacks its argument, listing
    /// the commands.
    pub fn read(_line: &str) -> Result<ReplLine, String> {
        Err("reading a line of the shell is not built yet (cli-packages T36)".to_string())
    }
}
