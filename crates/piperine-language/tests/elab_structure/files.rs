//! Scope: files read at elaboration (`piperine_language::elaboration::IncludedFiles`, spec part VI §20): `include_str` in a `const` gives the file's text, the path resolved beside
//! the source file, each resolved path read once; an unreadable file is `E0612` naming the
//! resolved path, a file that is not UTF-8 is `E0613` with the byte offset of the first invalid
//! sequence; a file that changes later changes nothing until the design is elaborated again.


use std::path::{Path, PathBuf};

use piperine_ir::{TypeConstant, IrReal};
use piperine_language::elaboration::{CompositeKind, ConstEval, ConstFault, ConstTree, Elaborator, FileFault};
use piperine_language::pom::{DeclarationId, DeclarationKind, Design, Reflect};
use piperine_language::types::Types;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// A package of root files on disk (`tests/fixtures/files`), the design read from one and a const of it.
struct FilePackage;

impl FilePackage {
    /// The path of the fixture `name`.
    fn path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/files").join(name)
    }

    /// The design of the root file at `path`, read from disk; it must hold no diagnostic of its own.
    fn design(path: &Path) -> Design {
        let design = Design::builder().root_file(path).build();
        assert!(design.diagnostics().is_empty(), "{:?}", SourceElaboration::codes(design.diagnostics()));
        design
    }

    /// The `const` item named `name`.
    fn constant(design: &Design, name: &str) -> DeclarationId {
        design.declarations().into_iter().find(|decl| decl.name() == Some(name) && matches!(decl.kind(), DeclarationKind::Const(_))).unwrap_or_else(|| panic!("no const `{name}`")).id()
    }
}

/// The source text of a design that reads a file with `include_str`.
struct IncludedSource;

impl IncludedSource {
    /// A top whose child reads the `const` `name`, `include_str(file)`, in a reaction: the only
    /// place the subset takes a `str` (the `msg` of a `notes` record), so the `const` is reached.
    fn reading(name: &str, file: &str) -> String {
        format!(
            "const {name}: str = include_str(\"{file}\");\nmodule Cell(in clk: Bit) {{ }}\ndigital for Cell {{ on clk.rise() {{ emit(\"notes\", msg: {name}); }} }}\nmodule Top() {{ signal clk: Bit = false; let c = Cell(clk); }}\n"
        )
    }
}

#[test]
fn include_str_reads_the_file_beside_the_source() {
    // PI-08 AC 1, §20 rule 2: `const T: str = include_str("data.txt");` is the text of the file
    // that sits beside the source file holding it, whatever the working directory is.
    let design = FilePackage::design(&FilePackage::path("reads.msl"));
    let types = Types::check(&design, "Top").expect("the source is in the subset");
    let mut eval = ConstEval::new(&design, &types);
    let text = eval.text(FilePackage::constant(&design, "T")).expect("the file is readable");
    assert_eq!(&*text, "first line\nsecond line\n");
    let ir = Elaborator::new(&design).run("Top");
    assert!(ir.is_ok(), "elaboration reads the file without a diagnostic: {:?}", ir.err().map(|d| SourceElaboration::codes(&d)));
}

#[test]
fn a_constant_read_where_an_argument_may_be_lifted_is_reached() {
    // §3.2.3, §20: an argument at a `Lift` position is typed once, so the `const` it reads is reached once and stays reached
    // whether the argument is passed or lifted: the file of `include_str` is read and its absence is `E0612`; a `str?`
    // parameter is taken (`Option` is an enum), so there is no second diagnostic
    let source = "const T: str = include_str(\"missing_file.txt\");\nfn pick(s: str?) -> f64 { 1.0 }\nmodule Top() { signal a: Electrical; }\nanalog for Top { v(a, gnd) +> pick(T); }\n";
    let err = SourceElaboration::run(source, "Top").expect_err("the file is absent");
    assert_eq!(SourceElaboration::codes(&err), ["E0612"]);
}

#[test]
fn an_unreadable_file_is_e0612_naming_the_path() {
    // PI-08 AC 3, §20 `E0612`: the report names the resolved path, beside the source file.
    let path = FilePackage::path("unreadable.msl");
    let design = FilePackage::design(&path);
    let err = Elaborator::new(&design).run("Top").expect_err("the file is absent");
    assert_eq!(SourceElaboration::codes(&err), ["E0612"]);
    let resolved = FilePackage::path("missing.txt");
    assert!(err[0].diagnostic.message.contains(&resolved.display().to_string()), "{}", err[0].diagnostic.message);
    // D14: a source with no directory (an in-memory one) resolves a relative path against nothing.
    let in_memory = SourceElaboration::run(&IncludedSource::reading("T", "data.txt"), "Top").expect_err("no directory");
    assert_eq!(SourceElaboration::codes(&in_memory), ["E0612"]);
    assert!(in_memory[0].diagnostic.message.contains("no directory"), "{}", in_memory[0].diagnostic.message);
}

