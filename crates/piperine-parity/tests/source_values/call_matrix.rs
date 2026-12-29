//! The call matrix of merge point 4g (rounds 5 and 6; §1.4.2, §3.7.8, §3.8.7): every call form (a generic function, a generic
//! method, a method of a generic `impl`, a trait path, UFCS of both methods, the dot, `==`, a generic method of the trait, a
//! closure argument, a generic trait `Tg<R>` with its argument fixed or open) × the float width of its operands (all open,
//! the first or a later one fixed as `f32` or `f64`) × the impls (`G<f32>` alone, or with `G<f64>` in both orders) × the
//! method (written, or the trait's default over it), each cell an expected value or code written from the rule in
//! `tests/fixes/call_matrix.tsv`, never read back. A cell with a value runs in a param value, an analog body and a reaction;
//! a cell with a code is refused by that one code in all three, and no cell is silent.
//!
//! The rule each cell is written from: a candidate is an `impl`, never a function (a default method is the method of each
//! `impl` that does not write it); every parameter of the callee's signature is a fresh variable when an `impl` is weighed
//! (`Self` the `impl`'s self type, the trait's parameters the `impl`'s trait arguments, the method's own parameters what the
//! argument holds); the receiver meets the self type and every argument its parameter before any choice, an argument that
//! waits for its type (a closure) not weighed; then the one `impl` left runs. The `f32` impls are reversed (`0.1` against
//! `0.1` is false: 2), the `f64` ones are not (1). With both impls: all open is `E0181` (two `impl`s take an open float
//! literal, the part I row of `E0181`); a width fixed anywhere, first or later, runs its impl (2 or 1). With the `f32` impl
//! alone: open or `f32` runs it (2). An `f64`, first or later, leaves no impl, so the width is `f64`, which the position then
//! refuses (§1.4.2), each form by its own code:
//! - a bound (a generic function, a generic method, a method of a generic `impl`, their UFCS): `G<f64>` does not satisfy the
//!   bound, `E0187` (§3.8, the part I row of `E0187`);
//! - a trait path: `G<f64>` does not implement the trait, `E0187` (as `Shared::others(x)` is, the `E0224` row of §2);
//! - the dot: `G<f64>` has no such method, `E0161` (as `x.others()` is, the `E0224` row of §2, §3.7.8);
//! - `==`: operands the operator does not accept, `E0180` (the part I row of `E0180`, §1.5).
//!
//! The `mixed` cells are written by hand from the same rule, over `call_matrix_mixed.msl`: an `impl` that takes a default and
//! one that writes the method are two candidates, so an open receiver both take is `E0181`, and a width fixed anywhere runs
//! the one it leaves (32 by the default, 640 by the written method); a default of a generic trait reads the trait's
//! parameters as the arguments of the `impl` that gives it (`Ts<f32>`, `Ts<f64>`), so `s(1.0f32)` and `s(1.0f64)` run the
//! two `impl`s (672), and an open argument both take is `E0181`.
//!
//! The `integer` cells (§1.4.9) weigh an unsuffixed integer literal by every integer type its value fits, over
//! `Tk<N>` (written and default), a generic function over `T: Tk<N>`, `Add` and `Lift`, each written for `u8` (2) and `i32` (1),
//! in both orders, or for `u8` and `u16` (1). `7` fits `u8` and `i32`: the default `i32` decides (1); `300` and `-3` fit `i32`
//! alone (1); `7u8` runs the `u8` impl (2). Over `u8` and `u16`, `7` fits both and neither is `i32`: `E0181`; `300` fits `u16`
//! alone (1). A literal whose values no impl's type holds is skipped, weighed by its type alone: `-3` over `u8` and `u16` is
//! taken by both and neither takes `i32`, so it is `E0181` by every form. A suffixed `7i64` no impl takes is refused at the
//! argument, one mistake one diagnostic, by the code of the call's form (§3.2.18: "a method by the dot with an argument no
//! candidate takes is `E0161`, at that argument"): `E0161` by the dot (written or default); `E0187` by the trait's path `Tk::t`
//! ("a call by a trait's path (`Tr::f(x)`) or through a bound (`T::f(x)`) is `E0187` at that argument by the same rule") and
//! through a bound (`T: Tk<i64>` is not met); `E0180` by the operator and the lift. The `integer_weighing` cells are the six rows of round 6 (64, 7, 2.5
//! and 672, each compared to its value).
//!
//! The `integer_generic` cells weigh the literal against an `impl` that writes a const parameter (`impl<const M: usize>
//! Tk<Int<M>>`), which takes part in the choice as every `impl` does, over the same six forms and a function over `Int<M>`
//! that tells whether `M` is 32 (`const_fn`). Beside `u8` (2): `Int<M>` takes `7`, `300` and `-3` (1; the default `i32` decides
//! `7`), `7u8` runs the `u8` impl (2), and `7i64` is an `Int<64>` (1); a literal given to `Int<M>` binds `M` to its own width,
//! which the end of the body settles at 32 (1), `7i64` gives `M = 64` (2), and `7u8` is no `Int<M>` (`E0180`). The
//! `integer_generic_unsigned` cells write `UInt<M>` (1) beside `i64` (2): `7` and `300` are held by both and neither is
//! `i32`, `E0181`; `-3` is held by `i64` alone (2); `7u8` is a `UInt<8>` (1) and `7i64` runs the `i64` impl (2); the function over
//! `UInt<M>` gives `M = 32` to every unsuffixed literal (1), `M = 8` to `7u8` (2), and refuses `7i64` (`E0180`). Two
//! arguments given to one `Int<M>`, by a function and by the dot (`const_fn_two`, `dot_two`, whether `M` is 32), are one width:
//! two open literals settle at 32 (1); a `let` either of them is held in, fixed later as `i8` or `i64`, fixes `M` with it (2);
//! a suffixed `7i16` or `7i64` fixes `M` and the other literal with it (2); `1000` fixed with the other as `i8` is out of range
//! (`E0909`), and a `let` taken as `i16` by the call and later used as `i8` is refused (`E0180`). A literal given to `Int<M>`
//! fixes only its sign there, so a later use as `i64` gives `M = 64` (`let_i64_later`, 2). A function over `Float<M>`
//! (`const_fn_float`, whether `M` is 32) gives `M = 64` to an open float literal (2) and `M = 32` to `1.5f32` (1), and an
//! integer literal is no float (§1.4.3), so `7` does not unify with `Float<M>` (`E0180`, the part I row of `E0180`).
//! A const width ties the widths of the literals given to it, never their signs: `hu_w(1) + 2` over `Int<M> -> UInt<M>`
//! is 3 (1), `gx_w(1, 2u8)` over `Int<M>` and `UInt<M>` gives `M = 8` (2), and `hu_w(-1)` read as `u8` is 255 (1).
//! With one impl `Tf<Float<M>>`, the integer `7` is no `Float<M>`, so the choice leaves no impl and the argument is
//! refused where it is written, `E0180`, by the dot and the trait path; `1.5f32` gives `M = 32` (1) and an open `1.5` its
//! default 64 (2).
//! An `Int<N>` of a generic function lifts through `Lift<Int<M>>` (`w_lf`), whose `M` takes `N`, and never through `Lift<u8>`:
//! `w_lf(7i8)` and `w_lf(7)` are 1.
//! A method with `self` that `impl G<f32>` and `impl G<f64>` write, called by a path through `G`, runs the `impl` the owner's
//! arguments choose (`G::<f32>::k(G { v: 1.0 })` makes the `1.0` an `f32`, 1; `G::<f64>::k(..)` 2; `G::<u8>::k(..)` is `E0161`),
//! and with none written the receiver's type, as by the dot (`f32` 1, `f64` 2, an open float `E0181`). `Self::s()` in
//! `impl<T> Gs<T>` is the `s` of the method's instance (1).
//! A literal beside a caller's `UInt<N>` or `Int<N>` shares `N` in each instance (`cw_w(2u8)` 2, `cw_w(2u32)` 1, `cs_w(2i16)` 2,
//! `cs_w(2i32)` 1), and one no instance's width holds is `E0909` there (`cs_big(2i8)`). `Self::r()` in `impl<T> Gr<T>`, `r` written
//! by trait `impl`s alone, is chosen per instance (`Gr<f32>` 1, `Gr<f64>` 2), and an instance none writes `r` for is `E0161`.
//! A caller's `N` is opaque in its body (§3 rule 9): a literal joined to it and then used as an `i8` (`caller_width_after`), one
//! fixed as an `i8` before the call that joins it (`caller_width_first`), and `UInt<N>` bound to a `u8` (`caller_width_opaque`)
//! are each one `E0180`, one item set apiece.
use std::collections::BTreeSet;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use piperine_parity::buck_fixture::NetChanges;
use piperine_parity::contract::ToleranceContract;
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::project::ParityProject;
use piperine_parity::source::bytes::CarrierBytes;
use piperine_solver::prelude::{AnalysisContext, NodeIdentifier};

