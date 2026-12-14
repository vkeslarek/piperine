//! Scope: the reflection of a nature declared with no body (`nature N;`), which holds no field and no quantity.

use piperine_language::pom::{Design, Reflect};

#[test]
fn a_nature_with_no_body_has_no_fields() {
    let design = Design::builder().source("top.msl", "nature Voltage;\nnature Bit<T: Repr>;\n").build();
    for name in ["Voltage", "Bit"] {
        let nature = design.nature(name).unwrap_or_else(|| panic!("`{name}` is reflected"));
        assert!(nature.quantities().is_empty(), "`{name}` has no quantity");
        assert!(nature.value_type().is_none(), "`{name}` has no value field");
        assert!(nature.potential().is_none() && nature.flow().is_none(), "`{name}` has no potential and no flow field");
    }
    assert_eq!(design.nature("Bit").expect("Bit").generics().len(), 1, "the generics of the declaration are kept");
}
