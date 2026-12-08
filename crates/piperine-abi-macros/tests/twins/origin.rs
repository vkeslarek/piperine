//! `OriginReading`: the origin of each entry of a twin's shape, and the source text it points at.

use std::path::PathBuf;

use piperine_abi::raw::RawShape;

/// One entry's origin read back: what kind of entry it is, and the identifier its `file:line:column` points at.
pub struct OriginReading {
    /// The kind and position of the entry, as `continuous pin 0`.
    pub entry: String,
    /// The path the origin names.
    pub file: String,
    /// The identifier that starts at the origin's line and column in the twin's source.
    pub identifier: String,
    /// What follows the identifier in the source: `:` for a field, `(` for a method.
    pub next: char,
    /// What precedes the identifier on its line, trimmed: `fn` for a method.
    pub before: String,
}

impl OriginReading {
    /// The origin of every pin, term, crossing, operating-point variable, trace, function and reaction of `shape`, each read in the source `source` of the twin.
    pub fn of_the_entries(shape: &RawShape<'_>, source: &str) -> Vec<OriginReading> {
        let text = Self::source_text(source);
        let mut origins: Vec<(String, &str)> = Vec::new();
        origins.extend(shape.continuous_pins.iter().enumerate().map(|(at, pin)| (format!("continuous pin {at}"), pin.origin.as_str())));
        origins.extend(shape.discrete_pins.iter().enumerate().map(|(at, pin)| (format!("discrete pin {at}"), pin.origin.as_str())));
        origins.extend(shape.event_pins.iter().enumerate().map(|(at, pin)| (format!("event pin {at}"), pin.origin.as_str())));
        origins.extend(shape.terms.iter().enumerate().map(|(at, term)| (format!("term {at}"), term.origin.as_str())));
        origins.extend(shape.crossings.iter().enumerate().map(|(at, crossing)| (format!("crossing {at}"), crossing.origin.as_str())));
        origins.extend(shape.operating_point_variables.iter().enumerate().map(|(at, variable)| (format!("operating-point variable {at}"), variable.origin.as_str())));
        origins.extend(shape.traces.iter().enumerate().map(|(at, trace)| (format!("trace {at}"), trace.origin.as_str())));
        origins.extend(shape.functions.iter().enumerate().map(|(at, function)| (format!("function {at}"), function.origin.as_str())));
        origins.extend(shape.reactions.iter().enumerate().map(|(at, reaction)| (format!("reaction {at}"), reaction.origin.as_str())));
        origins.into_iter().map(|(entry, origin)| Self::read(entry, origin, &text)).collect()
    }

    /// The text of the twin's source file.
    fn source_text(source: &str) -> String {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/twins").join(format!("{source}.rs"));
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{} is unreadable: {error}", path.display()))
    }

    /// One origin `file:line:column`, read against the source `text`.
    fn read(entry: String, origin: &str, text: &str) -> OriginReading {
        let mut parts = origin.rsplitn(3, ':');
        let column: usize = parts.next().and_then(|part| part.parse().ok()).unwrap_or_else(|| panic!("{entry}: `{origin}` has no column"));
        let line: usize = parts.next().and_then(|part| part.parse().ok()).unwrap_or_else(|| panic!("{entry}: `{origin}` has no line"));
        let file = parts.next().unwrap_or_default().to_string();
        let written = text.lines().nth(line - 1).unwrap_or_else(|| panic!("{entry}: line {line} is not in the source"));
        let characters: Vec<char> = written.chars().collect();
        let start = column - 1;
        let identifier: String = characters[start..].iter().take_while(|character| character.is_alphanumeric() || **character == '_').collect();
        let next = characters.get(start + identifier.chars().count()).copied().unwrap_or(' ');
        let before: String = characters[..start].iter().collect::<String>().trim().to_string();
        OriginReading { entry, file, identifier, next, before }
    }
}