#[test]
fn a_file_that_is_not_utf8_is_e0613_with_the_offset() {
    // PI-08 AC 4, §20 rule 4: `latin.bin` is `valid ` (6 bytes) then `0xff`; the offset is the
    // first invalid byte, D15.
    let path = FilePackage::path("not_utf8.msl");
    let design = FilePackage::design(&path);
    let err = Elaborator::new(&design).run("Top").expect_err("the file is not UTF-8");
    assert_eq!(SourceElaboration::codes(&err), ["E0613"]);
    let message = &err[0].diagnostic.message;
    assert!(message.contains(&FilePackage::path("latin.bin").display().to_string()) && message.contains("at byte 6"), "{message}");
    let types = Types::check(&design, "Top").expect("the source is in the subset");
    let mut eval = ConstEval::new(&design, &types);
    match eval.text(FilePackage::constant(&design, "L")) {
        Err(ConstFault::File { fault: FileFault::NotUtf8 { offset, .. }, .. }) => assert_eq!(offset, 6),
        other => panic!("expected the offset of the first invalid sequence, got {other:?}"),
    }
}

/// A directory of its own under the temporary one, removed when it drops.
struct Scratch {
    directory: PathBuf,
}

impl Scratch {
    /// A new empty directory named for `case`.
    fn new(case: &str) -> Scratch {
        let directory = std::env::temp_dir().join(format!("piperine-elab-files-{case}-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a scratch directory");
        Scratch { directory }
    }

    /// Write `text` to `name` in the directory and give its path.
    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.directory.join(name);
        std::fs::write(&path, text).expect("a scratch file");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

#[test]
fn a_changed_file_needs_a_new_elaboration() {
    // PI-08 AC 5, §20 rule 3: the text is read once; a change to the file reaches nothing until a
    // new elaboration reads it again.
    let scratch = Scratch::new("changed");
    scratch.write("data.txt", "before");
    let root = scratch.write("top.msl", &IncludedSource::reading("T", "data.txt"));
    let design = FilePackage::design(&root);
    let types = Types::check(&design, "Top").expect("the source is in the subset");
    let mut eval = ConstEval::new(&design, &types);
    let decl = FilePackage::constant(&design, "T");
    assert_eq!(&*eval.text(decl).expect("readable"), "before");
    scratch.write("data.txt", "after");
    assert_eq!(&*eval.text(decl).expect("readable"), "before", "the same elaboration keeps the text it read");
    let mut again = ConstEval::new(&design, &types);
    assert_eq!(&*again.text(decl).expect("readable"), "after", "a new elaboration reads the file again");
}

#[test]
fn one_file_named_twice_is_read_once() {
    // §20 rule 3: two `const`s naming `data.txt` open it once.
    let design = FilePackage::design(&FilePackage::path("reads.msl"));
    let types = Types::check(&design, "Top").expect("the source is in the subset");
    let mut eval = ConstEval::new(&design, &types);
    let (first, second) = (eval.text(FilePackage::constant(&design, "T")).expect("readable"), eval.text(FilePackage::constant(&design, "U")).expect("readable"));
    assert_eq!(first, second);
    assert_eq!(eval.files_read(), 1, "one resolved path, one read");
}

impl IncludedSource {
    /// A source whose `const` `name` of type `ty` is `parser(include_str(file))`, read in `analog` so the checker reaches it.
    pub fn source(name: &str, ty: &str, parser: &str, file: &str) -> String {
        format!("const {name}: {ty} = {parser}(include_str(\"{file}\"));\nmodule Top() {{ }}\nanalog for Top {{ let x = {name}[0]; }}\n")
    }
}

/// Elaborates a package of root files: the folded tree of a const, and the diagnostics of a refused source.
struct PackageElaboration;

impl PackageElaboration {
    /// The folded tree of `const` `name` of the package at `root`, or the diagnostics of elaborating it.
    pub fn folded(root: &Path, name: &str) -> Result<ConstTree, Vec<String>> {
        let design = FilePackage::design(root);
        let types = Types::check(&design, "Top").map_err(|found| found.iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>())?;
        ConstEval::new(&design, &types).constant_tree(FilePackage::constant(&design, name)).map_err(|fault| vec![format!("{fault:?}")])
    }

    /// The diagnostics (code and message) elaborating the package at `root` gives.
    pub fn refused(scratch: &Scratch, source: &str) -> Vec<(String, String)> {
        let root = scratch.write("top.msl", source);
        let design = FilePackage::design(&root);
        Elaborator::new(&design).run("Top").expect_err("the text is refused").iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect()
    }
}

/// The source text of a `table_model` contribution, and the diagnostics elaborating it gives.
struct TableModelSource;

impl TableModelSource {
    /// A source whose `analog` block contributes `table_model(v(a), T, control)`, `T` being `samples` written out.
    pub fn table_model_source(samples: &str, count: usize, control: &str) -> String {
        format!("const T: [(f64, f64); {count}] = [{samples}];\nmodule Top() {{ signal a: Electrical; }}\nanalog for Top {{ i(a) +> table_model(v(a), T, \"{control}\"); }}\n")
    }

    /// The codes and messages of elaborating `source` with `Top` as the top.
    pub fn refusals(source: &str) -> Vec<(String, String)> {
        SourceElaboration::run(source, "Top").expect_err("the table model is refused").iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect()
    }
}

/// The trees of the values the tests expect.
struct Trees;

impl Trees {
    /// The value of the enum `Option` that holds `held`: `None`, its first variant, or `Some`, its second.
    pub fn option(held: Option<ConstTree>) -> ConstTree {
        ConstTree::Composite { kind: CompositeKind::Variant(u32::from(held.is_some())), parts: held.into_iter().collect() }
    }

    /// The tree of the real `value`.
    pub fn real(value: f64) -> ConstTree {
        ConstTree::Scalar(TypeConstant::Real(IrReal::new(value)))
    }


    /// The tree of the integer `value`.
    pub fn integer(value: i128) -> ConstTree {
        ConstTree::Scalar(TypeConstant::Integer(value))
    }

    /// The tree of the `bool` `value`.
    pub fn boolean(value: bool) -> ConstTree {
        ConstTree::Scalar(TypeConstant::Bool(value))
    }

    /// The tree of a float of another format than `f64`, by its bit pattern.
    pub fn float_bits(pattern: u128) -> ConstTree {
        ConstTree::Scalar(TypeConstant::FloatBits(pattern))
    }

    /// The tree of the tuple of `parts`.
    pub fn tuple(parts: Vec<ConstTree>) -> ConstTree {
        ConstTree::Composite { kind: CompositeKind::Tuple, parts }
    }

    /// The tree of the array of `parts`.
    pub fn array(parts: Vec<ConstTree>) -> ConstTree {
        ConstTree::Composite { kind: CompositeKind::Array, parts }
    }

}

#[test]
fn parse_table_reads_64_rows_in_order() {
    // PI-09 AC 1, §22.6.4 rule 3 and the resolutions: one row per line, whitespace columns, blank lines skipped, `#` comments, SI suffixes.
    // Row k is `k * 0.1` then `k` mA (`k m`): the 64 pairs come in the file's order.
    let scratch = Scratch::new("table64");
    let mut text = String::from("# the measured I-V of the diode\n\n");
    for k in 0..64 {
        text.push_str(&format!("{} {k}m  # row {k}\n", f64::from(k) * 0.1));
        if k == 10 {
            text.push_str("\n");
        }
    }
    scratch.write("diode_iv.tbl", &text);
    let root = scratch.write("top.msl", &IncludedSource::source("IV", "[(f64, f64); 64]", "parse_table", "diode_iv.tbl"));
    let ConstTree::Composite { kind: CompositeKind::Array, parts } = PackageElaboration::folded(&root, "IV").expect("the table folds") else { panic!("an array") };
    assert_eq!(parts.len(), 64);
    for (k, row) in parts.iter().enumerate() {
        let ConstTree::Composite { kind: CompositeKind::Tuple, parts: pair } = row else { panic!("a pair") };
        assert_eq!(pair, &[Trees::real(k as f64 * 0.1), Trees::real(format!("{k}e-3").parse::<f64>().expect("a real"))], "row {k}");
    }
    // a table of one number per row is an array of `f64`
    scratch.write("one.tbl", "1k\n2.5\n");
    let root = scratch.write("one.msl", &IncludedSource::source("T", "[f64; 2]", "parse_table", "one.tbl").replace("[0]", "[1]"));
    assert_eq!(PackageElaboration::folded(&root, "T").expect("folds"), ConstTree::Composite { kind: CompositeKind::Array, parts: vec![Trees::real(1000.0), Trees::real(2.5)] });
}

#[test]
fn a_table_of_the_wrong_shape_is_e0614_naming_file_and_row() {
    // PI-09 AC 3, §22.6.4 rule 5, §20: a row with another number of columns than the type's, or another number of rows, is `E0614`
    // naming the file and the row.
    let scratch = Scratch::new("shape");
    scratch.write("wide.tbl", "1 2\n3 4 5\n");
    let found = PackageElaboration::refused(&scratch, &IncludedSource::source("T", "[(f64, f64); 2]", "parse_table", "wide.tbl"));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0614");
    assert!(found[0].1.contains("wide.tbl") && found[0].1.contains("row 2"), "names the file and the row: {}", found[0].1);
    scratch.write("short.tbl", "1 2\n");
    let found = PackageElaboration::refused(&scratch, &IncludedSource::source("T", "[(f64, f64); 2]", "parse_table", "short.tbl"));
    assert_eq!(found[0].0, "E0614", "{found:?}");
    assert!(found[0].1.contains("short.tbl") && found[0].1.contains("1 rows"), "{}", found[0].1);
}

#[test]
fn a_token_that_is_not_a_real_is_e0706() {
    // PI-09 AC 4, §22.6.4 rule 6: `abc` on the third line is no real literal: `E0706` naming the file, the row and the token; so are `inf` and an exponent with an SI suffix (`1e-3k`, Appendix A.2 rule 4).
    let scratch = Scratch::new("token");
    for (name, text, token, row) in [("bad.tbl", "1 2\n\n3 abc\n", "abc", "row 3"), ("inf.tbl", "1 inf\n", "inf", "row 1"), ("exp.tbl", "1 1e-3k\n", "1e-3k", "row 1")] {
        scratch.write(name, text);
        let found = PackageElaboration::refused(&scratch, &IncludedSource::source("T", "[(f64, f64); 2]", "parse_table", name));
        assert_eq!(found[0].0, "E0706", "{name}: {found:?}");
        assert!(found[0].1.contains(name) && found[0].1.contains(row) && found[0].1.contains(&format!("`{token}`")), "{}", found[0].1);
    }
}

#[test]
fn an_infinite_row_value_is_e0706() {
    // PI-09 edge case: `1e999` is a real literal whose nearest `f64` is infinite, `E0706` naming the row.
    let scratch = Scratch::new("infinite");
    scratch.write("big.tbl", "1 2\n3 1e999\n");
    let found = PackageElaboration::refused(&scratch, &IncludedSource::source("T", "[(f64, f64); 2]", "parse_table", "big.tbl"));
    assert_eq!(found[0].0, "E0706", "{found:?}");
    assert!(found[0].1.contains("row 2") && found[0].1.contains("1e999") && found[0].1.contains("infinite"), "{}", found[0].1);
}

#[test]
fn each_cell_of_a_table_row_is_read_at_its_own_type() {
    // §22.6.4 rules 3 and 7: a row has one number per component of `Row`, each read at the type of its component; an
    // integer cell is an integer, a `bool` cell a `bool`, a float cell of another format rounded once from its text.
    let scratch = Scratch::new("cells");
    scratch.write("ub.tbl", "1 0\n2 1\n");
    let root = scratch.write("ub.msl", &IncludedSource::source("T", "[(u8, bool); 2]", "parse_table", "ub.tbl"));
    assert_eq!(
        PackageElaboration::folded(&root, "T").expect("folds"),
        Trees::array(vec![Trees::tuple(vec![Trees::integer(1), Trees::boolean(false)]), Trees::tuple(vec![Trees::integer(2), Trees::boolean(true)])])
    );
    // `f32` is the nearest `f32` of the text, `f64` the nearest `f64`; an SI suffix is a power of ten of the decimal text, rounded once with it
    scratch.write("fl.tbl", "0.1 0.1\n1.5u 1.5u\n");
    let root = scratch.write("fl.msl", &IncludedSource::source("T", "[(f32, f64); 2]", "parse_table", "fl.tbl"));
    let ConstTree::Composite { parts, .. } = PackageElaboration::folded(&root, "T").expect("folds") else { panic!("an array") };
    let (first, second) = (Trees::float_bits(u128::from(0.1f32.to_bits())), Trees::float_bits(u128::from("1.5e-6".parse::<f32>().expect("an f32").to_bits())));
    assert_eq!(parts[0], Trees::tuple(vec![first, Trees::real(0.1)]));
    assert_eq!(parts[1], Trees::tuple(vec![second, Trees::real(1.5e-6)]));
    // `.5` and `-.5` are numbers (the resolution of §22.6.4) in every format
    scratch.write("dot.tbl", ".5 .5\n-.5 -.5\n");
    let root = scratch.write("dot.msl", &IncludedSource::source("T", "[(f32, f64); 2]", "parse_table", "dot.tbl"));
    let ConstTree::Composite { parts, .. } = PackageElaboration::folded(&root, "T").expect("folds") else { panic!("an array") };
    assert_eq!(parts[0], Trees::tuple(vec![Trees::float_bits(u128::from(0.5f32.to_bits())), Trees::real(0.5)]));
    assert_eq!(parts[1], Trees::tuple(vec![Trees::float_bits(u128::from((-0.5f32).to_bits())), Trees::real(-0.5)]));
    // a row of a struct, an array and an `Option`: one token per leaf, `none` for an absent cell
    scratch.write("mix.tbl", "-5 1 2 none\n7 3 4 9\n");
    let source = "struct Pair { a: i16, b: [u8; 2] }\nconst T: [(Pair, Option<u8>); 2] = parse_table(include_str(\"mix.tbl\"));\nmodule Top() { }\nanalog for Top { let x = T[0]; }\n";
    let root = scratch.write("mix.msl", source);
    let ConstTree::Composite { parts, .. } = PackageElaboration::folded(&root, "T").expect("folds") else { panic!("an array") };
    let pair = |a: i128, b: [i128; 2]| ConstTree::Composite { kind: CompositeKind::Struct, parts: vec![Trees::integer(a), Trees::array(vec![Trees::integer(b[0]), Trees::integer(b[1])])] };
    let option = |held: Vec<ConstTree>| Trees::option(held.into_iter().next());
    assert_eq!(parts[0], Trees::tuple(vec![pair(-5, [1, 2]), option(Vec::new())]));
    assert_eq!(parts[1], Trees::tuple(vec![pair(7, [3, 4]), option(vec![Trees::integer(9)])]));
}

#[test]
fn integer_and_si_cells_are_read_exactly_from_their_decimal_text() {
    // §22.6.4 and Appendix A.2 rule 6: an integer cell is read from its digits, not through `f64`, at any width; an SI suffix
    // is a power of ten of the text, so `4.7n` is `4.7e-9` and `3.3p` is `3.3e-12` to the bit.
    let scratch = Scratch::new("exact");
    scratch.write("big.tbl", "9007199254740993.0\n");
    let root = scratch.write("big.msl", &IncludedSource::source("T", "[u64; 1]", "parse_table", "big.tbl"));
    assert_eq!(PackageElaboration::folded(&root, "T").expect("folds"), Trees::array(vec![Trees::integer(9_007_199_254_740_993)]), "2^53 + 1 is exact");
    scratch.write("si.tbl", "4.7n 3.3p\n");
    let root = scratch.write("si.msl", &IncludedSource::source("T", "[(f64, f64); 1]", "parse_table", "si.tbl"));
    assert_eq!(PackageElaboration::folded(&root, "T").expect("folds"), Trees::array(vec![Trees::tuple(vec![Trees::real(4.7e-9), Trees::real(3.3e-12)])]));
    scratch.write("fraction.tbl", "1.000000000000000001k\n");
    let found = PackageElaboration::refused(&scratch, &IncludedSource::source("T", "[u16; 1]", "parse_table", "fraction.tbl"));
    assert_eq!(found[0].0, "E0706", "{found:?}");
    assert!(found[0].1.contains("`1.000000000000000001k`") && found[0].1.contains("fraction"), "{}", found[0].1);
    // a value of 2^128 or more in a wide integer, and the largest `u128`, are read in full
    // (the wide value is compared with a one read from its own table and shifted 128 places, which no literal of that width spells)
    scratch.write("one.tbl", "1\n");
    for (name, ty, text, expected) in [("max", "u128", "340282366920938463463374607431768211455e0", "340282366920938463463374607431768211455u128"), ("wide", "UInt<192>", "340282366920938463463374607431768211456", "ONE[0] << 128u32")] {
        scratch.write(&format!("{name}.tbl"), &format!("{text}\n"));
        let source = format!("const T: [{ty}; 1] = parse_table(include_str(\"{name}.tbl\"));\nconst ONE: [{ty}; 1] = parse_table(include_str(\"one.tbl\"));\nconst SAME: bool = T[0] == {expected};\nmodule Top() {{ }}\nanalog for Top {{ let x = SAME; }}\n");
        let root = scratch.write(&format!("{name}.msl"), &source);
        assert_eq!(PackageElaboration::folded(&root, "SAME").expect("folds"), ConstTree::Scalar(TypeConstant::Bool(true)), "{ty}: {text}");
    }
}

#[test]
fn an_option_cell_of_several_columns_is_none_in_each_or_none_in_all() {
    // §22.6.4: an `Option` of k leaves is k columns; `None` is `none` in each of them, and otherwise each inner part is read at its
    // own type, so a `none` beside a value is the `E0706` of the `f64` leaf that reads it, naming the file, the row and the token.
    let scratch = Scratch::new("optionrows");
    scratch.write("two.tbl", "none none\n1 2\n");
    let root = scratch.write("two.msl", &IncludedSource::source("T", "[Option<(f64, f64)>; 2]", "parse_table", "two.tbl"));
    let ConstTree::Composite { parts, .. } = PackageElaboration::folded(&root, "T").expect("folds") else { panic!("an array") };
    assert_eq!(parts[0], Trees::option(None));
    // an `Option` is an ordinary variant of the enum of `std`: `None` its first with no part, `Some` its second with one
    assert_eq!(parts[0], ConstTree::Composite { kind: CompositeKind::Variant(0), parts: Vec::new() });
    assert!(matches!(&parts[1], ConstTree::Composite { kind: CompositeKind::Variant(1), parts } if parts.len() == 1), "{:?}", parts[1]);
    assert_eq!(parts[1], Trees::option(Some(Trees::tuple(vec![Trees::real(1.0), Trees::real(2.0)]))));
    scratch.write("mixed.tbl", "none 2\n1 2\n");
    let found = PackageElaboration::refused(&scratch, &IncludedSource::source("T", "[Option<(f64, f64)>; 2]", "parse_table", "mixed.tbl"));
    assert_eq!(found[0].0, "E0706", "{found:?}");
    assert!(found[0].1.contains("mixed.tbl") && found[0].1.contains("row 1") && found[0].1.contains("`none` is not a real literal"), "{}", found[0].1);
    scratch.write("late.tbl", "1 2\n1 none\n");
    let found = PackageElaboration::refused(&scratch, &IncludedSource::source("T", "[Option<(f64, f64)>; 2]", "parse_table", "late.tbl"));
    assert_eq!(found[0].0, "E0706", "{found:?}");
    assert!(found[0].1.contains("late.tbl") && found[0].1.contains("row 2") && found[0].1.contains("`none` is not a real literal"), "{}", found[0].1);
}

#[test]
fn a_nested_option_cell_reads_its_own_none() {
    // §22.6.4: an `Option` is `None` only when all its columns are `none`; otherwise it is `Some` and each inner part is read by
    // its own type's rule, so an inner `Option<f64>` reads `none` as `None`, and a leaf that is no `Option` refuses it.
    let scratch = Scratch::new("nestedoption");
    scratch.write("nested.tbl", "none 2\nnone none\n1 2\n");
    let root = scratch.write("nested.msl", &IncludedSource::source("T", "[Option<(Option<f64>, f64)>; 3]", "parse_table", "nested.tbl"));
    let ConstTree::Composite { parts, .. } = PackageElaboration::folded(&root, "T").expect("folds") else { panic!("an array") };
    let option = |held: Vec<ConstTree>| Trees::option(held.into_iter().next());
    assert_eq!(parts[0], option(vec![Trees::tuple(vec![option(Vec::new()), Trees::real(2.0)])]), "`none 2` is Some((None, 2))");
    assert_eq!(parts[1], option(Vec::new()), "`none none` is None at the outermost Option");
    assert_eq!(parts[2], option(vec![Trees::tuple(vec![option(vec![Trees::real(1.0)]), Trees::real(2.0)])]), "`1 2` is Some((Some(1), 2))");
    // a `none` read by an integer or a `bool` leaf of a `Some` is that leaf's own refusal
    for (name, ty, text, why) in [("int.tbl", "[Option<(u8, Option<u8>)>; 1]", "none 3\n", "`none` is not a real literal"), ("flag.tbl", "[Option<(Option<u8>, bool)>; 1]", "4 none\n", "`none` is not a `bool`")] {
        scratch.write(name, text);
        let found = PackageElaboration::refused(&scratch, &IncludedSource::source("T", ty, "parse_table", name));
        assert_eq!(found[0].0, "E0706", "{name}: {found:?}");
        assert!(found[0].1.contains(name) && found[0].1.contains("row 1") && found[0].1.contains(why), "{name}: {}", found[0].1);
    }
}

#[test]
fn an_option_of_no_column_is_no_table_row() {
    // §22.6.4 rule 7: an `Option` whose inner type has no leaf could never be `None` (`none` in each of no column), so it does not
    // implement `TableRow`: `E0180`, as `()` is.
    let scratch = Scratch::new("emptyoption");
    scratch.write("empty.tbl", "1\n");
    for ty in ["[(f64, Option<[f64; 0]>); 1]", "[(f64, Option<Empty>); 1]", "[(f64, Option<()>); 1]"] {
        let source = IncludedSource::source("T", ty, "parse_table", "empty.tbl").replace("const T", "struct Empty {}\nconst T");
        let root = scratch.write("empty.msl", &source);
        let codes = PackageElaboration::folded(&root, "T").expect_err("the row type is refused");
        assert_eq!(codes, vec!["E0180".to_string()], "{ty}");
    }
    // an `Option` with a leaf beside an empty array is a row: one column, `none` for `None`
    scratch.write("kept.tbl", "1 none\n");
    let root = scratch.write("kept.msl", &IncludedSource::source("T", "[(f64, Option<(f64, [f64; 0])>); 1]", "parse_table", "kept.tbl"));
    let option = Trees::option(None);
    assert_eq!(PackageElaboration::folded(&root, "T").expect("folds"), Trees::array(vec![Trees::tuple(vec![Trees::real(1.0), option])]));
}

#[test]
fn a_float_cell_with_no_digit_is_e0706() {
    // §22.6.4: a number has a digit; `.`, `-.`, `.e5` and `.k` are no real literal in a cell of any float width, `E0706` naming the
    // file, the row and the token, as in an `f64` cell.
    let scratch = Scratch::new("nodigit");
    for ty in ["f16", "f32", "f64", "f128"] {
        for token in [".", "-.", ".e5", ".k"] {
            let name = format!("{ty}.tbl");
            scratch.write(&name, &format!("1\n{token}\n"));
            let found = PackageElaboration::refused(&scratch, &IncludedSource::source("T", &format!("[{ty}; 2]"), "parse_table", &name));
            assert_eq!(found[0].0, "E0706", "{ty} {token}: {found:?}");
            assert!(found[0].1.contains(&name) && found[0].1.contains("row 2") && found[0].1.contains(&format!("`{token}` is not a real literal")), "{ty} {token}: {}", found[0].1);
        }
    }
}

#[test]
fn a_cell_that_does_not_parse_at_its_type_is_e0706() {
    // §22.6.4 rule 6: a cell outside the range of its integer type, a non-integral number or a token that is no number (`1-2`)
    // in an integer cell and a word that is no `bool` are `E0706` naming the file, the row and the token.
    let scratch = Scratch::new("badcells");
    for (name, text, token, why) in [("big.tbl", "1 1\n256 1\n", "256", "does not fit u8"), ("neg.tbl", "-1 1\n2 1\n", "-1", "does not fit u8"), ("frac.tbl", "2.5 1\n2 1\n", "2.5", "not an integer"), ("dash.tbl", "1-2 1\n2 1\n", "1-2", "is not a real literal"), ("flag.tbl", "1 maybe\n2 1\n", "maybe", "not a `bool`")] {
        scratch.write(name, text);
        let found = PackageElaboration::refused(&scratch, &IncludedSource::source("T", "[(u8, bool); 2]", "parse_table", name));
        assert_eq!(found[0].0, "E0706", "{name}: {found:?}");
        assert!(found[0].1.contains(name) && found[0].1.contains(&format!("`{token}`")) && found[0].1.contains(why), "{name}: {}", found[0].1);
    }
}

#[test]
fn parse_hex_reads_words_at_their_addresses() {
    // PI-09 AC 2, §22.6.4 resolution: the `$readmemh` format: words in order from address 0, `_` inside a word, `//` and
    // `/* */` comments, and `@address` records that move where the next word goes.
    let scratch = Scratch::new("hex");
    // `@0` then 8 words, comments of both forms and a `_` inside a word
    scratch.write("full.hex", "// boot image\n@0 DE_AD /* between words */ BEEF 7 9 00ff 01 /* two\nlines */ 02 03\n");
    let root_full = scratch.write("full.msl", &IncludedSource::source("ROM", "[u32; 8]", "parse_hex", "full.hex"));
    let ConstTree::Composite { kind: CompositeKind::Array, parts } = PackageElaboration::folded(&root_full, "ROM").expect("the image folds") else { panic!("an array") };
    assert_eq!(parts, [Trees::integer(0xDEAD), Trees::integer(0xBEEF), Trees::integer(7), Trees::integer(9), Trees::integer(0xFF), Trees::integer(1), Trees::integer(2), Trees::integer(3)]);
    // the addresses move the next word: `@4` then `@2`
    scratch.write("moved.hex", "@4 0a 0b\n@0 01 02\n@2 03 04\n");
    let root_moved = scratch.write("moved.msl", &IncludedSource::source("ROM", "[u8; 6]", "parse_hex", "moved.hex"));
    let ConstTree::Composite { parts, .. } = PackageElaboration::folded(&root_moved, "ROM").expect("folds") else { panic!("an array") };
    assert_eq!(parts, [Trees::integer(1), Trees::integer(2), Trees::integer(3), Trees::integer(4), Trees::integer(0xa), Trees::integer(0xb)]);
}

#[test]
fn unknown_and_high_impedance_digits_are_e0706_integers_hold_no_unknown() {
    // PI-09 AC 2 and the §22.6.4 resolution (explicit-unknowns, MD-78: no integer holds an unknown level): a digit `x` or `z` is
    // `E0706` naming the file, the row and the word.
    let scratch = Scratch::new("hexunknown");
    for word in ["0x", "zz", "1X"] {
        scratch.write("u.hex", &format!("00\n{word}\n"));
        let found = PackageElaboration::refused(&scratch, &IncludedSource::source("ROM", "[u8; 2]", "parse_hex", "u.hex"));
        assert_eq!(found[0].0, "E0706", "{word}: {found:?}");
        assert!(found[0].1.contains("u.hex") && found[0].1.contains("row 2") && found[0].1.contains(&format!("`{word}`")) && found[0].1.contains("unknown"), "{}", found[0].1);
    }
}

#[test]
fn an_address_the_text_does_not_write_is_e0614() {
    // PI-09 AC 3 (§22.6.4 resolution): an index the text never writes, and an address past the array, are `E0614`.
    let scratch = Scratch::new("hexaddress");
    scratch.write("gap.hex", "01 02 @3 04\n");
    let found = PackageElaboration::refused(&scratch, &IncludedSource::source("ROM", "[u8; 4]", "parse_hex", "gap.hex"));
    assert_eq!(found[0].0, "E0614", "{found:?}");
    assert!(found[0].1.contains("gap.hex") && found[0].1.contains("address 2"), "{}", found[0].1);
    scratch.write("past.hex", "01 02 03\n");
    let found = PackageElaboration::refused(&scratch, &IncludedSource::source("ROM", "[u8; 2]", "parse_hex", "past.hex"));
    assert_eq!(found[0].0, "E0614", "{found:?}");
    assert!(found[0].1.contains("past.hex") && found[0].1.contains("address 2") && found[0].1.contains("row 1"), "{}", found[0].1);
}

#[test]
fn a_word_that_is_not_hex_is_e0706() {
    // PI-09 AC 4: `g1` is no hexadecimal word, and `1ff` does not fit `u8`: each is `E0706` naming file, row and word.
    let scratch = Scratch::new("hexword");
    for (word, why) in [("g1", "not a hexadecimal word"), ("1ff", "does not fit 8 bits")] {
        scratch.write("w.hex", &format!("00\n{word}\n"));
        let found = PackageElaboration::refused(&scratch, &IncludedSource::source("ROM", "[u8; 2]", "parse_hex", "w.hex"));
        assert_eq!(found[0].0, "E0706", "{word}: {found:?}");
        assert!(found[0].1.contains("w.hex") && found[0].1.contains("row 2") && found[0].1.contains(&format!("`{word}`")) && found[0].1.contains(why), "{}", found[0].1);
    }
}

#[test]
fn a_bad_control_string_is_e0703() {
    // PI-10 AC 6, §22.2.15 rule 4: a control string that is not one interpolation character and up to two extrapolation characters is
    // `E0703`; the report names the string.
    for control in ["9", "", "1X", "1CLE", "C1"] {
        let found = TableModelSource::refusals(&TableModelSource::table_model_source("(0.0, 0.0), (1.0, 1.0)", 2, control));
        assert_eq!(found.len(), 1, "{control}: {found:?}");
        assert_eq!(found[0].0, "E0703", "{control}: {found:?}");
        assert!(found[0].1.contains(&format!("`{control}`")), "{}", found[0].1);
    }
    // every form of the table in §22.2.15 is accepted
    for control in ["D", "1", "2C", "3", "1LE", "3EC", "DCC"] {
        let samples = "(0.0, 0.0), (1.0, 1.0), (2.0, 4.0), (3.0, 9.0)";
        SourceElaboration::run(&TableModelSource::table_model_source(samples, 4, control), "Top").unwrap_or_else(|d| panic!("`{control}`: {:?}", SourceElaboration::codes(&d)));
    }
}

#[test]
fn non_increasing_abscissae_are_e0704() {
    // PI-10 AC 7, §22.2.15 rule 1: abscissae that do not strictly increase are `E0704` naming the first offending row (from 1).
    let found = TableModelSource::refusals(&TableModelSource::table_model_source("(0.0, 0.0), (1.0, 1.0), (1.0, 2.0), (0.5, 3.0)", 4, "1"));
    assert_eq!(found[0].0, "E0704", "{found:?}");
    assert!(found[0].1.contains("row 3"), "the first offending row is the third: {}", found[0].1);
}

#[test]
fn too_few_points_for_the_degree_is_e0704() {
    // PI-10 AC 7: a quadratic spline needs three points and a cubic one four.
    for (control, samples, count, needed) in [("2", "(0.0, 0.0), (1.0, 1.0)", 2, 3), ("3", "(0.0, 0.0), (1.0, 1.0), (2.0, 4.0)", 3, 4)] {
        let found = TableModelSource::refusals(&TableModelSource::table_model_source(samples, count, control));
        assert_eq!(found[0].0, "E0704", "{control}: {found:?}");
        assert!(found[0].1.contains(&format!("at least {needed}")), "{}", found[0].1);
    }
}

#[test]
fn a_one_row_table_under_discrete_control_is_e0704() {
    // PI-10 edge case: one sample is no table under `D` either.
    let found = TableModelSource::refusals(&TableModelSource::table_model_source("(0.0, 1.0)", 1, "D"));
    assert_eq!(found[0].0, "E0704", "{found:?}");
    assert!(found[0].1.contains("1 point"), "{}", found[0].1);
}
