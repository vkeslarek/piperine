//! What a name that resolves to nothing may have meant: the one rule of the help of an unresolved name. In order: a
//! public item of that name in a crate of the design or in `std`, with the `use` that brings it in; a method of that
//! name; the nearest name in scope; the nearest public item. The names come from the design and from `std` itself, never
//! from a table of spellings.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use super::super::declaration::{DeclarationKind, FnParamData};
use super::super::ids::DeclarationId;
use super::super::standard_library::StandardLibrary;
use super::ResolveContext;
use crate::msl::lexer::{Keyword, Lexer, Punctuation, Token};
use crate::msl::Span;
use crate::msl::words::PathWord;

/// The public names of `std` and the methods it declares, read from its own source once for the process.
struct StandardNames {
    /// Each public item's name, with the paths that reach it.
    items: BTreeMap<String, BTreeSet<String>>,
    methods: BTreeSet<String>,
}

impl StandardNames {
    /// The names of the embedded standard library, read once in a process.
    fn read() -> &'static StandardNames {
        static NAMES: OnceLock<StandardNames> = OnceLock::new();
        NAMES.get_or_init(|| {
            let mut names = StandardNames { items: BTreeMap::new(), methods: BTreeSet::new() };
            for path in StandardLibrary::paths() {
                let Some(text) = StandardLibrary::file(path) else { continue };
                DeclaredNames { tokens: &Lexer::tokenize(text).0, at: 0 }.read_into(&mut names, &StandardNames::namespace_of(path));
            }
            names
        })
    }

    /// `std::spice::passive` for `std/spice/passive/mod.msl`, `std` for its root `std/lib.msl`.
    fn namespace_of(file: &str) -> String {
        let stem = file.trim_end_matches(".msl");
        let stem = stem.strip_suffix("/mod").or_else(|| stem.strip_suffix("/lib")).unwrap_or(stem);
        stem.replace('/', Suggestion::SEPARATOR)
    }

    /// Takes the public item `name` of `namespace`.
    fn item(&mut self, namespace: &str, name: &str) {
        self.items.entry(name.to_string()).or_default().insert(format!("{namespace}{}{name}", Suggestion::SEPARATOR));
    }
}

/// A walk over the tokens of a file of `std` for the names it declares. A name is all a suggestion needs, and the
/// library is megabytes of model code: parsing it whole for them cost seconds at the first unknown name.
struct DeclaredNames<'t> {
    tokens: &'t [(Token, Span)],
    at: usize,
}

impl<'t> DeclaredNames<'t> {
    /// The next token, and moves past it.
    fn next(&mut self) -> Option<&'t Token> {
        let token = self.tokens.get(self.at).map(|(token, _)| token);
        self.at += 1;
        token
    }

    /// The word `token` is, when it is an identifier.
    fn word(token: Option<&Token>) -> Option<&str> {
        match token {
            Some(Token::Identifier(word) | Token::RawIdentifier(word)) => Some(word),
            _ => None,
        }
    }

    /// Takes into `names` the public items written outside every body, as items of `namespace`, and the methods of the
    /// `impl` and `trait` blocks.
    fn read_into(mut self, names: &mut StandardNames, namespace: &str) {
        let mut depth = 0usize;
        // whether the head being read, and then the body it opens, is of an `impl` or a `trait`
        let (mut head, mut holds_methods) = (false, false);
        while let Some(token) = self.next() {
            match token {
                Token::Punctuation(Punctuation::LeftBrace) => {
                    if depth == 0 {
                        holds_methods = std::mem::take(&mut head);
                    }
                    depth += 1;
                }
                Token::Punctuation(Punctuation::RightBrace) => depth = depth.saturating_sub(1),
                Token::Keyword(Keyword::Impl | Keyword::Trait) if depth == 0 => head = true,
                Token::Keyword(Keyword::Pub) if depth == 0 => {
                    head |= self.public_item(names, namespace);
                }
                Token::Keyword(Keyword::Fn) if depth == 1 && holds_methods => self.method(names),
                _ => {}
            }
        }
    }

    /// The item after a `pub`; whether its body holds methods.
    fn public_item(&mut self, names: &mut StandardNames, namespace: &str) -> bool {
        let mut kind = self.next();
        if matches!(kind, Some(Token::Keyword(Keyword::Extern))) {
            kind = self.next();
            if matches!(kind, Some(Token::Str { .. })) {
                kind = self.next();
            }
        }
        if matches!(kind, Some(Token::Keyword(Keyword::Use))) {
            self.reexport(names, namespace);
            return false;
        }
        // a namespace is reached by its path and offered for no name
        if matches!(kind, Some(Token::Keyword(Keyword::Mod))) {
            return false;
        }
        let holds_methods = matches!(kind, Some(Token::Keyword(Keyword::Trait)));
        if let Some(name) = Self::word(self.next()) {
            names.item(namespace, name);
        }
        holds_methods
    }

    /// The names a `pub use` brings into `namespace`: each identifier a `,`, a `}` or the `;` follows.
    fn reexport(&mut self, names: &mut StandardNames, namespace: &str) {
        let mut last = None;
        while let Some(token) = self.next() {
            if matches!(token, Token::Punctuation(Punctuation::Comma | Punctuation::RightBrace | Punctuation::Semi))
                && let Some(name) = last
            {
                names.item(namespace, name);
            }
            if matches!(token, Token::Punctuation(Punctuation::Semi)) {
                return;
            }
            last = Self::word(Some(token));
        }
    }

    /// The function after an `fn` of an `impl` or `trait` block, when its first parameter is `self`: the word opens a list of
    /// parameters, while the lists of a bound such as `F: Fn(T)`, written before it, hold types.
    fn method(&mut self, names: &mut StandardNames) {
        let Some(name) = Self::word(self.next()) else { return };
        while let Some((token, _)) = self.tokens.get(self.at)
            && !matches!(token, Token::Punctuation(Punctuation::LeftBrace | Punctuation::Semi))
        {
            self.at += 1;
            if matches!(token, Token::Punctuation(Punctuation::LeftParenthesis)) {
                let first = self.tokens[self.at..].iter().map(|(token, _)| token).find(|token| !matches!(token, Token::Keyword(Keyword::Mut)));
                if matches!(first, Some(Token::Keyword(Keyword::SelfLower))) {
                    names.methods.insert(name.to_string());
                    return;
                }
            }
        }
    }
}

