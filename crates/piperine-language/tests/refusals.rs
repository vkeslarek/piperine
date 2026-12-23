//! Scope: the refusal owner of the front end. `P0001` is worded in one
//! place, `Refusal::diagnostic`; the helpers are structs with methods.

use std::path::{Path, PathBuf};

use piperine_language::msl::Span;
use piperine_language::refusal::forms::{AnalogForm, EventFunctionForm, ItemForm, PatternForm, StructureForm, ValueForm};
use piperine_language::refusal::{Refusal, RefusalOwner, RefusalRow, RefusedForm};

/// The sources of this crate, read as text.
struct Sources;

impl Sources {
    /// Every `.rs` file under `src/`, in name order.
    fn all() -> Vec<PathBuf> {
        let mut found = Vec::new();
        Self::collect(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
        found.sort();
        found
    }

    fn collect(directory: &Path, found: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(directory) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                Self::collect(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }
}

#[test]
fn p0001_is_worded_in_one_place() {
    let spelling = ["\"P000", "1\""].concat();
    let spelled: Vec<PathBuf> = Sources::all().into_iter().filter(|path| std::fs::read_to_string(path).is_ok_and(|text| text.contains(&spelling))).collect();
    assert_eq!(spelled.len(), 1, "the literal {spelling} is written in {spelled:?}; `Refusal::diagnostic` is its one place");
    assert!(spelled[0].ends_with("refusal.rs"), "the literal {spelling} is written in {spelled:?}, not in refusal.rs");
}

#[test]
fn p0001_does_not_name_a_milestone() {
    let diagnostic = Refusal::of(ValueForm::Assignment).diagnostic(Span::default());
    assert_eq!(diagnostic.message, "assignment is not supported yet");
    assert_eq!(diagnostic.primary.1, "not supported yet");
    let milestone = ["M1", " subset"].concat();
    let naming: Vec<PathBuf> = Sources::all().into_iter().filter(|path| std::fs::read_to_string(path).is_ok_and(|text| text.contains(&milestone))).collect();
    assert!(naming.is_empty(), "these sources still name the milestone `{milestone}`: {naming:?}");
}

#[test]
fn the_catch_all_refusal_files_are_gone() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    assert!(!source.join("types/unsupported.rs").exists(), "types/unsupported.rs is gone: its names live in refusal/syntax.rs");
    assert!(!source.join("elaboration/unlowered.rs").exists(), "elaboration/unlowered.rs is gone: its forms are rows of the refusal table");
}

/// The refusal table, read as one list of rows.
struct RefusalTable;

impl RefusalTable {
    /// Every form of every family, each paired with the row its family gives it, in declaration order.
    fn entries() -> Vec<(RefusedForm, &'static RefusalRow)> {
        let mut entries = Vec::new();
        entries.extend(ValueForm::ALL.iter().map(|form| (RefusedForm::Value(*form), form.row())));
        entries.extend(PatternForm::ALL.iter().map(|form| (RefusedForm::Pattern(*form), form.row())));
        entries.extend(AnalogForm::ALL.iter().map(|form| (RefusedForm::Analog(*form), form.row())));
        entries.extend(StructureForm::ALL.iter().map(|form| (RefusedForm::Structure(*form), form.row())));
        entries.extend(ItemForm::ALL.iter().map(|form| (RefusedForm::Item(*form), form.row())));
        entries.extend(EventFunctionForm::ALL.iter().map(|form| (RefusedForm::EventFunction(*form), form.row())));
        entries
    }

    /// The number of variants the table's enums declare, read from `src/refusal/forms.rs`.
    fn declared_variants() -> usize {
        let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/refusal/forms.rs")).expect("the table source is readable");
        let mut inside = false;
        let mut count = 0;
        for line in text.lines() {
            if line.starts_with("pub enum ") {
                inside = true;
            } else if line == "}" {
                inside = false;
            } else if inside && line.starts_with("    ") && line.ends_with(',') && !line.trim_start().starts_with("//") {
                count += 1;
            }
        }
        count
    }

