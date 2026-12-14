//! Scope: the reflection of a nature (`nature N;`): it has no body, and what it holds is read from its impls.

use piperine_language::pom::Design;

#[test]
fn a_nature_without_impls_holds_nothing() {
    let design = Design::builder().source("top.msl", "nature Voltage;\nnature Bit<T: Repr>;\n").build();
    for name in ["Voltage", "Bit"] {
        let nature = design.nature(name).unwrap_or_else(|| panic!("`{name}` is reflected"));
        assert!(nature.value_type().is_none(), "`{name}` has no `impl Discrete<V>`");
        assert!(nature.impls().is_empty(), "`{name}` has no impl");
    }
    assert_eq!(design.nature("Bit").expect("Bit").generics().len(), 1, "the generics of the declaration are kept");
}
