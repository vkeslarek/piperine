//! Scope: the named variadic parameter of code-clarity (design.md "Named variadic parameters"): the
//! form `..name: F` closing a function's parameters and the argument `..name` forwarding one, in the syntax tree and the
//! object model, through the printer, typed by the checker for every function (Part I §3.2.11 to §3.2.15),
//! and elaborated, each call inlined for its record type (§3.2.14).

use piperine_language::msl::ast::{SyntaxExpressionKind, SyntaxFnParam, File, ItemKind, SyntaxStatementKind};
use piperine_language::msl::parser::SourceParser;
use piperine_language::msl::SyntaxPrinter;
use piperine_language::pom::{DeclarationKind, Design, FnParamData};
use piperine_language::types::{GenericValue, RecordTypeField, RecordType, CheckedType, Types};
use piperine_language_fixtures::checked::CheckedSource;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The function every test of this file reads: a variadic of its own and a forwarding call to another.
const SOURCE: &str = "trait RecordFields {}\nfn emit<F: RecordFields>(stream: str, ..fields: F) {}\nfn wrap<F: RecordFields>(stream: str, ..fields: F) { emit(stream, level: 1, ..fields); }\n";

/// A source parsed with no diagnostic.
struct ParsedFile;

impl ParsedFile {
    fn of(text: &str) -> File {
        let parsed = SourceParser::parse(text);
        assert!(parsed.diagnostics.is_empty(), "{:?}\n{text}", parsed.diagnostics);
        parsed.file
    }
}

#[test]
fn a_named_variadic_parameter_and_its_arguments_parse_and_print() {
    let file = ParsedFile::of(SOURCE);
    let ItemKind::Fn(wrap) = &file.items[2].kind else { panic!("the second item is a function") };
    assert!(matches!(&wrap.params[..], [SyntaxFnParam::Named { .. }, SyntaxFnParam::Variadic { name, .. }] if name.name == "fields"));
    let SyntaxStatementKind::Expression { expression: call, .. } = &wrap.body.as_ref().expect("a body").statements[0].kind else { panic!("a call statement") };
    let SyntaxExpressionKind::Call { arguments: args, .. } = &call.kind else { panic!("a call") };
    assert_eq!(args.iter().map(|arg| (arg.name.as_ref().map(|name| name.name.as_str()), arg.forward)).collect::<Vec<_>>(), [(None, false), (Some("level"), false), (None, true)]);

    let printed = SyntaxPrinter::print(&file);
    assert!(printed.contains("..fields: F"), "{printed}");
    assert!(printed.contains("emit(stream, level: 1, ..fields)"), "{printed}");
    let again = ParsedFile::of(&printed);
    assert!(file == again, "the printed text parses to another tree:\n{printed}");
    assert_eq!(printed, SyntaxPrinter::print(&again), "the printer is not idempotent");
}

#[test]
fn the_object_model_keeps_the_variadic_parameters() {
    let design = CheckedSource::design_of(SOURCE);
    let variadics = design.declarations().into_iter().filter(|decl| matches!(decl.kind(), DeclarationKind::FnParam(FnParamData::Variadic { .. }))).count();
    assert_eq!(variadics, 2);
}

/// A function with a named variadic and a call of it, checked over the embedded standard library.
struct VariadicCall;

impl VariadicCall {
    /// The function every typing test calls: one required parameter, one optional one, then the named variadic.
    const NOTE: &'static str = "fn note<F: RecordFields>(x: f64, scale: Option<f64>, ..fields: F) {}\n#[derive(Repr)] struct Pair { a: u8, b: bool }\n";

    /// The source of `Top` whose `analog` block holds `body`, with `items` after [`VariadicCall::NOTE`].
    fn source(items: &str, body: &str) -> String {
        CheckedSource::source(&format!("{}{items}", Self::NOTE), body)
    }

    /// The diagnostics of checking `Top`, as `(code, message)`.
    fn outcome(items: &str, body: &str) -> Vec<(String, String)> {
        CheckedSource::standard_outcome(&Self::source(items, body))
    }

    /// The codes of [`VariadicCall::outcome`].
    fn codes(items: &str, body: &str) -> Vec<String> {
        Self::outcome(items, body).into_iter().map(|(code, _)| code).collect()
    }

    /// The record type the call written `call` in `body` gives its named variadic, from a clean check.
    fn record_of(body: &str, call: &str) -> RecordType {
        let src = Self::source("", body);
        let design: Design = CheckedSource::standard_design_of(&src);
        let types = Types::check(&design, "Top").unwrap_or_else(|found| panic!("{:?}\n{src}", CheckedSource::messages(&found)));
        let expr = CheckedSource::expression_of(&design, &src, call);
        let instantiation = types.instantiation(expr).unwrap_or_else(|| panic!("`{call}` is no instantiation"));
        match instantiation.arguments.as_slice() {
            [GenericValue::Type(CheckedType::Record(record))] => record.clone(),
            other => panic!("`{call}` gives its variadic {other:?}"),
        }
    }

