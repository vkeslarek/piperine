//! The guard over the refusal table: a form of `refusal/forms.rs` that no source raises is not left in the table.

use piperine_repository_guards::{RefusalForms, SourceTree};

/// A refusal table of two forms of one family.
const TABLE: &str = "pub enum ValueForm {\n    /// a cast\n    Cast,\n    /// a cast to a width\n    CastToWidth,\n}\n\
                     impl ValueForm { pub const ALL: &[ValueForm] = &[ValueForm::Cast, ValueForm::CastToWidth]; }\n";

#[test]
fn every_refusal_form_is_raised() {
    let unraised = RefusalForms::unraised(&SourceTree::of_workspace());
    assert!(unraised.is_empty(), "no source raises these forms, so their rows leave `refusal/forms.rs` and the ledger: {unraised:?}");

    // a table with a form that no source raises: the longer name, a comment, a literal and a test do not raise it
    let table = ("crates/piperine-language/src/refusal/forms.rs", TABLE);
    let source = "// ValueForm::Cast\nstruct S;\nimpl S { fn f() -> (ValueForm, &'static str) { (ValueForm::CastToWidth, \"ValueForm::Cast\") } }\n";
    let test = ("crates/piperine-language/tests/refusals.rs", "fn f() -> ValueForm { ValueForm::Cast }\n");
    let left = SourceTree::of_sources(&[table, ("crates/piperine-language/src/types.rs", source), test]);
    assert_eq!(RefusalForms::unraised(&left), ["ValueForm::Cast"], "the guard names the form left in the table");
    let raised = SourceTree::of_sources(&[table, ("crates/piperine-language/src/types.rs", "struct S;\nimpl S { fn f() -> [ValueForm; 2] { [ValueForm::Cast, ValueForm::CastToWidth] } }\n")]);
    assert!(RefusalForms::unraised(&raised).is_empty());
}
