//! Visibility at every member access (VIS-01, part I §3.4.13): a field of a struct, a method and an associated item of an
//! inherent `impl` are visible in the namespace that declares them and the namespaces nested in it, and elsewhere only with
//! `pub`; a private one used from outside is `E0161` at the use, whichever way it is used.

use piperine_language_fixtures::checked::CheckedSource;

/// A namespace `lib` with a struct and an inherent `impl` that have private and `pub` members, and a `Top` that uses `use_site`.
struct Library;

impl Library {
    /// The items of `lib`: a struct with a private and a `pub` field, and an `impl` with a private and a `pub` item of each kind.
    const ITEMS: &'static str = "mod lib {\n    pub struct S { a: f64, pub b: f64 }\n    pub fn make() -> S { S { a: 1.0, b: 2.0 } }\n    impl S {\n        fn hidden(self) -> f64 { self.a }\n        pub fn shown(self) -> f64 { self.b }\n        const SECRET: f64 = 3.0;\n        pub const OPEN: f64 = 4.0;\n        fn build() -> S { S { a: 0.0, b: 0.0 } }\n        pub fn make_open() -> S { S { a: 0.0, b: 0.0 } }\n    }\n}\n";

    /// The codes of checking `Top` whose parameter is `let v = <expression>;` after the items of `lib`.
    fn codes(expression: &str) -> Vec<String> {
        let src = format!("{}module Top() {{ let v = {expression}; }}\n", Self::ITEMS);
        CheckedSource::standard_outcome(&src).into_iter().map(|(code, _)| code).collect()
    }
}

#[test]
fn vis01_ac1_private_field_read_written_struct_expression_named() {
    // a private field read, written in a struct expression, named in a struct pattern; a private method or associated item used
    for (use_site, code) in [
        ("lib::make().a", "a private field read"),
        ("lib::S { a: 1.0, b: 2.0 }", "a private field written in a struct expression"),
        ("match lib::make() { lib::S { a, .. } => a }", "a private field named in a struct pattern"),
        ("lib::make().hidden()", "a private method"),
        ("lib::S::SECRET", "a private associated constant"),
        ("lib::S::build()", "a private associated function"),
    ] {
        assert_eq!(Library::codes(use_site), ["E0161"], "{code}: `{use_site}`");
    }
    for use_site in ["lib::make().b", "lib::make().shown()", "lib::S::OPEN", "lib::S::make_open()", "match lib::make() { lib::S { b, .. } => b }"] {
        assert_eq!(Library::codes(use_site), Vec::<String>::new(), "`{use_site}` is `pub`");
    }
}