    /// The field `name` of type `ty`.
    fn field(name: &str, ty: CheckedType) -> RecordTypeField {
        RecordTypeField { name: name.to_string(), value_type: ty }
    }
}

#[test]
fn a_user_function_declares_and_calls_a_named_variadic() {
    // §3.2.11 to §3.2.13: the fields of the call form the record type `F` is at that call, in the order written
    let record = VariadicCall::record_of("note(1.0, level: 2.0, hot: true, msg: \"hi\");", "note(1.0, level: 2.0, hot: true, msg: \"hi\")");
    assert_eq!(record, RecordType { fields: vec![VariadicCall::field("level", CheckedType::F64), VariadicCall::field("hot", CheckedType::Bool), VariadicCall::field("msg", CheckedType::Str)], forward: None });
    // a call with no field gives the empty record
    assert_eq!(VariadicCall::record_of("note(1.0);", "note(1.0)").fields, []);
    // §3.2.15: a body forwards its own named variadic, after fields of its own
    let wrapper = "fn wrap<G: RecordFields>(..rest: G) { note(1.0, level: 2.0, ..rest); }\n";
    assert_eq!(VariadicCall::outcome(wrapper, "wrap(a: 1.0, b: 2u8);"), []);
}

#[test]
fn a_named_variadic_must_be_last_and_bounded_by_record_fields() {
    // §3.2.11: the last parameter, at most one, of a type parameter of the function bounded by `RecordFields`: `E0144`
    for items in [
        "fn trailing<F: RecordFields>(..fields: F, x: f64) {}\n",
        "fn twice<F: RecordFields, G: RecordFields>(..one: F, ..two: G) {}\n",
        "fn unbounded<F>(..fields: F) {}\n",
        "fn other_bound<F: PartialEq>(..fields: F) {}\n",
        "fn concrete(..fields: f64) {}\n",
    ] {
        let name = &items[3..items.find(['<', '(']).expect("a name")];
        let call = format!("{name}(a: 1.0);");
        let found = VariadicCall::codes(items, &call);
        assert!(found.contains(&"E0144".to_string()), "{items}: {found:?}");
        assert!(found.iter().all(|code| code == "E0144"), "{items}: {found:?}");
    }
}

#[test]
fn a_bare_identifier_is_a_field_of_its_own_name() {
    // §3.2.12: a bare identifier after the arguments that bind the other parameters means `name: name`
    let record = VariadicCall::record_of("let level = 2.0; let hot = true; note(1.0, 3.0, level, hot);", "note(1.0, 3.0, level, hot)");
    assert_eq!(record.fields, [VariadicCall::field("level", CheckedType::F64), VariadicCall::field("hot", CheckedType::Bool)]);
    // any other expression in that position is `E0145`
    let found = VariadicCall::outcome("", "note(1.0, 3.0, 2.0 + 1.0);");
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0145"], "{found:?}");
    // so is `..name` of a name that is no named variadic, and a read of a named variadic other than `..name`
    let forwarded = VariadicCall::codes("fn wrap(x: f64) { note(1.0, ..x); }\n", "wrap(1.0);");
    assert_eq!(forwarded, ["E0145"]);
    let read = VariadicCall::codes("fn keep<G: RecordFields>(..rest: G) { let r = rest; }\n", "keep(a: 1.0);");
    assert_eq!(read, ["E0145"]);
    let elsewhere = VariadicCall::codes("fn plain(x: f64) {}\nfn pass<G: RecordFields>(..rest: G) { plain(..rest); }\n", "pass(a: 1.0);");
    assert_eq!(elsewhere, ["E0145"]);
}

#[test]
fn an_optional_parameter_wins_over_a_field_of_its_name() {
    // §3.2.12: a named argument that names an optional parameter binds it; any other name is a field
    let record = VariadicCall::record_of("note(1.0, scale: 2.0, x: 3.0);", "note(1.0, scale: 2.0, x: 3.0)");
    assert_eq!(record.fields, [VariadicCall::field("x", CheckedType::F64)], "`scale` binds the parameter and `x`, a required one, is a field");
}

#[test]
fn a_repeated_field_is_refused() {
    // §3.2.12: field names are distinct within one call (`E0604`)
    let found = VariadicCall::outcome("", "note(1.0, a: 1.0, b: 2.0, a: 3.0);");
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0604"], "{found:?}");
    assert!(found[0].1.contains("`a`"), "{found:?}");
    let shorthand = VariadicCall::codes("", "let a = 1.0; note(1.0, 2.0, a, a: 1.0);");
    assert_eq!(shorthand, ["E0604"]);
}