/// How far two names are apart: the single letters inserted, removed, changed or swapped with their neighbor that turn one
/// into the other, a change of case counting as none.
struct EditDistance;

impl EditDistance {
    /// The distance between `a` and `b`.
    fn between(a: &str, b: &str) -> usize {
        let a: Vec<char> = a.chars().map(|c| c.to_ascii_lowercase()).collect();
        let b: Vec<char> = b.chars().map(|c| c.to_ascii_lowercase()).collect();
        let mut two_back = vec![0; b.len() + 1];
        let mut back: Vec<usize> = (0..=b.len()).collect();
        for i in 1..=a.len() {
            let mut row = vec![i; b.len() + 1];
            for j in 1..=b.len() {
                let changed = back[j - 1] + usize::from(a[i - 1] != b[j - 1]);
                row[j] = changed.min(back[j] + 1).min(row[j - 1] + 1);
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    row[j] = row[j].min(two_back[j - 2] + 1);
                }
            }
            two_back = std::mem::replace(&mut back, row);
        }
        back[b.len()]
    }

    /// The nearest of `candidates` to `name`, near enough to be a slip of the keys: one letter for a name of three to
    /// five, two for a longer one, none for a shorter one.
    fn nearest<'n>(name: &str, candidates: impl Iterator<Item = &'n str>) -> Option<&'n str> {
        let allowed = match name.chars().count() {
            0..3 => return None,
            3..=5 => 1,
            _ => 2,
        };
        candidates.filter(|candidate| *candidate != name).map(|candidate| (EditDistance::between(name, candidate), candidate)).filter(|(distance, _)| *distance <= allowed).min().map(|(_, candidate)| candidate)
    }
}

/// The help of an unresolved name.
pub(super) struct Suggestion<'c, 'a> {
    context: &'c ResolveContext<'a>,
    /// Where the name is written: what its crate names its dependencies, and which items it can reach.
    reader: DeclarationId,
}

impl<'c, 'a> Suggestion<'c, 'a> {
    /// What joins the segments of a path.
    const SEPARATOR: &'static str = "::";
    /// How many unresolved names of a design are given a suggestion, the first ones: each search reads every name.
    pub(super) const LIMIT: usize = 32;
    /// How many paths a help names for one item.
    const PATHS: usize = 3;

    /// The help of a name `context` does not resolve in `reader`.
    pub(super) fn new(context: &'c ResolveContext<'a>, reader: DeclarationId) -> Self {
        Suggestion { context, reader }
    }

