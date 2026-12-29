//! Declaration rules of a bundle (spec part II §7): a
//! `struct` of carriers is a bundle (rule 1), and what the POM refuses at the declaration, with
//! no types and no const evaluation, is `E0260`, `E0261`, `E0262` and `E0264`, each at the field
//! or the position it names. The source uses the real standard library for `Bit` and
//! `Electrical`, and declares its own resolved nature `Wire` (the library declares no net nature, §22.3).

use piperine_language::pom::{Design, DesignDiagnostic};

/// Builds the declaration rules' test designs.
struct Bundles;

impl Bundles {
    /// A resolved nature the sources declare: the library holds none.
    const WIRE: &'static str = "#[derive(Repr, Default)] struct Level { v: bool }\nnature Wire; impl Discrete<Level> for Wire {}\nimpl Resolve<Level> for Wire { fn resolve<const N: usize>(d: [Level; N]) -> Level { Level { v: true } } }\n";

    /// A design of `src` over the embedded standard library.
    fn design(src: &str) -> Design {
        Design::builder().source("top.msl", src).build()
    }

    /// The diagnostics of `design` with `code`, each as the authored text of its primary span.
    fn spans(design: &Design, code: &str) -> Vec<String> {
        design
            .diagnostics()
            .iter()
            .filter(|d| d.diagnostic.code == code)
            .map(|d| Bundles::primary_text(design, d).to_string())
            .collect()
    }

    /// The authored text of the primary span of a diagnostic.
    fn primary_text<'a>(design: &'a Design, diagnostic: &DesignDiagnostic) -> &'a str {
        let file = &design.files()[diagnostic.file.index()];
        &file.text()[diagnostic.diagnostic.span().range()]
    }

    /// What the POM reflects of the struct `name`: whether classification made it a bundle.
    fn bundle_of(design: &Design, name: &str) -> Option<bool> {
        design.struct_named(name).unwrap_or_else(|| panic!("no struct `{name}`")).bundle()
    }

    /// The codes of every diagnostic of the design.
    fn codes(design: &Design) -> Vec<String> {
        design.diagnostics().iter().map(|d| d.diagnostic.code.to_string()).collect()
    }
}

#[test]
fn a_struct_of_carriers_is_a_bundle() {
    // §7 rule 1: carrier fields, arrays of carriers and bundles make a bundle, and no rule of this
    // stage refuses it; a nested bundle is a field too
    let design = Bundles::design(
        "struct Inner { x: Electrical }\nstruct Stream { a: Electrical, b: [Electrical; 4], c: Inner }\nmodule Top() { }\n",
    );
    assert_eq!(Bundles::codes(&design), Vec::<String>::new(), "{:?}", design.diagnostics());
    // ... and the classification says so: a bundle, not a plain value struct
    assert_eq!(Bundles::bundle_of(&design, "Stream"), Some(true));
    assert_eq!(Bundles::bundle_of(&design, "Inner"), Some(true));
    // a struct whose only field is an array of carriers, and one whose only field is a bundle
    let design = Bundles::design(
        "struct Lines { lines: [Electrical; 4] }\nstruct Inner { x: Electrical }\nstruct Nested { inner: Inner }\nstruct Plain { gain: f64 }\nmodule Top() { }\n",
    );
    assert_eq!(Bundles::codes(&design), Vec::<String>::new(), "{:?}", design.diagnostics());
    assert_eq!(Bundles::bundle_of(&design, "Lines"), Some(true), "an array of carriers is a bundle");
    assert_eq!(Bundles::bundle_of(&design, "Nested"), Some(true), "a nested bundle makes a bundle");
    assert_eq!(Bundles::bundle_of(&design, "Plain"), Some(false), "a struct of values is not");
}

#[test]
fn a_struct_mixing_carrier_and_value_fields_is_e0260() {
    // §7 rule 1: a struct that mixes carrier fields and value fields is an error naming one field
    // of each kind; a struct of values only is a plain struct and is no concern of this rule
    let design = Bundles::design("struct Mixed { hi: Electrical, gain: f64 }\nstruct Plain { gain: f64, offset: f64 }\nmodule Top() { }\n");
    assert_eq!(Bundles::spans(&design, "E0260"), ["gain"], "{:?}", design.diagnostics());
    let message = &design.diagnostics().iter().find(|d| d.diagnostic.code == "E0260").expect("E0260").diagnostic.message;
    assert!(message.contains("`hi`") && message.contains("`gain`"), "names a field of each kind: {message}");
}

#[test]
fn one_driver_fields_carry_a_direction_and_no_other_field_does() {
    // §7 rule 2: `Bit` is a one-driver nature and takes `in` or `out`; `Wire` (resolved) and
    // `Electrical` (conservative) take none
    let design = Bundles::design(&format!("{}struct Stream {{ out valid: Bit, in ready: Bit, bus: Wire, node: Electrical }}\nmodule Top() {{ }}\n", Bundles::WIRE));
    assert_eq!(Bundles::codes(&design), Vec::<String>::new(), "{:?}", design.diagnostics());
}

#[test]
fn a_misplaced_or_missing_field_direction_is_e0261() {
    // §7 rule 2: a one-driver field with no direction, and a field of any other nature with one,
    // is an error at the field's name
    let design = Bundles::design(&format!("{}struct Stream {{ valid: Bit, out bus: Wire, in node: Electrical, ok: Wire, out good: Bit }}\nmodule Top() {{ }}\n", Bundles::WIRE));
    assert_eq!(Bundles::spans(&design, "E0261"), ["valid", "bus", "node"], "{:?}", design.diagnostics());
}