#[test]
fn a_field_type_must_implement_record_value() {
    // §3.2.13: a field's type implements `RecordValue`: the `Repr` types and `str`; `()` implements it with a width of 0 (NAME-08 AC 3, T195), so a `()` field is a field
    let record = VariadicCall::record_of(
        "note(1.0, a: 1u8, b: (1u8, true), c: [1u8, 2u8], d: Pair { a: 1u8, b: true }, e: Some(1u8), f: \"t\");",
        "note(1.0, a: 1u8, b: (1u8, true), c: [1u8, 2u8], d: Pair { a: 1u8, b: true }, e: Some(1u8), f: \"t\")",
    );
    assert_eq!(record.fields.len(), 6);
    let unit = VariadicCall::record_of("note(1.0, u: ());", "note(1.0, u: ())");
    assert_eq!(unit.fields.iter().map(|field| field.name.as_str()).collect::<Vec<_>>(), ["u"]);
    assert_eq!(unit.fields[0].value_type, CheckedType::Unit);
    // a type with no `RecordValue` is still `E0606`
    let closure = VariadicCall::outcome("", "note(1.0, f: |x: f64| x);");
    assert_eq!(closure.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0606"], "{closure:?}");
    assert!(closure[0].1.contains("RecordValue"), "{closure:?}");
    // a type parameter carries what its bound gives
    let bounded = "fn pass<T: RecordValue, G: RecordFields>(v: T, ..rest: G) { note(1.0, 2.0, v, ..rest); }\n";
    assert_eq!(VariadicCall::codes(bounded, "pass(1u8, a: 1.0);"), Vec::<String>::new());
    let unbounded = "fn pass<T, G: RecordFields>(v: T, ..rest: G) { note(1.0, 2.0, v, ..rest); }\n";
    assert_eq!(VariadicCall::codes(unbounded, "pass(1u8, a: 1.0);"), ["E0606"]);
}

#[test]
fn a_user_wrapper_forwards_its_fields() {
    // §3.2.14, §3.2.15: `wrap` forwards its fields to `inner` after one of its own; each call is inlined for its record
    // type, the fields of the call bound once, in the order written, to the locals the forwarded fields are read from
    let items = "fn inner<F: RecordFields>(x: f64, ..fields: F) -> f64 { x }\nfn wrap<G: RecordFields>(..rest: G) -> f64 { inner(2.0, level: 1.0, ..rest) }\n";
    let src = format!("{items}module Top(in clk: Bit, out q: Bit<f64> = 0.0) {{}}\ndigital for Top {{ on clk.rise() {{ let hot = true; q <- wrap(hot, a: 3.0); }} }}");
    let printed = SourceElaboration::ir(&src, "Top").to_string();
    for local in ["wrap.rest.a", "wrap.rest.hot", "inner.x", "inner.fields.level"] {
        assert!(printed.contains(local), "no local `{local}`:\n{printed}");
    }
    assert!(!printed.contains("inner.fields.a"), "a forwarded field is bound once, at the call that writes it:\n{printed}");
    // a field of the wrapper's caller that the wrapper writes too is written twice once forwarded: `E0604`
    let twice = format!("{items}module Top(in clk: Bit, out q: Bit<f64> = 0.0) {{}}\ndigital for Top {{ on clk.rise() {{ q <- wrap(level: 3.0); }} }}");
    let found = SourceElaboration::run(&twice, "Top").expect_err("a field written twice");
    assert_eq!(SourceElaboration::codes(&found), ["E0604"], "{found:?}");
}

#[test]
fn a_bang_form_is_a_parse_error() {
    // Appendix A.1 rule 4 (code-clarity T122 and T123): output is the function `emit` and a file's text the function
    // `include_str`, so `emit!(` and `include_str!(` are macro invocations like any other: `E0901` at the invocation, and
    // its help names the function that replaces it
    for (source, invocation, replacement) in [("fn f() { emit!(\"s\", a = 1); }", "emit!(", "write `emit(…)`"), ("const T: str = include_str!(\"a.txt\");", "include_str!(", "`include_str(…)`")] {
        let parsed = SourceParser::parse(source);
        assert_eq!(parsed.diagnostics.len(), 1, "{source}: {:?}", parsed.diagnostics);
        let diagnostic = &parsed.diagnostics[0];
        assert_eq!(diagnostic.code, "E0901", "{source}");
        assert!(diagnostic.help.as_deref().is_some_and(|help| help.contains(replacement)), "{source}: {:?}", diagnostic.help);
        assert_eq!(diagnostic.primary.0.start, source.find(invocation).expect("the invocation"), "{source}");
    }
}
