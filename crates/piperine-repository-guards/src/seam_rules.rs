//! The seam rules: the names of the owner-to-sub-solver seam are the final ones, and the seam's
//! methods pass a net, a slot, an event net and a sample as a typed identifier, never as an integer.

use syn::{FnArg, Item, ItemTrait, Pat, TraitItem, Type};

use crate::allowance::Findings;
use crate::source_tree::SourceTree;

/// Names the seam steps retired, each with the name that replaced it.
const RETIRED_NAMES: [(&str, &str); 10] = [
    ("DiscreteSide", "DigitalSide"),
    ("SideBoundary", "DeliveredChange"),
    ("SideAdvance", "AdvanceOutcome"),
    ("SideAccepted", "AcceptedSolution"),
    ("SideShadow", "ShadowOutcome"),
    ("SideOutcome", "InstantOutcome"),
    ("AssemblyAmbient", "SolveEnvironment"),
    ("RunAmbient", "InstantEnvironment"),
    ("BindSite", "BoundNet"),
    ("piperine_solver::abi", "piperine_solver::device_authoring"),
];

/// The two traits of the seam.
const SEAM_TRAITS: [&str; 2] = ["AnalogSide", "DigitalSide"];

/// The words of a parameter's name that say it is a net, a slot, an event net or a sample.
const IDENTIFIER_WORDS: [&str; 5] = ["net", "slot", "event", "sample", "id"];

/// The primitive integer types.
const INTEGER_TYPES: [&str; 12] = ["u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize"];

/// The file that lists the retired names: it spells them on purpose.
const OWN_SOURCE: &str = "crates/piperine-repository-guards/src/seam_rules.rs";

/// The rules over the seam.
pub struct SeamRules;

impl SeamRules {
    /// A retired name of the seam appears in no Rust source (code, comment or literal), except in the
    /// file of this guard.
    pub fn retired_names(tree: &SourceTree) -> Findings {
        let mut findings = Findings::new();
        for file in tree.files().iter().filter(|file| file.path().to_string_lossy() != OWN_SOURCE) {
            for (retired, replacement) in RETIRED_NAMES {
                for line in Self::lines_spelling(file.text(), retired) {
                    findings.add(file.crate_name(), format!("{}:{line}: `{retired}` is now `{replacement}`", file.path().display()));
                }
            }
        }
        findings
    }

    /// No method of `AnalogSide` or `DigitalSide` takes a net, a slot, an event net or a sample as an
    /// integer (or as a slice, a `Vec` or an `Option` of integers); what a method returns is not judged.
    pub fn bare_integers(tree: &SourceTree) -> Findings {
        let mut findings = Findings::new();
        for file in tree.files() {
            let Ok(syntax) = file.syntax() else { continue };
            for seam in syntax.items.iter().filter_map(Self::seam_trait) {
                for key in Self::bare_parameters(seam) {
                    findings.add(file.crate_name(), format!("{}::{key}", file.path().display()));
                }
            }
        }
        findings
    }

    /// The trait of an item, when it is one of the seam's two.
    fn seam_trait(item: &Item) -> Option<&ItemTrait> {
        match item {
            Item::Trait(declaration) if SEAM_TRAITS.contains(&declaration.ident.to_string().as_str()) => Some(declaration),
            _ => None,
        }
    }

    /// The parameters of the trait's methods that name an identifier and are an integer, as `Trait::method(parameter)`.
    fn bare_parameters(seam: &ItemTrait) -> Vec<String> {
        let mut found = Vec::new();
        for item in &seam.items {
            let TraitItem::Fn(method) = item else { continue };
            for argument in &method.sig.inputs {
                let FnArg::Typed(typed) = argument else { continue };
                let Pat::Ident(name) = typed.pat.as_ref() else { continue };
                if Self::names_an_identifier(&name.ident.to_string()) && Self::is_bare_integer(&typed.ty) {
                    found.push(format!("{}::{}({})", seam.ident, method.sig.ident, name.ident));
                }
            }
        }
        found
    }