/// The oscillator the reaction bench is clocked by.
const OSC: &str = "module Osc(out clk: Bit = false) {\n    f: f64 = 500M where f > 0.0;\n}\n\
                   digital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }\n\
                   module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\n\
                   analog for Resistor { i(p, n) +> v(p, n) / r; }\n";

/// One cell of the matrix: the impls it runs over, what it is called, the call and what the rule gives it.
struct MatrixCell {
    /// The items file the cell runs over: `one`, `two`, `two_reversed`, `mixed` or one of the `integer` sets.
    impls: String,
    /// The cell's name: form, method and width.
    name: String,
    /// The call, a `bool`.
    call: String,
    /// The value the rule gives (`1` or `2`), or the one code it refuses the call with.
    expected: String,
}

impl MatrixCell {
    /// Every cell of `tests/fixes/call_matrix.tsv`.
    fn all() -> Vec<MatrixCell> {
        let text = std::fs::read_to_string(CallMatrix::fixtures().join("call_matrix.tsv")).expect("the matrix is readable");
        text.lines().skip(1).map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 6, "a row of six columns: {line}");
            MatrixCell { impls: fields[0].to_string(), name: format!("{}/{}/{}/{}", fields[0], fields[1], fields[2], fields[3]), call: fields[4].to_string(), expected: fields[5].to_string() }
        }).collect()
    }

    /// The value the rule gives the cell, when it gives one.
    fn value(&self) -> Option<f64> {
        self.expected.parse().ok()
    }

    /// The function `row<k>` the benches read the cell through.
    fn function(&self, k: usize) -> String {
        format!("fn row{k}() -> f64 {{ if ({}) {{ 1.0 }} else {{ 2.0 }} }}\n", self.call)
    }
}

