//! The previous device contract leaves nothing behind: the scaffold the migration used to cross from one
//! layout to the other, and the identifiers of the contract it replaced, are spelled by no source, no doc comment and no
//! text the transpiler prints. A name that is also an ordinary word elsewhere (`Cell`, `Statement`, `Lowering`) is
//! held only where the ABI is: its crates, and the transpiler's printed text; a name that is nothing else is held
//! everywhere.

use crate::suite_hygiene::sources::SourceWalk;

/// One name a guard forbids, and where it is forbidden.
struct ForbiddenName {
    /// The spelling: a whole word, or a path prefix when it ends in `::`.
    spelling: &'static str,
    /// Whether the name is held only in the ABI's crates and the transpiler's printed text.
    abi_only: bool,
}

impl ForbiddenName {
    /// A name forbidden in every source.
    const fn everywhere(spelling: &'static str) -> ForbiddenName {
        ForbiddenName { spelling, abi_only: false }
    }

    /// A name forbidden where the ABI is.
    const fn in_the_abi(spelling: &'static str) -> ForbiddenName {
        ForbiddenName { spelling, abi_only: true }
    }
}

/// Which part of the repository a source belongs to, for the names held only where the ABI is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    /// A crate of the ABI, the solvers or the device fixtures: every line is held.
    Abi,
    /// The transpiler's embedded runtime, which is source the generated library builds: every line is held.
    PrintedSource,
    /// The transpiler's printer: only the string literals are held, as they are what it prints.
    PrintedLiterals,
    /// Anywhere else: only the names held everywhere.
    Other,
}

impl Reach {
    /// The crates whose every line speaks the ABI.
    const ABI_CRATES: [&'static str; 6] = [
        "piperine-abi",
        "piperine-abi-macros",
        "piperine-analog-solver",
        "piperine-digital-solver",
        "piperine-solver",
        "piperine-device-fixtures",
    ];

    /// The territory of the source at repo-relative `path`.
    fn of(path: &str) -> Reach {
        let parts: Vec<&str> = path.split('/').collect();
        match parts.as_slice() {
            ["crates", name, ..] if Self::ABI_CRATES.contains(name) => Reach::Abi,
            ["crates", "piperine-transpile", "src", "runtime", ..] => Reach::PrintedSource,
            ["crates", "piperine-transpile", "src", ..] => Reach::PrintedLiterals,
            _ => Reach::Other,
        }
    }
}

/// The search of one source for forbidden names.
struct Spelling;

impl Spelling {
    /// Whether `character` can be part of an identifier.
    fn is_identifier(character: char) -> bool {
        character.is_alphanumeric() || character == '_'
    }

    /// Whether `line` spells `name` as a word (or as a path prefix when the name ends in `::`).
    fn spells_word(line: &str, name: &str) -> bool {
        let closed_by_path = name.ends_with("::");
        line.match_indices(name).any(|(at, _)| {
            let before = line[..at].chars().next_back();
            let after = line[at + name.len()..].chars().next();
            let opens = before.is_none_or(|character| !Self::is_identifier(character));
            let closes = closed_by_path || after.is_none_or(|character| !Self::is_identifier(character));
            opens && closes
        })
    }

    /// The text between the double quotes of `line`, joined: what a printer prints.
    fn literals_of(line: &str) -> String {
        line.split('"').skip(1).step_by(2).collect::<Vec<_>>().join(" ")
    }

    /// Whether the line only names the standard library's `Cell`, the one word an ABI crate shares with the old contract.
    fn is_standard_cell(line: &str) -> bool {
        line.contains("std::cell")
    }

    /// The offences of the source at `path` with `text` against `names`: `path:line: spells name`.
    fn offences(path: &str, text: &str, names: &[ForbiddenName]) -> Vec<String> {
        let territory = Reach::of(path);
        let mut found = Vec::new();
        for (number, line) in text.lines().enumerate() {
            let held = if territory == Reach::PrintedLiterals { Self::literals_of(line) } else { line.to_string() };
            for name in names {
                let in_reach = !name.abi_only || territory != Reach::Other;
                let standard = name.spelling == "Cell" && Self::is_standard_cell(&held);
                if in_reach && !standard && Self::spells_word(&held, name.spelling) {
                    found.push(format!("{path}:{}: spells `{}`", number + 1, name.spelling));
                }
            }
        }
        found
    }

    /// The offences of every source of the repository, except this file, which has to spell the names.
    fn repository_offences(names: &[ForbiddenName]) -> Vec<String> {
        const THIS_FILE: &str = "crates/piperine-repository-guards/tests/suite/previous_contract.rs";
        SourceWalk::rust_sources().iter().filter(|(path, _)| path != THIS_FILE).flat_map(|(path, text)| Self::offences(path, text, names)).collect()
    }
}