    /// Whether a name has a word (split at `_`) that says it holds a net, a slot, an event net or a sample.
    fn names_an_identifier(name: &str) -> bool {
        name.split('_').any(|word| IDENTIFIER_WORDS.contains(&word))
    }

    /// Whether a type is a primitive integer, or a reference, slice, array, tuple or generic argument list that holds one.
    fn is_bare_integer(ty: &Type) -> bool {
        match ty {
            Type::Reference(reference) => Self::is_bare_integer(&reference.elem),
            Type::Slice(slice) => Self::is_bare_integer(&slice.elem),
            Type::Array(array) => Self::is_bare_integer(&array.elem),
            Type::Paren(paren) => Self::is_bare_integer(&paren.elem),
            Type::Tuple(tuple) => tuple.elems.iter().any(Self::is_bare_integer),
            Type::Path(path) => path.path.segments.iter().any(|segment| Self::segment_is_bare_integer(segment)),
            _ => false,
        }
    }

    /// Whether a path segment is a primitive integer or has a generic argument that holds one.
    fn segment_is_bare_integer(segment: &syn::PathSegment) -> bool {
        if INTEGER_TYPES.contains(&segment.ident.to_string().as_str()) {
            return true;
        }
        let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else { return false };
        arguments.args.iter().any(|argument| matches!(argument, syn::GenericArgument::Type(ty) if Self::is_bare_integer(ty)))
    }

    /// The lines of `text` that spell `name` as a whole word (`::` joins the words of a path).
    fn lines_spelling(text: &str, name: &str) -> Vec<usize> {
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let mut lines = Vec::new();
        for (at, line) in text.lines().enumerate() {
            let mut from = 0;
            while let Some(found) = line[from..].find(name) {
                let start = from + found;
                let end = start + name.len();
                let before_is_word = line[..start].chars().next_back().is_some_and(is_word);
                let after_is_word = line[end..].chars().next().is_some_and(is_word);
                if !before_is_word && !after_is_word {
                    lines.push(at + 1);
                    break;
                }
                from = end;
            }
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_retired_name_is_found_as_a_whole_word_in_code_and_comments() {
        let tree = SourceTree::of_sources(&[
            ("crates/demo/src/a.rs", "/// A `DiscreteSide`.\nuse piperine_solver::abi::Hold;\nstruct SideBoundary;\n"),
            ("crates/demo/src/b.rs", "struct DiscreteSideKick;\nuse piperine_solver::abi_devices::Hold;\nstruct DigitalSide;\n"),
        ]);
        let findings = SeamRules::retired_names(&tree);
        assert_eq!(findings.count(), 3);
    }

    #[test]
    fn the_guards_own_source_may_spell_the_retired_names() {
        let tree = SourceTree::of_sources(&[(OWN_SOURCE, "const X: &str = \"DiscreteSide\";\n")]);
        assert_eq!(SeamRules::retired_names(&tree).count(), 0);
    }

    #[test]
    fn a_seam_method_that_takes_an_identifier_as_an_integer_is_found() {
        let tree = SourceTree::of_sources(&[(
            "crates/demo/src/sides.rs",
            "pub trait DigitalSide {\n    fn fire(&mut self, net: u32, at: i64);\n    fn net_name(&self, slot: u32) -> String;\n    fn wait(&mut self, net: &[u32]);\n    fn net(&self, _id: Option<usize>);\n}\n\
             pub trait AnalogSide {\n    fn deliver(&mut self, sample: u32);\n}\n",
        )]);
        let findings = SeamRules::bare_integers(&tree);
        assert_eq!(findings.count(), 5);
    }

    #[test]
    fn a_typed_identifier_and_a_plain_quantity_are_not_found() {
        let tree = SourceTree::of_sources(&[(
            "crates/demo/src/sides.rs",
            "pub trait DigitalSide {\n    fn fire(&mut self, net: EventNetId, at: Tick);\n    fn shadow(&self, net: NetId, offset: u32, bytes: &[u8]);\n}\n\
             pub trait Other {\n    fn fire(&mut self, net: u32);\n}\n",
        )]);
        assert_eq!(SeamRules::bare_integers(&tree).count(), 0);
    }
}
