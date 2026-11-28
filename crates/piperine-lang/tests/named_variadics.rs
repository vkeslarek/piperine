//! Scope: the named variadic parameter of code-clarity T115 (CC-11, design.md "Named variadic parameters"): the form
//! `..name: F` closing a function's parameters and the argument `..name` forwarding one, in the syntax tree and the
//! object model, through the printer, and refused by name until the checker types them (`P0001`, T116 and T117).

use piperine_lang::msl::ast::{ExprKind, FnParam, File, ItemKind, StmtKind};
use piperine_lang::msl::parser::SourceParser;
use piperine_lang::msl::Printer;
use piperine_lang::pom::{DeclKind, FnParamData};
use piperine_lang_fixtures::checked::CheckedSource;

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
    assert!(matches!(&wrap.params[..], [FnParam::Named { .. }, FnParam::Variadic { name, .. }] if name.name == "fields"));
    let StmtKind::Expr { expr: call, .. } = &wrap.body.as_ref().expect("a body").stmts[0].kind else { panic!("a call statement") };
    let ExprKind::Call { args, .. } = &call.kind else { panic!("a call") };
    assert_eq!(args.iter().map(|arg| (arg.name.as_ref().map(|name| name.name.as_str()), arg.forward)).collect::<Vec<_>>(), [(None, false), (Some("level"), false), (None, true)]);

    let printed = Printer::print(&file);
    assert!(printed.contains("..fields: F"), "{printed}");
    assert!(printed.contains("emit(stream, level: 1, ..fields)"), "{printed}");
    let again = ParsedFile::of(&printed);
    assert!(file == again, "the printed text parses to another tree:\n{printed}");
    assert_eq!(printed, Printer::print(&again), "the printer is not idempotent");
}

#[test]
fn the_object_model_keeps_the_variadic_parameters() {
    let design = CheckedSource::design_of(SOURCE);
    let variadics = design.decls().into_iter().filter(|decl| matches!(decl.kind(), DeclKind::FnParam(FnParamData::Variadic { .. }))).count();
    assert_eq!(variadics, 2);
}

#[test]
fn a_named_variadic_is_refused_by_name_until_it_is_typed() {
    let items = "trait RecordFields {}\nfn emit<F: RecordFields>(stream: str, ..fields: F) {}";
    let declared = CheckedSource::outcome(&CheckedSource::source(items, "emit(\"s\", a: 1.0);"));
    assert!(declared.iter().all(|(code, _)| code == "P0001"), "{declared:?}");
    assert!(declared.iter().any(|(_, message)| message.contains("a named variadic parameter")), "{declared:?}");
    let forwarded = CheckedSource::outcome(&CheckedSource::source("fn emit(stream: str) {}\nfn wrap(stream: str) { emit(..stream); }", "wrap(\"s\");"));
    assert!(forwarded.iter().any(|(code, message)| code == "P0001" && message.contains("a forwarded named variadic argument")), "{forwarded:?}");
}