/// The names of the scaffold the migration used and deleted.
const SCAFFOLD: [ForbiddenName; 4] = [
    ForbiddenName::in_the_abi("Lowering"),
    ForbiddenName::everywhere("PresentNumbering"),
    ForbiddenName::everywhere("PresentFrameMap"),
    ForbiddenName::everywhere("PresentShape"),
];

/// The identifiers of the contract the specification replaced.
const PREVIOUS: [ForbiddenName; 9] = [
    ForbiddenName::in_the_abi("Cell"),
    ForbiddenName::in_the_abi("Statement"),
    ForbiddenName::everywhere("InputSpec"),
    ForbiddenName::everywhere("WatchSpec"),
    ForbiddenName::everywhere("ShapeBuf"),
    ForbiddenName::everywhere("pin_flag"),
    ForbiddenName::everywhere("role::"),
    ForbiddenName::everywhere("ambient::"),
    ForbiddenName::everywhere("statement_flag"),
];

#[test]
fn no_migration_scaffold_survives() {
    // `Lowering`, `PresentNumbering`, `PresentFrameMap` and `PresentShape` went with the present layout
    let offences = Spelling::repository_offences(&SCAFFOLD);
    assert!(offences.is_empty(), "migration scaffold that survives:\n  {}", offences.join("\n  "));
}

#[test]
fn no_identifier_of_the_previous_contract_survives() {
    // `Cell`, `Statement`, `InputSpec`, `WatchSpec`, `ShapeBuf`, `pin_flag`, `role::`, `ambient::` and
    // `statement_flag` are spelled by no source, no doc comment and no text the transpiler prints
    let offences = Spelling::repository_offences(&PREVIOUS);
    assert!(offences.is_empty(), "identifiers of the previous contract that survive:\n  {}", offences.join("\n  "));
}

#[test]
fn the_scaffold_guard_finds_a_planted_spelling() {
    let abi = "crates/piperine-abi/src/shape.rs";
    let text = "/// Gives a call its cells through the Lowering.\nstruct PresentNumbering;\nfn fine() {}\n";
    let found = Spelling::offences(abi, text, &SCAFFOLD);
    assert_eq!(found, ["crates/piperine-abi/src/shape.rs:1: spells `Lowering`", "crates/piperine-abi/src/shape.rs:2: spells `PresentNumbering`"]);
    assert!(Spelling::offences("crates/piperine-language/src/elaboration/value.rs", "//! Lowering of value code", &SCAFFOLD).is_empty(), "the language's own word is not held");
    assert!(Spelling::offences(abi, "struct PresentFrameMapper;", &SCAFFOLD).is_empty(), "a name is a word, not a prefix");
}

#[test]
fn the_previous_contract_guard_finds_a_planted_spelling() {
    let solver = "crates/piperine-analog-solver/src/device/plan.rs";
    let text = "let cell: Cell = Cell::new();\nuse std::cell::Cell;\nlet flag = pin_flag::QUIET;\nlet at = role::PIN;\n";
    let found = Spelling::offences(solver, text, &PREVIOUS);
    assert_eq!(
        found,
        [
            "crates/piperine-analog-solver/src/device/plan.rs:1: spells `Cell`",
            "crates/piperine-analog-solver/src/device/plan.rs:3: spells `pin_flag`",
            "crates/piperine-analog-solver/src/device/plan.rs:4: spells `role::`",
        ]
    );
    assert!(Spelling::offences("crates/piperine-ir/src/statements.rs", "enum Statement { Let }", &PREVIOUS).is_empty(), "the IR's own `Statement` is not held");
    assert_eq!(Spelling::offences("crates/piperine-ir/src/statements.rs", "let s = InputSpec;", &PREVIOUS).len(), 1, "a name nothing else uses is held everywhere");
}

#[test]
fn the_printed_text_is_held_by_its_literals() {
    let printer = "crates/piperine-transpile/src/print/shape.rs";
    let text = "let kind = Statement::Let;\nout.push_str(\"let s: Statement = x;\");\n";
    let found = Spelling::offences(printer, text, &PREVIOUS);
    assert_eq!(found, ["crates/piperine-transpile/src/print/shape.rs:2: spells `Statement`"], "the IR's `Statement` in code is not printed text");
    let runtime = "crates/piperine-transpile/src/runtime/array.rs";
    assert_eq!(Spelling::offences(runtime, "struct Statement;", &PREVIOUS).len(), 1, "the runtime is source the generated library builds");
}