/// The benches the matrix is run through: a param value (`BenchP`), an analog body (`BenchB`) and a reaction (`BenchD`).
struct CallMatrix;

impl CallMatrix {
    /// The directory of the fixtures.
    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixes")
    }

    /// The items file of `impls`.
    fn items(impls: &str) -> String {
        std::fs::read_to_string(Self::fixtures().join(format!("call_matrix_{impls}.msl"))).expect("the items are readable")
    }

    /// A design of `items` and the `rows`, written under `CARGO_TARGET_TMPDIR` as the project `name`, whose three benches read
    /// row `k` at the node `a<k>` (`BenchP`, `BenchB`) and the net `lv<k>` (`BenchD`).
    fn project(name: &str, items: &str, rows: &[&MatrixCell]) -> ParityProject {
        let mut source = format!("{OSC}{items}");
        for (k, row) in rows.iter().enumerate() {
            source.push_str(&row.function(k));
            source.push_str(&format!("module B{k}(p: Electrical) {{}}\nanalog for B{k} {{ v(p, gnd) +> row{k}(); }}\n"));
            source.push_str(&format!("module D{k}(in clk: Bit, out lv: Bit<f64> = 0.0) {{}}\ndigital for D{k} {{ on clk.rise() {{ lv <- row{k}(); }} }}\n"));
        }
        source.push_str("module P(p: Electrical) { level: f64 = 0.0; }\nanalog for P { v(p, gnd) +> level; }\n");
        let loads: String = (0..rows.len()).map(|k| format!("signal a{k}: Electrical; let load{k} = Resistor {{ r: 1k }}(a{k}, gnd); ")).collect();
        let params: String = (0..rows.len()).map(|k| format!("let s{k} = P {{ level: row{k}() }}(a{k}); ")).collect();
        let bodies: String = (0..rows.len()).map(|k| format!("let s{k} = B{k}(a{k}); ")).collect();
        let reactions: String = (0..rows.len()).map(|k| format!("signal lv{k}: Bit<f64>; let d{k} = D{k}(clk, lv{k}); ")).collect();
        source.push_str(&format!("module BenchP() {{ {loads}{params}}}\nmodule BenchB() {{ {loads}{bodies}}}\nmodule BenchD() {{ signal clk: Bit; let o = Osc(clk) {{ f: 200M }}; {reactions}}}\n"));
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("call_matrix");
        std::fs::create_dir_all(&dir).expect("a directory for the sources");
        let path = dir.join(format!("{name}.msl"));
        std::fs::write(&path, source).expect("the source is written");
        ParityProject::new(&path)
    }

    /// The potential of each node `a<k>` of `top` at the operating point, one compile for all rows.
    fn potentials(project: &ParityProject, top: &str, count: usize) -> Vec<f64> {
        let mut running = project.compile(top).unwrap_or_else(|r| panic!("{top}: {r}"));
        let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
        (0..count).map(|k| {
            let node = running.ir.node_at(&format!("{top}.a{k}")).unwrap_or_else(|| panic!("node a{k}"));
            solved.get_node(&NodeIdentifier::Anonymous(node.id().index())).unwrap_or_else(|| panic!("v(a{k})"))
        }).collect()
    }

    /// The codes the check and the elaboration of each bench refuse `project` with.
    fn codes(project: &ParityProject) -> Vec<BTreeSet<String>> {
        project.elaborate_each(&["BenchP", "BenchB", "BenchD"]).into_iter().map(|elaborated| match elaborated {
            Ok(_) => BTreeSet::new(),
            Err(rejection) => rejection.diagnostics.iter().map(|found| found.diagnostic.code.to_string()).collect(),
        }).collect()
    }

    /// The cells of `refused` whose benches are not refused by their one code. Each is a design of its own, so that one
    /// refusal hides no other, and each load reads the standard library: the cells are shared out over the threads of
    /// the machine, each thread writing a source of its own.
    fn refusal_misses(refused: &[&MatrixCell]) -> Vec<String> {
        let threads = std::thread::available_parallelism().map_or(1, NonZeroUsize::get);
        std::thread::scope(|scope| {
            let running: Vec<_> = (0..threads)
                .map(|thread| scope.spawn(move || refused.iter().skip(thread).step_by(threads).filter_map(|cell| Self::refusal_miss(&format!("refused{thread}"), cell)).collect::<Vec<String>>()))
                .collect();
            running.into_iter().flat_map(|thread| thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))).collect()
        })
    }

    /// What `cell` found when its benches, written as the project `name`, are not refused by its one code.
    fn refusal_miss(name: &str, cell: &MatrixCell) -> Option<String> {
        let project = Self::project(name, &Self::items(&cell.impls), &[cell]);
        let wanted: BTreeSet<String> = [cell.expected.clone()].into_iter().collect();
        let found = Self::codes(&project);
        (found != vec![wanted.clone(), wanted.clone(), wanted]).then(|| format!("{}: `{}` wants {}, found {found:?}", cell.name, cell.call, cell.expected))
    }
}

