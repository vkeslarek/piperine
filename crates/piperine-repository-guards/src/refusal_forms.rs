//! The rule over the refusal table of the front end: a form that no source raises leaves the table.

use syn::Item;

use crate::renamed_names::{SegmentKind, SourceSegments};
use crate::source_tree::SourceTree;

/// The file that declares the refusal table.
const TABLE: &str = "crates/piperine-language/src/refusal/forms.rs";

/// The rule over the refusal table.
pub struct RefusalForms;

impl RefusalForms {
    /// The `Family::Variant` of each form of the table that no product source of its crate names, but the table itself; in the
    /// order of the table.
    pub fn unraised(tree: &SourceTree) -> Vec<String> {
        let table = tree.files().iter().find(|file| file.path().to_string_lossy() == TABLE).unwrap_or_else(|| panic!("{TABLE} is in the tree"));
        let raising = tree.files().iter().filter(|file| file.crate_name() == table.crate_name() && !file.is_test() && file.path() != table.path());
        let code: Vec<String> = raising.map(|file| Self::code_of(file.text())).collect();
        Self::forms(table.syntax().unwrap_or_else(|error| panic!("{TABLE}: {error}")))
            .into_iter()
            .filter(|form| !code.iter().any(|text| Self::names(text, form)))
            .collect()
    }

    /// The `Family::Variant` of each variant the table's enums declare.
    fn forms(table: &syn::File) -> Vec<String> {
        let families = table.items.iter().filter_map(|item| match item {
            Item::Enum(family) => Some(family),
            _ => None,
        });
        families.flat_map(|family| family.variants.iter().map(move |variant| format!("{}::{}", family.ident, variant.ident))).collect()
    }

    /// The code of a source, without its comments and its literals.
    fn code_of(text: &str) -> String {
        SourceSegments::of(text).segments().iter().filter(|segment| segment.kind == SegmentKind::Code).map(|segment| segment.text.as_str()).collect()
    }

    /// Whether `code` names the path `form` whole.
    fn names(code: &str, form: &str) -> bool {
        let is_word = |character: char| character.is_alphanumeric() || character == '_';
        code.match_indices(form).any(|(at, _)| !code[at + form.len()..].starts_with(is_word) && !code[..at].ends_with(is_word))
    }
}