#[test]
fn an_initial_value_belongs_to_an_out_field_of_a_bundle() {
    // §7 rule 10: `= value` after an `out` or an `in` carrier field is the initial value of the carrier on the side that drives the
    // field (the producer, the `flip` consumer); on a field of a value `struct` or on a nested bundle field it is `E0261` at the
    // field's name, and nothing else is wrong
    let design = Bundles::design("struct Pipe { out q: Bit = false, in d: Bit }\nmodule Top() { }\n");
    assert_eq!(Bundles::codes(&design), Vec::<String>::new(), "{:?}", design.diagnostics());
    let design = Bundles::design("struct Pipe { out q: Bit = false, in d: Bit = true }\nmodule Top() { }\n");
    assert_eq!(Bundles::codes(&design), Vec::<String>::new(), "an `in` field takes one: {:?}", design.diagnostics());
    let design = Bundles::design("struct Pipe { out q: Bit = false, in d: Bit = true }\nstruct Value { n: u8 = 3 }\nstruct Outer { out o: Bit = true, inner: Pipe = Pipe { q: false, d: false } }\nmodule Top() { }\n");
    assert_eq!(Bundles::spans(&design, "E0261"), ["n", "inner"], "{:?}", design.diagnostics());
}

#[test]
fn flip_out_and_nested_directions_are_e0262() {
    // §7 rules 5 and 6: a direction on a nested bundle field, `out` on a bundle port and `flip` on
    // a type that is no bundle are errors; `flip` on a bundle, `in` on a bundle port and a plain
    // nested bundle are accepted
    let design = Bundles::design(
        "struct Inner { out x: Bit }\n\
         struct Outer { in nested: Inner, reversed: flip Inner, plain: Inner, out data: Bit }\n\
         module Top(out tx: Inner, rx: flip Inner, in obs: Inner, bad: flip Bit) { }\n",
    );
    assert_eq!(Bundles::spans(&design, "E0262"), ["nested", "tx", "flip Bit"], "{:?}", design.diagnostics());
}

#[test]
fn a_bundle_declared_as_a_value_is_e0264() {
    // §7 rule 9: a bundle is no type argument of a nature (`E0264`), and a function result as any reference is; a param of bundle type is a bound
    // param value that is no value (`E0321`, re-pinned by the §7 rule 9 text of spec-closure T233);
    // rule 10: a bundle signal or port has no initial value. Each case is one error at the position.
    let cases: [(&str, &str, &str); 3] = [
        ("a nature's type argument", "module Top(p: Bit<Stream>) { }", "Stream"),
        ("a signal's initial value", "module Top(s: Stream) { signal t: Stream = s; }", "s"),
        ("a port's initial value", "module Top(p: Stream = 0) { }", "0"),
    ];
    for (what, body, expected_span) in cases {
        let design = Bundles::design(&format!("struct Stream {{ out valid: Bit }}\n{body}\n"));
        assert_eq!(Bundles::spans(&design, "E0264"), [expected_span], "{what}: {:?}", design.diagnostics());
    }
    let design = Bundles::design("struct Stream { out valid: Bit }\nmodule Top() { k: Stream; }\n");
    assert_eq!(Bundles::spans(&design, "E0321"), ["k"], "a param type: {:?}", design.diagnostics());
    assert!(Bundles::spans(&design, "E0264").is_empty(), "the param is no `E0264`: {:?}", design.diagnostics());
    let plain = Bundles::design("struct Stream { out valid: Bit }\nfn same(s: Stream) -> Stream { s }\nmodule Top(p: Stream, in q: Stream) { signal t: Stream; }\n");
    assert_eq!(Bundles::codes(&plain), Vec::<String>::new(), "a bundle port and signal without a value and a bundle a function returns are accepted: {:?}", plain.diagnostics());
}

#[test]
fn a_carrier_method_on_a_whole_bundle_is_e0211() {
    // §7 rule 12, §5.1: carrier methods apply to a field, not to the bundle; the type check says it, once, naming the bundle and the method
    let found = |src: &str| match piperine_language::types::Types::check(&Bundles::design(src), "Top") {
        Ok(_) => Vec::new(),
        Err(found) => found,
    };
    let whole = found("struct Stream { out valid: Bit, in ready: Bit }\nmodule Top(tx: Stream, in clk: Bit) { let a = tx.valid.changed(); let b = tx.changed(); }\n");
    let at: Vec<&str> = whole.iter().filter(|d| d.diagnostic.code == "E0211").map(|d| d.diagnostic.message.as_str()).collect();
    assert_eq!(at.len(), 1, "only the whole bundle: {whole:?}");
    assert!(at[0].contains("`changed`") && at[0].contains("`Stream`"), "names the method and the bundle: {}", at[0]);
    // an `impl` of the bundle that declares the method is that method, not the carrier's
    let own = found("struct Stream { out valid: Bit, in ready: Bit }\nimpl Stream { fn changed(self) -> bool { true } }\nmodule Top(tx: Stream) { let b = tx.changed(); }\n");
    assert!(own.iter().all(|d| d.diagnostic.code != "E0211"), "{own:?}");
}