    /// The repository's `GAPS.md`.
    fn gaps() -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../GAPS.md")).expect("GAPS.md is readable")
    }
}

#[test]
fn every_refused_form_has_a_row() {
    let entries = RefusalTable::entries();
    assert_eq!(entries.len(), RefusalTable::declared_variants(), "a form of `refusal/forms.rs` is missing from its family's `ALL`");
    for (form, row) in &entries {
        assert_eq!(&row.form, form, "the row of {form:?} words another form: `ROWS` follows the declaration order of the enum");
        assert!(!row.text.is_empty(), "the row of {form:?} has no words");
    }
}

/// The `P0001` messages one `GAPS.md` row quotes: the strings of its column that starts with `` `P0001`: ``, never its
/// prose (a row's prose may mention a form it does not own).
struct QuotedMessages {
    messages: Vec<String>,
}

impl QuotedMessages {
    /// The openers of a form's context clause, read off the clauses GAPS leaves off when it quotes: a reason (`: it has
    /// no finite symbolic reading`), a body (` in a `fn` called inside a `ddx``, ` in a function that returns an
    /// `Event``) or a moment (` before the event of ..`). An ` in ` that names no body (`a `let` in a param value`) is part
    /// of the subject, not a clause. A bare `,` that ends the words is a clause of its own.
    const CONTEXT_OPENERS: [&'static str; 4] = [": ", " in a `fn` ", " in a function ", " before the event "];

    /// The endings whose `{}` is the body the form is raised in (`a `let` of a pattern that is no name in {}`, `an
    /// assignment to something that is no name of {}`): the last clause of the words.
    const BODY_DETAILS: [&'static str; 2] = [" in {}", " of {}"];

    /// The fewest characters the words left after the cut keep, so a short quote (`a `let``) never owns a form by its
    /// first words.
    const DISTINCTIVE: usize = 20;

    /// The messages quoted by the row `id` of `gaps`, or `None` when it has no such row or the row has no `P0001` column.
    fn of_row(gaps: &str, id: &str) -> Option<QuotedMessages> {
        let line = gaps.lines().find(|line| line.starts_with(&format!("| {id} |")))?;
        let unescaped = line.replace("\\|", "\u{1}");
        let column = unescaped.split('|').map(str::trim).find(|cell| cell.starts_with("`P0001`:"))?;
        let messages = column.split('"').skip(1).step_by(2).map(|quote| quote.replace('\u{1}', "|")).collect();
        Some(QuotedMessages { messages })
    }

    /// Whether one of the messages is the message of the form worded `text`.
    fn names_form(&self, text: &str) -> bool {
        self.messages.iter().any(|quote| QuotedMessages::message_names(quote, text))
    }

    /// Where the last context clause of `text` starts: the last opener in it, taken with the comma right before it
    /// (`, in ..` is one clause), or `None` when the words have no clause.
    fn context_clause(text: &str) -> Option<usize> {
        let opener = |at: &usize| text.is_char_boundary(*at) && QuotedMessages::CONTEXT_OPENERS.iter().any(|opener| text[*at..].starts_with(opener));
        let body = QuotedMessages::BODY_DETAILS.iter().find(|detail| text.ends_with(*detail));
        let last = match body {
            Some(detail) => text.len() - detail.len(),
            None if text.ends_with(',') => text.len() - 1,
            None => (0..text.len()).rev().find(opener)?,
        };
        let joined = last > 0 && text[..last].ends_with(',') && !text[last..].starts_with(',');
        Some(if joined { last - 1 } else { last })
    }

    /// Whether the last `{}` of `text` is its context clause, the body the form is raised in (`a `let` of a pattern that
    /// is no name in {}`): such a form is shared by the bodies that fill it, so no one gap owns it.
    fn detail_is_context(text: &str) -> bool {
        QuotedMessages::BODY_DETAILS.iter().any(|detail| text.ends_with(detail))
    }

    /// Whether `quote` is `text`, or `text` without its last context clause when what is left keeps `DISTINCTIVE`
    /// characters, with each `{}` of the words read as the detail it stands for (any non-empty text).
    fn message_names(quote: &str, text: &str) -> bool {
        let cut = QuotedMessages::context_clause(text).map(|start| &text[..start]).filter(|words| words.len() >= QuotedMessages::DISTINCTIVE);
        QuotedMessages::fills(quote, text) || cut.is_some_and(|words| QuotedMessages::fills(quote, words))
    }

    /// Whether `quote` is `words` with each `{}` filled by a non-empty detail.
    fn fills(quote: &str, words: &str) -> bool {
        let pieces: Vec<&str> = words.split("{}").collect();
        let (first, last) = (pieces[0], pieces[pieces.len() - 1]);
        if pieces.len() == 1 {
            return quote == words;
        }
        let Some(mut rest) = quote.strip_prefix(first) else { return false };
        for piece in &pieces[1..pieces.len() - 1] {
            let detail = rest.chars().next().map_or(0, char::len_utf8);
            let Some(found) = rest.get(detail..).and_then(|after| after.find(piece)) else { return false };
            rest = &rest[detail + found + piece.len()..];
        }
        rest.len() > last.len() && rest.ends_with(last)
    }
}

/// A form names `Gap(id)` only when that `GAPS.md` row quotes the form's message in its `P0001` column. GAPS quotes a
/// message whole, or abbreviated by leaving off its trailing context clause (`a `while` or `loop` in a `fn` called inside
/// a `ddx`` for the words `..: it has no finite symbolic reading`; `a `match` arm whose pattern binds a name` for
/// `.., in a function that returns an `Event``), and fills a `{}` with an example detail (`value input port of type
/// `module ..``). Only the last context clause is left off, a clause opens with a reason, a body or a moment (never any ` in `), and the
/// words left keep at least 20 characters, so a quote cannot own a form by its first words alone. The
/// row's prose is never read: L74's prose mentions "an assignment to a field or an element", a form it does not own. A form
/// whose last `{}` is its context clause (the body it is raised in, shared by ddx and event-function bodies) has no
/// `Gap` owner: each body is its own gap.
#[test]
fn every_gap_owner_names_a_gaps_row() {
    let gaps = RefusalTable::gaps();
    for (_, row) in RefusalTable::entries() {
        if let RefusalOwner::Gap(id) = row.owner {
            assert!(!QuotedMessages::detail_is_context(row.text), "{:?} names `{id}` as its owner but its last `{{}}` is the body it is raised in (`{}`): a shared form stays `Unswept`", row.form, row.text);
            let quoted = QuotedMessages::of_row(&gaps, id).unwrap_or_else(|| panic!("the form {:?} names `{id}` as its owner and GAPS.md has no such row with a `P0001` column", row.form));
            assert!(quoted.names_form(row.text), "{:?} names `{id}` as its owner but that row's `P0001` column quotes none of {:?} as its words `{}`", row.form, quoted.messages, row.text);
        }
    }
}

/// A form owned by a task of the plan (`Task(id)`) names a task the plan of spec-closure has, and its row of the refusal ledger
/// names that task in its outcome cell, in parentheses: the table and the ledger say one owner.
#[test]
fn every_task_owner_names_a_task_of_the_plan_and_its_ledger_row() {
    let plan = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.specs/features/spec-closure/tasks.md")).expect("the plan is readable");
    let ledger = RefusalLedger::read();
    for (form, row) in RefusalTable::entries() {
        let RefusalOwner::Task(id) = row.owner else { continue };
        assert!(plan.contains(&format!("#### {id}:")), "{form:?} names the task `{id}`, which the plan of spec-closure does not have");
        let key = RefusalLedger::key_of(&form);
        let ledgered = ledger.rows.iter().find(|ledgered| format!("{}::{}", ledgered.family, ledgered.variant) == key).unwrap_or_else(|| panic!("the ledger has no row for {key}"));
        assert!(ledgered.outcome.contains(&format!("({id})")), "{key} is owned by `{id}` in the table, and its ledger row's outcome `{}` does not name it", ledgered.outcome);
    }
}

#[test]
fn the_unswept_count_only_shrinks() {
    let swept = RefusalTable::entries().iter().filter(|(_, row)| row.owner == RefusalOwner::Unswept).count();
    let recorded: usize = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/unswept_count.txt")).expect("the count is recorded").trim().parse().expect("the count is a number");
    assert!(swept <= recorded, "{swept} forms are `Unswept`, the record holds {recorded}: a new form needs an owner (`Gap(id)`), the count never grows");
    assert_eq!(swept, recorded, "{swept} forms are `Unswept`: write {swept} in tests/support/unswept_count.txt (the count only shrinks)");
}

#[test]
fn each_form_words_live_in_one_row() {
    let mut seen: std::collections::BTreeMap<&str, RefusedForm> = std::collections::BTreeMap::new();
    for (form, row) in RefusalTable::entries() {
        if let Some(first) = seen.insert(row.text, form.clone()) {
            panic!("the words `{}` are the row of {first:?} and of {form:?}: a form's words are defined in exactly one row", row.text);
        }
    }
}

/// One row of `tests/support/refusal_ledger.tsv`: where a refused form sits in the design's refusal map.
struct LedgerRow {
    family: String,
    variant: String,
    sub_family: String,
    outcome: String,
    phase: String,
}

/// The refusal ledger of spec-closure, read from `tests/support/refusal_ledger.tsv`.
struct RefusalLedger {
    rows: Vec<LedgerRow>,
}

impl RefusalLedger {
    /// The sub-family the design's map leaves unnamed (design item D-1).
    const UNNAMED: &'static str = "unnamed by any sub-family (design D-1)";

    /// The ledger, read from its file; a malformed line fails loud.
    fn read() -> RefusalLedger {
        let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/refusal_ledger.tsv")).expect("the ledger is readable");
        let rows = text.lines().filter(|line| !line.starts_with('#') && !line.trim().is_empty()).map(RefusalLedger::parse).collect();
        RefusalLedger { rows }
    }

    /// One ledger line of five tab-separated cells.
    fn parse(line: &str) -> LedgerRow {
        let cells: Vec<&str> = line.split('\t').collect();
        assert_eq!(cells.len(), 5, "a ledger row has five cells (family, variant, sub-family, outcome, phase): {line}");
        assert!(cells.iter().all(|cell| !cell.trim().is_empty()), "a ledger row has an empty cell: {line}");
        LedgerRow { family: cells[0].into(), variant: cells[1].into(), sub_family: cells[2].into(), outcome: cells[3].into(), phase: cells[4].into() }
    }

    /// The family and variant key of a form of the table, written family, two colons, variant, read off its `Debug` text (`Value(ArrayOf)`).
    fn key_of(form: &RefusedForm) -> String {
        let text = format!("{form:?}");
        let (family, rest) = text.split_once('(').expect("a refused form prints as Family(Variant)");
        format!("{family}::{}", rest.trim_end_matches(')'))
    }

    /// How many rows of the table each family declares, in the order of the design's sum, less the two rows that left with the
    /// nature body (the quantity of a nature among the items, the probe through an access name among the analog forms), the
    /// unreachable `ConstWithoutValue` of the values that phase 3b deleted, and the `MethodOn` of the values that the lookup
    /// by rank emptied (a method no rank of the lookup gives is `E0161` on every type), and the three `Method..OnThisReceiver`
    /// of the carrier methods, which became the codes of a receiver with no impl; less the value input left out and the call
    /// that leaves out an argument inside a `ddx`, whose value became `Omittable::omitted()` (§3.2.2); less the named argument
    /// of a constructor, which became the `E0140` of every callee with no parameter names (§3.2.4); less the call of a trait
    /// function with no `self`, whose `Self` became the type expected (§1.4.4); less the default of a type the constant
    /// evaluator could not build, since every default is built by the one per-part builder, the written `impl` first (H.8 rule 4);
    /// less the whole `Generics` family, whose rows run or carry the code of their rule. The `?` of a model's own `Try` inside a
    /// closure, which round 2 of 4g added, left again when a closure got its own exit. Less the four forms nothing raised outside
    /// the `Generics` family, which round 5 of the elaboration lane of 4h deleted: the two of the constant evaluator's function
    /// arguments (a function bound by a pattern that is no name, an argument with neither a value nor a function) and the two
    /// `Option` forms of the values. Less the tolerance that is not a constant or a param, which lane 5e emptied when the
    /// checker came to judge every tolerance and `max` by its stage, through a value input at the caller's argument (rows 15,
    /// 17 and 19). Less the whole `Constant` family, which the evaluator emptied: each form is evaluated, or is the `E0180`, `E0104` or
    /// `E0106` of §1.5. Plus the one the v6a-check round 6 added (whether an `Option` is given, read through a form the
    /// presence probe does not follow yet, GAPS L111), a value form, which the probe following the flow of a local empties.
    /// Less the `str` bound by a module-body `let` and `parse_table` or `parse_hex` outside a `const`, which
    /// are legal. Plus the `str` value asked as an IR constant (§1.2.9), a value form since the `Constant` family went. Less the
    /// rows the phase 6 lanes emptied (`Option` as an enum, function values, params of elaboration-value types, references,
    /// structure chosen by a value, guarded arms), counted on the joined tree.
    /// Plus the one the join added for a device site after an exit whose condition reads an assigned `let`.
    /// Plus the one of a function that holds a site used as a value (GAPS L113) and the four a parent's read of a child's
    /// `analog` `let` is refused by (GAPS L116), which their owners empty. Less two: a plain module placed by a module
    /// with a result, or inside an `analog` block, is an instance (§8.3). Less two more: the feedback of a `let` whose value
    /// holds the placement, which is legal (§8.3.5), and an expression at an `out` port, which the checker refuses first (`E0314`).
    /// Less 49: the array with gaps, the reaches by name and the forms of structure.
    /// Less eight value forms: the seven whose check with no answer is now `P0004` and the one
    /// emptied where a call of a declaration that is no function has the code of its rule. Less the whole `Digital` family, the port
    /// of a bundle signal's initial value and the read of a whole array of carriers: each form of phase 8 runs or has the code of its rule.
    fn family_sums() -> [(&'static str, usize); 6] {
        [("Value", 167), ("Analog", 56), ("Structure", 1), ("Pattern", 18), ("Item", 23), ("EventFunction", 11)]
    }
}

#[test]
fn the_ledger_names_every_row_of_the_table_once() {
    let ledger = RefusalLedger::read();
    let mut ledgered: Vec<String> = ledger.rows.iter().map(|row| format!("{}::{}", row.family, row.variant)).collect();
    ledgered.sort();
    let mut table: Vec<String> = RefusalTable::entries().iter().map(|(form, _)| RefusalLedger::key_of(form)).collect();
    table.sort();
    let doubled: Vec<&String> = ledgered.windows(2).filter(|pair| pair[0] == pair[1]).map(|pair| &pair[0]).collect();
    assert!(doubled.is_empty(), "the ledger names these rows twice: {doubled:?}");
    let missing: Vec<&String> = table.iter().filter(|key| ledgered.binary_search(key).is_err()).collect();
    assert!(missing.is_empty(), "the table has rows the ledger does not name: {missing:?}");
    let unknown: Vec<&String> = ledgered.iter().filter(|key| table.binary_search(key).is_err()).collect();
    assert!(unknown.is_empty(), "the ledger names rows the table has not: {unknown:?}");
    assert_eq!(ledger.rows.len(), 276, "the table of spec-closure has 510 rows, less the two T474 deleted with the nature body, the one 3b deleted, the one T152 emptied, the three T161 emptied, the two T170 emptied (a value input and a `ddx` argument left out), the one T172 emptied (a named argument of a constructor) and the one T173 emptied (a trait function with no `self`), and the one the 4f merge emptied (the default of a type the evaluator could not build), plus the one the 4e merge gave T279 (an `Event` passed as `self`), less the one T192 deleted (a call of a primitive's name, which is `E0180` as the call of any value that is no function) and the two T192 emptied (`logic` of a pattern that is no literal where no `Logic<N>` is expected and a parser whose array type is not written, both the `E0181` of any generic call whose parameter nothing gives), less the one T195 deleted (a carrier of a one-variant enum, which is a carrier like any other), plus the one round 2 of 4g added (`?` of a model's own `Try` inside a closure), less that one, which T540 deleted (a closure has its own exit), less the nine of the `Generics` family T200 emptied, less the four outside it nothing raised, which round 5 of the elaboration lane of 4h deleted, less the one lane 5e emptied (a tolerance that is not a constant or a param, judged by its stage), plus the one T257 added (an enum whose tag has more than 64 levels, L110), plus the one the v6a-check round 6 added (a presence read through a form the probe does not follow, GAPS L111, owner T660), less the 96 of the `Constant` family T264 deleted, less the one T607 emptied (a `str` bound by a module-body `let`) and the one T751 emptied (`parse_table` or `parse_hex` outside a `const`), plus the `str` value asked as an IR constant, moved from the `Constant` family, less the two T755 emptied (a `str` the run chooses is a value in a comparison and as the message of `expect`), plus the two the 6c verification added (a `sum` through a written `impl Add` at run time, GAPS L114, and a cast to a width written as a const expression, L115), less the two T310 emptied, less the two T313 emptied, less the 49 T324 to T326 emptied, less the width that is no integer literal, which nothing raised");
}

#[test]
fn the_ledger_sums_match_the_families() {
    let ledger = RefusalLedger::read();
    let mut total = 0;
    for (family, expected) in RefusalLedger::family_sums() {
        let counted = ledger.rows.iter().filter(|row| row.family == family).count();
        assert_eq!(counted, expected, "the family {family} has {counted} ledger rows, the design's sum is {expected}");
        total += counted;
    }
    assert_eq!(total, 276, "the six sums add up to 276 = 167 + 56 + 1 + 18 + 23 + 11 (less the 49 T324 to T326 emptied, less the two T310 emptied, a plain module placed by a module with a result or inside an `analog` block, which is an instance, and the two T313 emptied, the feedback of a value that holds the placement and an expression at an `out` port, `E0314` first; less the 24 the phase 6 lanes emptied and the join of the stack recounted; before them 510 less the three rows of T192, the two rows of T474, the one of 3b, the one of T152, the three of T161, the two of T170, the one of T172, the one of T173, the one of T195 and the one of the 4f merge, plus the one of T279 the 4e merge added and the one of round 2 of 4g, less the one of T540, less the nine of the `Generics` family T200 emptied, less the four outside it round 5 of the elaboration lane of 4h deleted, less the one lane 5e emptied, plus the one of the v6a-check round 6, plus the one T257 added, less the 96 of the `Constant` family T264 deleted, less the one T607 emptied and the one T751 emptied, plus the `str` value asked as an IR constant, less the two T755 emptied), plus the two the 6c verification added (a `sum` through a written `impl Add` at run time, GAPS L114, and a cast to a width written as a const expression, L115), less the seven T376 deleted and the one T374 emptied, less the 30 phase 8 emptied, the `Digital` family whole, less the width that is no integer literal, which nothing raised");
}

/// The seventeen rows (twenty-one before `MethodOnThisReceiver`, `PrimitiveWithNoSignatureRow`, `ThatIsNotConstantOrParam` and `TargetThatIsNotCarrierOfThis` were emptied) no sub-family of the design's refusal map names (design item D-1), each with the outcome and the task that
/// empties it: the table "The twenty-one refusal rows no sub-family names" of `tasks.md`, in the order of the ledger.
struct UnnamedRows;

impl UnnamedRows {
    /// Family, variant, outcome, task and the phase of that task, the order of the ledger.
    const EXPECTED: [(&'static str, &'static str, &'static str, &'static str, &'static str); 17] = [
        ("Value", "ComparisonOfValuesThatAreNeitherFloatBoolNorInteger", "E0180", "T302", "6"),
        ("Value", "IndexOfValueThatIsNotArray", "E0180", "T302", "6"),
        ("Value", "IsEmptyOfRangeWithMissingBound", "implemented", "T302", "6"),
        ("Value", "LengthOrBoundThatIsNotInteger", "E0180", "T302", "6"),
        ("Value", "MethodOutsideCatalogue", "E0161", "T302", "6"),
        ("Value", "NameOfWhichHasFieldsUsedAs", "E0161", "T302", "6"),
        ("Value", "NameWithNoValueHere", "E0161", "T302", "6"),
        ("Value", "NodeOfChildReadAsValue", "E0180", "T302", "6"),
        ("Value", "PatternOtherThanNameOrTupleOf", "implemented", "T302", "6"),
        ("Value", "PatternWithFieldsThatNamesNoVariant", "E0161", "T302", "6"),
        ("Value", "ResolvedCarrierWhoseDriveTypeHasNo", "E0187", "T302", "6"),
        ("Value", "ThatReadsParam", "implemented (T1)", "T302", "6"),
        ("Value", "TuplePatternOverValueThatIsNot", "E0180", "T302", "6"),
        ("Value", "ValueThatIsNotArray", "E0180", "T302", "6"),
        ("Value", "WhereThatIsNotBool", "E0318", "T302", "6"),
        ("Analog", "GeneratedNodeOutsideGenerationThatDeclaresIt", "implemented (F7.1)", "T303", "6"),
        ("Analog", "IndexOfValueThatIsNoArray", "E0180", "T303", "6"),
    ];

    /// The ledger's own outcome cell of a row: the outcome, then the task in parentheses.
    fn outcome_cell(outcome: &str, task: &str) -> String {
        format!("{outcome} ({task})")
    }
}

#[test]
fn ref10_ac4_task_breakdown_enumerate_outcome_rows_no_sub() {
    let ledger = RefusalLedger::read();
    let unnamed: Vec<(&str, &str, String, &str)> =
        ledger.rows.iter().filter(|row| row.sub_family == RefusalLedger::UNNAMED).map(|row| (row.family.as_str(), row.variant.as_str(), row.outcome.clone(), row.phase.as_str())).collect();
    let expected: Vec<(&str, &str, String, &str)> = UnnamedRows::EXPECTED.iter().map(|(family, variant, outcome, task, phase)| (*family, *variant, UnnamedRows::outcome_cell(outcome, task), *phase)).collect();
    assert_eq!(unnamed, expected, "the seventeen rows no sub-family pattern names, each with its outcome, its task and the phase of that task");
}

#[test]
fn diag02_ac1_define_the_codes_0_3_p0001_means() {
    // DIAG-02 AC 1: §0.3 defines the `P` codes, `P0001` a valid form not implemented and `P0004` a failed invariant, and
    // the refusal the front end words is the first
    let index = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec/index.md")).expect("the index of the spec is readable");
    let row = |code: &str| index.lines().find(|line| line.trim_start().starts_with(&format!("| `{code}` |"))).unwrap_or_else(|| panic!("§0.3 has no row for {code}")).to_string();
    assert!(row("P0001").contains("valid by this specification and not implemented"), "{}", row("P0001"));
    assert!(row("P0004").contains("invariant of the implementation failed"), "{}", row("P0004"));
    assert_eq!(Refusal::of(ValueForm::Assignment).diagnostic(Span::default()).code, "P0001");
}
