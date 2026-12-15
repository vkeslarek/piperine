//! Visibility at every member access (part I §3.4.13): a field of a struct, a method and an associated item of an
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

#[test]
fn a_private_tuple_field_is_held_by_the_call_and_the_positional_pattern() {
    // §3.4.13 field by field, §1.3.3 the call is the tuple form of the struct expression: `T(1.0, 2.0)` writes the private field 0 and
    // `T(x, _)` reads it; a pattern uses every field it writes a sub-pattern for, `_` included, and none that `..` stands for; the message names the field and its struct
    let items = "mod lib { pub struct T(f64, pub f64); pub fn make_t() -> T { T(1.0, 2.0) } }\n";
    let codes = |expression: &str| {
        let src = format!("{items}module Top() {{ let v = {expression}; }}\n");
        CheckedSource::standard_outcome(&src)
    };
    for expression in ["lib::T(1.0, 2.0)", "match lib::make_t() { lib::T(x, _) => x }", "match lib::make_t() { lib::T(x, y) => y }"] {
        let found = codes(expression);
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0161"], "`{expression}`: {found:?}");
        assert!(found[0].1.contains("`0` of `T`"), "the message names the position and the struct: {}", found[0].1);
    }
    assert_eq!(codes("lib::make_t().0")[0].1.contains("`0` of `T`"), true, "a read names it too");
    // §3.4.13: a pattern uses every field it writes a sub-pattern for, `_` included; the fields a `..` stands for are not used
    let found = codes("match lib::make_t() { lib::T(_, y) => y }");
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0161"], "`_` on a private field uses it: {found:?}");
    for expression in ["match lib::make_t() { lib::T(.., y) => y }", "lib::make_t().1"] {
        assert_eq!(codes(expression), Vec::<(String, String)>::new(), "`{expression}` reads no private field");
    }
}

#[test]
fn a_write_to_a_private_field_reports_once_and_the_place_keeps_its_type() {
    // the failed access still has the field's type, so `s` stays a `S` and nothing after it cascades into `E0186`
    let src = format!("{}fn poke() -> f64 {{ let s = lib::make(); s.a = 2.0; s.b }}\nmodule Top() {{ let v = poke(); }}\n", Library::ITEMS);
    let found = CheckedSource::standard_outcome(&src);
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0161"], "{found:?}");
}

#[test]
fn a_named_pattern_uses_the_fields_it_names_and_the_message_names_the_kind_of_member() {
    // §3.4.13: `S { a: _, b }` names the private `a`; `S { b, .. }` does not. The message says what is private, and of which type.
    assert_eq!(Library::codes("match lib::make() { lib::S { a: _, b } => b }"), ["E0161"]);
    assert_eq!(Library::codes("match lib::make() { lib::S { b, .. } => b }"), Vec::<String>::new());
    for (expression, named) in [
        ("lib::make().hidden()", "the method `hidden` of `S`"),
        ("lib::S::SECRET", "the associated constant `SECRET` of `S`"),
        ("lib::S::build()", "the associated function `build` of `S`"),
        ("lib::make().a", "the field `a` of `S`"),
    ] {
        let src = format!("{}module Top() {{ let v = {expression}; }}\n", Library::ITEMS);
        let found = CheckedSource::standard_outcome(&src);
        assert!(found.len() == 1 && found[0].1.starts_with(&format!("{named} is private")), "`{expression}`: {found:?}");
    }
}
