//! A structural print with each reference to the type arena named by the path of its type: two IRs that hold the same types at
//! different positions of their arenas (an elaborated design holds the types of `std` its nets read, a hand-built body only its
//! own) print the same text once their references are named.

use std::collections::BTreeMap;

/// The references `tN` of a structural print, named by the `path` its `type tN = ..` line gives.
pub struct ArenaPaths;

impl ArenaPaths {
    /// `text` with each word `tN` that a `type` line of `text` declares written `type "path"`; the `type` lines are kept, renamed
    /// the same way.
    pub fn named(text: &str) -> String {
        let paths: BTreeMap<&str, &str> = text.lines().filter_map(ArenaPaths::entry).collect();
        let mut named = String::with_capacity(text.len());
        let mut word = String::new();
        for character in text.chars() {
            if character.is_alphanumeric() || character == '_' {
                word.push(character);
                continue;
            }
            named.push_str(&ArenaPaths::resolved(&word, &paths));
            word.clear();
            named.push(character);
        }
        named.push_str(&ArenaPaths::resolved(&word, &paths));
        named
    }

    /// The arena reference a `type` line declares and the path it gives it; `None` for any other line.
    fn entry(line: &str) -> Option<(&str, &str)> {
        let (reference, _) = line.strip_prefix("type ")?.split_once(" = ")?;
        let path = line.split("  path ").nth(1)?.split("  ").next()?;
        Some((reference, path))
    }

    /// `word` named by its path when it is an arena reference of `paths`, else as written.
    fn resolved(word: &str, paths: &BTreeMap<&str, &str>) -> String {
        paths.get(word).map_or_else(|| word.to_string(), |path| format!("type {path}"))
    }
}
