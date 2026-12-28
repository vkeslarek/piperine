//! Which of the printed functions the library calls. The IR says which functions a running body reaches, which is more than
//! its printed code names: a narrowed `terms` block calls a function where the block it was printed from calls the tangent
//! function (`analog/unread_parts.rs`), and each of the two may then have no caller. A function is printed only if the code that
//! runs names it, directly or through a function that is printed.

use std::collections::{BTreeMap, BTreeSet};

/// The functions of a library's text, by the name each prints as.
#[derive(Debug, Default)]
pub(super) struct CalledFunctions {
    /// The place of each function in the list given, by its name.
    places: BTreeMap<String, usize>,
}

impl CalledFunctions {
    /// The places, in the list of `functions` (each the name it prints as and its text), of those `code` names, or a function
    /// so found names. A name is looked for as a whole identifier outside comments, so a field or a local that shares it
    /// keeps the function: never the other way round.
    pub(super) fn of<'t>(functions: &[(String, String)], code: impl IntoIterator<Item = &'t str>) -> BTreeSet<usize> {
        let places = functions.iter().enumerate().map(|(place, (name, _))| (name.strip_prefix("r#").unwrap_or(name).to_string(), place)).collect();
        let called = CalledFunctions { places };
        let mut found = BTreeSet::new();
        let mut open: Vec<usize> = code.into_iter().flat_map(|text| called.named_by(text)).collect();
        while let Some(place) = open.pop() {
            if found.insert(place) {
                open.extend(functions.get(place).into_iter().flat_map(|(_, text)| called.named_by(text)));
            }
        }
        found
    }

    /// The places of the functions whose names stand in `text`.
    fn named_by<'s>(&'s self, text: &'s str) -> impl Iterator<Item = usize> + 's {
        text.lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .flat_map(|line| line.split(|letter: char| !(letter.is_alphanumeric() || letter == '_')))
            .filter_map(|word| self.places.get(word).copied())
    }
}