#[test]
fn every_call_form_of_the_matrix_meets_the_rule() {
    let cells = MatrixCell::all();
    assert_eq!(cells.len(), 695, "thirty-one calls × five widths × three impl sets, fourteen mixed cells, six integer forms × five widths × three impl sets, the six integer rows of round 6, seven const-generic integer forms × five widths × two impl sets, two two-argument const-generic forms × nine widths, a literal fixed after its `Int<M>`, three `Float<M>` widths three literals of both signs given to one const width four calls of the one `Float<M>` impl two lifts of an `Int<N>` of a generic function, eight owner paths, five literals beside a caller's width, three rank-2 `Self` reads and three caller widths a fixed width refuses");
    // every cell is judged, and every miss is listed at once: the matrix is read whole
    let mut misses: Vec<String> = Vec::new();
    // the cells with a code: each one alone, refused by that one code in every bench
    let refused: Vec<&MatrixCell> = cells.iter().filter(|cell| cell.value().is_none()).collect();
    misses.extend(CallMatrix::refusal_misses(&refused));
    // the cells with a value: all of one impl set in one design, by value in a param value, an analog body and a reaction
    for impls in ["one", "two", "two_reversed", "mixed", "integer", "integer_reversed", "integer_unsigned", "integer_weighing", "integer_generic", "integer_generic_unsigned", "owner_path"] {
        let rows: Vec<&MatrixCell> = cells.iter().filter(|cell| cell.impls == impls && cell.value().is_some()).collect();
        let project = CallMatrix::project(impls, &CallMatrix::items(impls), &rows);
        for top in ["BenchP", "BenchB"] {
            for (row, found) in rows.iter().zip(CallMatrix::potentials(&project, top, rows.len())) {
                let wanted = row.value().expect("a value");
                if !ToleranceContract::DC_VOLTAGE.holds(wanted, found) {
                    misses.push(format!("{} in {top}: `{}` wants {wanted}, found {found}", row.name, row.call));
                }
            }
        }
        let seen = BuiltDesign::of(&project, "BenchD").run(10e-9, 1e-9);
        for (k, row) in rows.iter().enumerate() {
            let wanted = row.value().expect("a value");
            if NetChanges::first_edge_value(&seen, &format!("BenchD.lv{k}")) != CarrierBytes::real(wanted) {
                misses.push(format!("{} in a reaction: `{}` wants {wanted}", row.name, row.call));
            }
        }
    }
    assert!(misses.is_empty(), "{} cells miss the rule:\n{}", misses.len(), misses.join("\n"));
}