    /// What `name` may have meant, `in_scope` being the names that could have been written where it is.
    pub(super) fn help(&self, name: &str, in_scope: &BTreeSet<String>) -> Option<String> {
        let standard = StandardNames::read();
        let mut items = self.design_items();
        for (item, paths) in &standard.items {
            items.entry(item.clone()).or_default().extend(paths.iter().cloned());
        }
        if let Some(paths) = items.get(name) {
            return Some(format!("`{name}` is not in scope here: {}", Self::uses(paths)));
        }
        if standard.methods.contains(name) || self.design_methods().contains(name) {
            return Some(format!("`{name}` is a method: write it after a value, `x.{name}(..)`"));
        }
        if let Some(near) = Suggestion::near(name, in_scope) {
            return Some(format!("did you mean `{near}`?"));
        }
        let near = EditDistance::nearest(name, items.keys().map(String::as_str))?;
        Some(format!("did you mean `{near}`? {}", Self::uses(&items[near])))
    }

    /// The nearest of `names` to `name`, near enough to be a slip of the keys.
    pub(super) fn near<'n>(name: &str, names: &'n BTreeSet<String>) -> Option<&'n str> {
        EditDistance::nearest(name, names.iter().map(String::as_str))
    }

    /// `add \`use a::Name;\``, naming the shortest paths.
    fn uses(paths: &BTreeSet<String>) -> String {
        let mut paths: Vec<&String> = paths.iter().collect();
        paths.sort_by_key(|path| (path.matches(Suggestion::SEPARATOR).count(), path.as_str()));
        // one item is reached by its re-export and by the file that declares it: the shortest path of each depth says it
        let shortest = paths.first().map_or(0, |path| path.matches(Suggestion::SEPARATOR).count());
        paths.retain(|path| path.matches(Suggestion::SEPARATOR).count() == shortest);
        let uses: Vec<String> = paths.iter().take(Self::PATHS).map(|path| format!("`use {path};`")).collect();
        format!("add {}", uses.join(" or "))
    }

    /// The public items the crates of the design declare, by name, with their paths.
    fn design_items(&self) -> BTreeMap<String, BTreeSet<String>> {
        let design = self.context.design;
        let mut items: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (namespace, table) in &self.context.scopes.namespaces {
            if design.is_declared_in_std(*namespace) {
                continue;
            }
            for (name, declaration) in table.types.iter().chain(&table.values) {
                if design.declaration_data(*declaration).public
                    && let Some(path) = self.path_of(*namespace, name)
                {
                    items.entry(name.clone()).or_default().insert(path);
                }
            }
        }
        items
    }

    /// The path of the item `name` of `namespace` from the crate that reads it: `crate::a::Name`, or through the name of a
    /// dependency of it. `None` for an item that crate cannot name: of no dependency, or in a private namespace of one.
    fn path_of(&self, namespace: DeclarationId, name: &str) -> Option<String> {
        let design = self.context.design;
        let mut segments = vec![name.to_string()];
        let mut at = namespace;
        let mut public = true;
        while let Some(parent) = design.declaration_data(at).parent {
            segments.push(design.declaration_data(at).name.as_ref()?.text.clone());
            public &= design.declaration_data(at).public;
            at = parent;
        }
        if at == self.context.crate_root(self.reader) {
            segments.push(PathWord::CRATE.to_string());
        } else {
            let named = &self.context.dependencies[self.context.crate_of(self.reader)];
            segments.push(named.iter().find(|(_, root)| public && **root == at).map(|(name, _)| name.clone())?);
        }
        segments.reverse();
        Some(segments.join(Suggestion::SEPARATOR))
    }

    /// The methods the `impl`s of the design's own crates declare.
    fn design_methods(&self) -> BTreeSet<String> {
        let design = self.context.design;
        let mut methods = BTreeSet::new();
        for function in self.context.impls.values().flatten().flat_map(|holder| &design.declaration_data(*holder).children) {
            let data = design.declaration_data(*function);
            let takes_self = data.children.iter().any(|param| matches!(design.declaration_data(*param).kind, DeclarationKind::FnParam(FnParamData::SelfValue)));
            if matches!(data.kind, DeclarationKind::Fn(_))
                && takes_self
                && let Some(name) = &data.name
            {
                methods.insert(name.text.clone());
            }
        }
        methods
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slip_of_the_keys_finds_its_name() {
        for (written, meant) in [("mdi", "mid"), ("Resitor", "Resistor"), ("resistor", "Resistor"), ("Capacitr", "Capacitor")] {
            assert_eq!(EditDistance::nearest(written, ["mid", "Resistor", "Capacitor", "vin"].into_iter()), Some(meant), "{written}");
        }
        assert_eq!(EditDistance::nearest("ab", ["ac"].into_iter()), None);
        assert_eq!(EditDistance::nearest("vout", ["vin"].into_iter()), None);
    }
}
