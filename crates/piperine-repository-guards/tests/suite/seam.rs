//! The guards over the seam between the owner and the sub-solvers: the names its steps retired
//! appear nowhere, and no method of `AnalogSide` or `DigitalSide` passes an identifier as an integer.

use piperine_repository_guards::{SeamRules, SourceTree};

#[test]
fn the_seam_uses_its_final_names() {
    SeamRules::retired_names(&SourceTree::of_workspace()).assert_none("the_seam_uses_its_final_names");
}

#[test]
fn the_seam_passes_no_bare_integer() {
    SeamRules::bare_integers(&SourceTree::of_workspace()).assert_none("the_seam_passes_no_bare_integer");
}
