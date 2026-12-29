//! The text a twin of a matrix is compiled from. The generated source of a design holds the name of its top module, of its
//! file and the line the module stands on, so two twins of equal circuits would be two libraries. Every twin of the matrices
//! is therefore compiled under one module name and one file name, its module on one line: twins that differ only in the
//! values of their params are one library of the compile cache. The files on disk are not touched.

use std::path::Path;

use crate::bench::Bench;

/// The files a twin is compiled from, under the names all twins share.
#[derive(Clone, Debug, PartialEq)]
pub struct SharedTwin {
    sources: Vec<(String, String)>,
}

impl SharedTwin {
    /// The name every twin's file has.
    pub const FILE: &'static str = "twin.msl";
    /// The name every twin's module has.
    pub const MODULE: &'static str = "Twin";
    /// The lines that stand before the module of every twin; a module begins with its documentation.
    pub const LINES_BEFORE_THE_MODULE: usize = 1000;
    /// The file of the devices the twins of one matrix share, read by their `mod devices;`.
    const DEVICES: &'static str = "devices.msl";

    /// The twin `case` of the matrix in `directory`, under the shared names.
    pub fn read(directory: &Path, case: &str) -> Result<SharedTwin, String> {
        let path = directory.join(format!("{case}.msl"));
        let text = std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let renamed = Self::text(&text).map_err(|refusal| format!("{}: {refusal}", path.display()))?;
        let mut sources = vec![(Self::FILE.to_string(), renamed)];
        let devices = directory.join(Self::DEVICES);
        if devices.is_file() {
            sources.push((Self::DEVICES.to_string(), std::fs::read_to_string(&devices).map_err(|error| format!("{}: {error}", devices.display()))?));
        }
        Ok(SharedTwin { sources })
    }

    /// `text` with its one module without ports called [`MODULE`](Self::MODULE) and moved to the shared line. A text with
    /// none or two of them, or with too many lines before it, is refused.
    pub fn text(text: &str) -> Result<String, String> {
        let lines: Vec<&str> = text.lines().collect();
        let tops: Vec<(usize, &str)> = lines.iter().enumerate().filter_map(|(at, line)| Some((at, Self::after_the_name(line)?))).collect();
        let [(module, rest)] = tops.as_slice() else {
            return Err(format!("a twin has one line `module <Name>() {{`, and this text has {}", tops.len()));
        };
        let documentation = lines[..*module].iter().rev().take_while(|line| line.starts_with("///")).count();
        let (head, attached) = lines[..*module].split_at(module - documentation);
        if head.len() > Self::LINES_BEFORE_THE_MODULE {
            return Err(format!("the module of a twin stands after {} lines, more than the {} all twins share", head.len(), Self::LINES_BEFORE_THE_MODULE));
        }
        let mut shared: Vec<String> = head.iter().map(|line| line.to_string()).collect();
        shared.resize(Self::LINES_BEFORE_THE_MODULE, String::new());
        shared.extend(attached.iter().map(|line| line.to_string()));
        shared.push(format!("module {}{rest}", Self::MODULE));
        shared.extend(lines[module + 1..].iter().map(|line| line.to_string()));
        Ok(shared.join("\n") + "\n")
    }

    /// What follows the name in the line that opens a module without ports, `() {`; none for any other line.
    fn after_the_name(line: &str) -> Option<&str> {
        let declared = line.strip_prefix("module ")?;
        let rest = declared.trim_start_matches(|letter: char| letter.is_alphanumeric() || letter == '_');
        rest.starts_with("()").then_some(rest)
    }

    /// The texts of the twin without their comments and with every number written `0`: the transpiler prints no value of
    /// a param, so twins of one such text are, as far as the texts tell, one library of the compile cache. A number that
    /// does shape the library (a param of form) only gathers two libraries in one group.
    pub fn compiled_text(&self) -> String {
        let lines = self.sources.iter().flat_map(|(_, text)| text.lines()).filter(|line| {
            let line = line.trim_start();
            !line.is_empty() && !line.starts_with("//")
        });
        Self::without_numbers(&lines.collect::<Vec<_>>().join("\n"))
    }

    /// `text` with each number, its fraction, exponent and sign, written `0`; a digit of a name stays.
    fn without_numbers(text: &str) -> String {
        let mut kept = String::with_capacity(text.len());
        let mut letters = text.chars().peekable();
        while let Some(letter) = letters.next() {
            let in_a_name = kept.ends_with(|last: char| last.is_alphanumeric() || last == '_');
            let signed = letter == '-' && letters.peek().is_some_and(char::is_ascii_digit);
            if in_a_name || !(letter.is_ascii_digit() || signed) {
                kept.push(letter);
                continue;
            }
            let mut last = letter;
            while let Some(&next) = letters.peek() {
                let exponent_sign = matches!(last, 'e' | 'E') && matches!(next, '+' | '-');
                if !(next.is_ascii_alphanumeric() || next == '.' || next == '_' || exponent_sign) {
                    break;
                }
                last = next;
                letters.next();
            }
            kept.push('0');
        }
        kept
    }

    /// The compiled twin, its failures reported under `label`, the name of the case; its device library writes the
    /// operating-point variables `observed` names below the top (`m1.gm`).
    pub fn load(self, label: &str, observed: &[String]) -> Bench {
        Bench::load_sources(label, self.sources, observed)
    }
}
