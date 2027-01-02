//! `ReplLine`: one line of the shell, read.

use piperine_api::FastChoice;

/// The commands of the shell, as the message of a line that is none of them lists them.
const COMMANDS: &str = "the commands are `open <run>`, `set <path>=<value>`, `fast <seconds>|on|off`, `run`, `continue [<stop>]`, `print <path>`, `info` and `quit`";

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
    /// `fast <seconds>`, `fast on` or `fast off`, before `run`.
    Fast(FastChoice),
    /// `run`.
    Run,
    /// `continue <stop>`, or `continue` alone: go on to the run's own stop.
    Continue(Option<f64>),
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
    pub fn read(line: &str) -> Result<ReplLine, String> {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            return Ok(ReplLine::Nothing);
        }
        let (word, rest) = line.split_once(char::is_whitespace).map_or((line, ""), |(word, rest)| (word, rest.trim()));
        match word {
            "open" => ReplLine::argument(word, "a run name", rest).map(ReplLine::Open),
            "set" => ReplLine::set(rest),
            "fast" => ReplLine::fast(rest),
            "run" => ReplLine::alone(word, rest, ReplLine::Run),
            "continue" => ReplLine::stop(rest),
            "print" => ReplLine::argument(word, "a path", rest).map(ReplLine::Print),
            "info" => ReplLine::alone(word, rest, ReplLine::Info),
            "quit" => ReplLine::alone(word, rest, ReplLine::Quit),
            _ => Err(ReplLine::refused(&format!("`{word}` is no command"))),
        }
    }

    /// `why`, then the commands.
    fn refused(why: &str) -> String {
        format!("{why}: {COMMANDS}")
    }

    /// The argument of `word`, which is `what` and must be there.
    fn argument(word: &str, what: &str, rest: &str) -> Result<String, String> {
        if rest.is_empty() {
            return Err(ReplLine::refused(&format!("`{word}` needs {what}")));
        }
        Ok(rest.to_string())
    }

    /// `command`, which takes no argument.
    fn alone(word: &str, rest: &str, command: ReplLine) -> Result<ReplLine, String> {
        if rest.is_empty() { Ok(command) } else { Err(ReplLine::refused(&format!("`{word}` takes no argument"))) }
    }

    /// `set`: the path and the value of `rest`, split at the last `=` as `--param` is.
    fn set(rest: &str) -> Result<ReplLine, String> {
        let parts = rest.rsplit_once('=').map(|(path, value)| (path.trim(), value.trim()));
        match parts {
            Some((path, value)) if !path.is_empty() && !value.is_empty() => Ok(ReplLine::Set { path: path.to_string(), value: value.to_string() }),
            _ => Err(ReplLine::refused("`set` needs <path>=<value>")),
        }
    }

    /// `fast`: `on`, `off` or a fast step in seconds.
    fn fast(rest: &str) -> Result<ReplLine, String> {
        let choice = match rest {
            "on" => FastChoice::On,
            "off" => FastChoice::Off,
            _ => FastChoice::Step(rest.parse().map_err(|_| ReplLine::refused("`fast` takes `on`, `off` or a number of seconds"))?),
        };
        Ok(ReplLine::Fast(choice))
    }

    /// `continue`: the stop, a number of seconds, when one is given.
    fn stop(rest: &str) -> Result<ReplLine, String> {
        if rest.is_empty() {
            return Ok(ReplLine::Continue(None));
        }
        rest.parse::<f64>().map(|stop| ReplLine::Continue(Some(stop))).map_err(|_| ReplLine::refused("`continue` takes a number of seconds"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The message of a line that is refused.
    struct RefusedLine;

    impl RefusedLine {
        fn of(line: &str) -> String {
            match ReplLine::read(line) {
                Err(message) => message,
                Ok(read) => panic!("`{line}` was read as {read:?}"),
            }
        }
    }

    #[test]
    fn each_command_is_read() {
        let cases = [
            ("open step", ReplLine::Open("step".into())),
            ("set r1.r=2000", ReplLine::Set { path: "r1.r".into(), value: "2000".into() }),
            ("run", ReplLine::Run),
            ("fast on", ReplLine::Fast(FastChoice::On)),
            ("fast off", ReplLine::Fast(FastChoice::Off)),
            ("fast 2e-6", ReplLine::Fast(FastChoice::Step(2e-6))),
            ("continue 7e-6", ReplLine::Continue(Some(7e-6))),
            ("continue", ReplLine::Continue(None)),
            ("print v(vin, vout)", ReplLine::Print("v(vin, vout)".into())),
            ("info", ReplLine::Info),
            ("quit", ReplLine::Quit),
        ];
        for (line, read) in cases {
            assert_eq!(ReplLine::read(line), Ok(read), "{line}");
        }
    }

    #[test]
    fn set_is_split_at_the_last_equals() {
        assert_eq!(ReplLine::read("set a=b=c"), Ok(ReplLine::Set { path: "a=b".into(), value: "c".into() }));
        assert_eq!(ReplLine::read("set r1.r = 1k"), Ok(ReplLine::Set { path: "r1.r".into(), value: "1k".into() }));
        assert_eq!(ReplLine::read("set mode=Some(4)"), Ok(ReplLine::Set { path: "mode".into(), value: "Some(4)".into() }));
    }

    #[test]
    fn continue_takes_a_number_or_nothing() {
        for line in ["continue later", "continue 5u", "continue 1 2"] {
            let message = RefusedLine::of(line);
            assert!(message.starts_with("`continue` takes a number of seconds: the commands are"), "{line}: {message}");
        }
    }

    #[test]
    fn a_command_without_its_argument_says_which() {
        let cases = [("open", "`open` needs a run name"), ("print", "`print` needs a path"), ("set", "`set` needs <path>=<value>"), ("set r1.r", "`set` needs <path>=<value>"), ("set =2", "`set` needs <path>=<value>"), ("set r1.r=", "`set` needs <path>=<value>"), ("run step", "`run` takes no argument"), ("fast", "`fast` takes `on`, `off` or a number of seconds"), ("info all", "`info` takes no argument"), ("quit now", "`quit` takes no argument")];
        for (line, why) in cases {
            let message = RefusedLine::of(line);
            assert!(message.starts_with(&format!("{why}: the commands are")), "{line}: {message}");
        }
    }

    #[test]
    fn an_unknown_word_lists_the_commands() {
        let message = RefusedLine::of("plot out");
        assert_eq!(message, "`plot` is no command: the commands are `open <run>`, `set <path>=<value>`, `fast <seconds>|on|off`, `run`, `continue [<stop>]`, `print <path>`, `info` and `quit`");
    }

    #[test]
    fn an_empty_line_and_a_comment_are_nothing() {
        for line in ["", "   ", "\t", "# run", "  #quit", "\r\n"] {
            assert_eq!(ReplLine::read(line), Ok(ReplLine::Nothing), "{line:?}");
        }
    }

    #[test]
    fn spaces_around_are_ignored() {
        assert_eq!(ReplLine::read("  open   step \r\n"), Ok(ReplLine::Open("step".into())));
        assert_eq!(ReplLine::read("\trun\t"), Ok(ReplLine::Run));
        assert_eq!(ReplLine::read("continue\t 2.5 "), Ok(ReplLine::Continue(Some(2.5))));
    }
}
