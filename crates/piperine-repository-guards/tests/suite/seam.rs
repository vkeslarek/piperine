//! The guards over the seam between the owner and the sub-solvers: the names its steps retired
//! appear nowhere, and no method of `AnalogSide` or `DigitalSide` passes an identifier as an integer.

use piperine_repository_guards::{SeamRules, SourceTree};

#[test]
fn the_seam_uses_its_final_names() {
    SourceTree::with_workspace(SeamRules::retired_names).assert_none("the_seam_uses_its_final_names");
}

#[test]
fn the_seam_passes_no_bare_integer() {
    SourceTree::with_workspace(SeamRules::bare_integers).assert_none("the_seam_passes_no_bare_integer");
}
