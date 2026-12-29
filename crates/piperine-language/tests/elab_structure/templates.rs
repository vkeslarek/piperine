//! Scope: templates as elaboration values (`docs/spec` §8.4):
//! a template folds from a `const`, a param and the result of a function, two equal templates
//! are one value, a placement through any of them is the instance the written placement makes,
//! and a binning function places the module and params its arguments choose.


use piperine_ir::{TypeConstant, Ir, IrReal};
use piperine_language_fixtures::arena_paths::ArenaPaths;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// One module with a single param `cs`, its behavior reading it.
const CELL: &str = "module Cell(a: Electrical) { cs: f64 = 1.0; }\nanalog for Cell { i(a, gnd) +> v(a, gnd) * cs; }\n";

/// The instances of an elaborated design, read by path.
struct Placed;

impl Placed {
    /// The value of the first param of the instance at `path`.
    fn first_param(ir: &Ir, path: &str) -> TypeConstant {
        *ir.instance_at(path).unwrap_or_else(|| panic!("no instance {path}")).param(0).expect("the instance has a param")
    }

    /// The first param of the instance at `path` as a real.
    fn real(ir: &Ir, path: &str) -> TypeConstant {
        TypeConstant::Real(IrReal::new(match Self::first_param(ir, path) {
            TypeConstant::Real(value) => value.get(),
            other => panic!("not a real: {other:?}"),
        }))
    }
}

#[test]
fn templates_fold_from_constants_functions_and_two_levels_of_params() {
    // §8.4.1 (GN-21 AC 1) and §8.4.6 (GN-22 AC 3): a template from a `const`, from a function's result, and through two
    // template-typed params, places what the innermost binding names
    let from_const = format!("{CELL}const C1: Cell = Cell {{ cs: 30.0 }};\nmodule Top() {{ cell: Cell = C1; signal x: Electrical; let c1 = cell(x); }}");
    assert_eq!(Placed::first_param(&SourceElaboration::ir(&from_const, "Top"), "Top.c1"), TypeConstant::Real(IrReal::new(30.0)));
    let from_function = format!("{CELL}fn pick(big: bool) -> Cell {{ if big {{ Cell {{ cs: 2.0 }} }} else {{ Cell {{ cs: 1.0 }} }} }}\nmodule Top() {{ cell: Cell = pick(true); signal x: Electrical; let c1 = cell(x); }}");
    assert_eq!(Placed::first_param(&SourceElaboration::ir(&from_function, "Top"), "Top.c1"), TypeConstant::Real(IrReal::new(2.0)));
    let two_levels = format!(
        "{CELL}const C1: Cell = Cell {{ cs: 30.0 }};\nmodule Inner() {{ cell: Cell; signal x: Electrical; let c1 = cell(x); }}\nmodule Mid() {{ cell: Cell; let i = Inner {{ cell: cell }}(); }}\nmodule Top() {{ let m = Mid {{ cell: C1 }}(); }}"
    );
    let ir = SourceElaboration::ir(&two_levels, "Top");
    assert_eq!(Placed::first_param(&ir, "Top.m.i.c1"), TypeConstant::Real(IrReal::new(30.0)));
    // two equal templates are one value: one body variant of `Inner` for both bindings
    let equal = format!("{CELL}const C1: Cell = Cell {{ cs: 30.0 }};\nmodule Inner() {{ cell: Cell; signal x: Electrical; let c1 = cell(x); }}\nmodule Top() {{ let a = Inner {{ cell: C1 }}(); let b = Inner {{ cell: Cell {{ cs: 30.0 }} }}(); }}");
    let ir = SourceElaboration::ir(&equal, "Top");
    let bodies = |path: &str| ir.instance_at(path).map(|i| i.body().name().to_string());
    assert_eq!(bodies("Top.a"), bodies("Top.b"));
    assert_eq!(Placed::real(&ir, "Top.a.c1"), Placed::real(&ir, "Top.b.c1"));
}

#[test]
fn a_template_placement_is_identical_to_the_written_placement() {
    // §8.4.9 (GN-22 AC 1): `C1(x)`, `thirty()(x)`, `cell(x)` and `t(x)` (a body `let`) place the instance `Cell(x) { cs: 30.0 }` places
    let direct = SourceElaboration::ir(&format!("{CELL}module Top() {{ signal x: Electrical; let c1 = Cell(x) {{ cs: 30.0 }}; }}"), "Top");
    let through_const = format!("{CELL}const C1: Cell = Cell {{ cs: 30.0 }};\nmodule Top() {{ signal x: Electrical; let c1 = C1(x); }}");
    let through_function = format!("{CELL}fn thirty() -> Cell {{ Cell {{ cs: 30.0 }} }}\nmodule Top() {{ signal x: Electrical; let c1 = thirty()(x); }}");
    let through_param = format!("{CELL}module Top() {{ cell: Cell = Cell {{ cs: 30.0 }}; signal x: Electrical; let c1 = cell(x); }}");
    // a body `let` bound to a template is a holder like the others (finding 29), written before or after its placement
    let through_let = format!("{CELL}module Top() {{ signal x: Electrical; let t = Cell {{ cs: 30.0 }}; let c1 = t(x); }}");
    let through_let_after = format!("{CELL}module Top() {{ signal x: Electrical; let c1 = t(x); let t = Cell {{ cs: 30.0 }}; }}");
    // a `let` of a choice of templates that folds at elaboration (finding 31): an `if` over a param, a `match`, a block
    let through_if = format!("{CELL}module Top() {{ sel: bool = true; signal x: Electrical; let t = if sel {{ Cell {{ cs: 30.0 }} }} else {{ Cell {{ cs: 1.0 }} }}; let c1 = t(x); }}");
    let through_match = format!("{CELL}module Top() {{ n: u8 = 1; signal x: Electrical; let t = match n {{ 0 => Cell {{ cs: 1.0 }}, _ => Cell {{ cs: 30.0 }} }}; let c1 = t(x); }}");
    let through_block = format!("{CELL}module Top() {{ signal x: Electrical; let t = {{ Cell {{ cs: 30.0 }} }}; let c1 = t(x); }}");
    for source in [through_const, through_function, through_param, through_let, through_let_after, through_if, through_match, through_block] {
        let ir = SourceElaboration::ir(&source, "Top");
        assert_eq!(Placed::first_param(&ir, "Top.c1"), Placed::first_param(&direct, "Top.c1"), "{source}");
        assert_eq!(ir.instance_at("Top.c1").map(|i| i.body().name().to_string()), direct.instance_at("Top.c1").map(|i| i.body().name().to_string()), "{source}");
    }
}

#[test]
fn a_binning_function_places_the_module_it_chooses() {
    // §8.4.7 (GN-22 AC 3): the function reads the length param, so the param is structural and each length places its own
    // bin; the length that is not bound again takes its default's bin
    let source = format!(
        "{CELL}fn bin(len: f64) -> Cell {{ if len < 1.0 {{ Cell {{ cs: 0.3 }} }} else {{ Cell {{ cs: 0.6 }} }} }}\n\
         module Top() {{ len: f64 = 0.5; signal x: Electrical; let c1 = bin(len)(x); }}\n\
         module Parent() {{ let short = Top(); let long = Top {{ len: 2.0 }}(); }}"
    );
    let ir = SourceElaboration::ir(&source, "Parent");
    assert_eq!(Placed::first_param(&ir, "Parent.short.c1"), TypeConstant::Real(IrReal::new(0.3)));
    assert_eq!(Placed::first_param(&ir, "Parent.long.c1"), TypeConstant::Real(IrReal::new(0.6)));
}

/// A trait over module types, one module implementing it, and a probe that reads `vth()` of a template into a param default.
const MOSFET: &str = "trait Mosfet { fn vth(self) -> f64; }\n\
module Bsim4(d: Electrical) { vth0: f64 = 0.4; }\n\
impl Mosfet for Bsim4 { fn vth(self) -> f64 { self.vth0 + 0.1 } }\n\
impl Bsim4 { fn shifted(self, by: f64) -> Bsim4 { Bsim4 { vth0: self.vth0 + by } } }\n";

#[test]
fn a_module_impl_function_runs_on_a_template_at_elaboration() {
    // §3.1.4 (GN-23, the decision of 2026-11-22): `N1.vth()` in a param default runs the `impl` function with `self` the template,
    // its params readable; a method that returns another template places that one (binning)
    let probe = "module Probe() { vt: f64 = N1.vth(); signal p: Electrical; }\nanalog for Probe { v(p, gnd) +> vt; }\n";
    let source = format!("{MOSFET}const N1: Bsim4 = Bsim4 {{ vth0: 0.3 }};\n{probe}module Top() {{ let a = Probe(); }}");
    assert_eq!(Placed::first_param(&SourceElaboration::ir(&source, "Top"), "Top.a"), TypeConstant::Real(IrReal::new(0.3 + 0.1)));
    let shifted = format!("{MOSFET}const N1: Bsim4 = Bsim4 {{ vth0: 0.3 }};\nconst N2: Bsim4 = N1.shifted(0.2);\nmodule Probe() {{ vt: f64 = N2.vth(); signal p: Electrical; }}\nanalog for Probe {{ v(p, gnd) +> vt; }}\nmodule Top() {{ let a = Probe(); }}");
    let ir = SourceElaboration::ir(&shifted, "Top");
    let param = |name: &str| ir.instance_at("Top.a").and_then(|i| i.body().params().iter().position(|p| p.name == name).and_then(|at| i.param(at).copied())).expect(name);
    assert_eq!(param("vt"), TypeConstant::Real(IrReal::new(0.3 + 0.2 + 0.1)));
    // static dispatch through the bound: `N: Mosfet` picks the impl of the module the template names
    let bound = format!("{MOSFET}fn threshold<N: Mosfet>(n: N) -> f64 {{ n.vth() }}\nconst N1: Bsim4 = Bsim4 {{ vth0: 0.7 }};\nmodule Probe() {{ vt: f64 = threshold(N1); signal p: Electrical; }}\nanalog for Probe {{ v(p, gnd) +> vt; }}\nmodule Top() {{ let a = Probe(); }}");
    assert_eq!(Placed::first_param(&SourceElaboration::ir(&bound, "Top"), "Top.a"), TypeConstant::Real(IrReal::new(0.7 + 0.1)));
}

/// A cell with a `pub` storage node `sn` held at `cs`, a bank that places it through the callable param `cell`, and the
/// bank's `pub let c0`.
const BANK: &str = "module Dram(a: Electrical) { cs: f64 = 1.0; pub signal sn: Electrical; hidden: f64 = 3.0; }\n\
analog for Dram { i(a, gnd) +> v(a, gnd); i(sn, gnd) +> v(sn, gnd) - cs; }\n\
module Bank<C: Fn(Electrical)>(a: Electrical) { cell: C; pub let c0 = cell(a); }\n";

#[test]
fn instance_name_through_a_template_param_reads_the_concrete_module() {
    // §8.4.8 (GN-23 AC 3): `bank.c0.sn` is a node of the `Dram` the bank's template names, so a probe of it reads the
    // cell's own storage node and the design elaborates
    let source = format!(
        "{BANK}module Top() {{ signal x: Electrical; let bank = Bank::<_>(x) {{ cell: Dram {{ cs: 2.0 }} }}; signal probe: Electrical; }}\n\
         analog for Top {{ i(probe, gnd) +> v(probe, gnd) - v(bank.c0.sn); }}"
    );
    let ir = SourceElaboration::ir(&source, "Top");
    assert!(ir.instance_at("Top.bank.c0").is_some(), "the cell the template names is placed");
    assert_eq!(Placed::first_param(&ir, "Top.bank.c0"), TypeConstant::Real(IrReal::new(2.0)));
    // the probe reads the storage node of the cell the template places: the reached node of `Top` is that node
    let top = ir.instance_at("Top").expect("the top");
    let reached = top.body().nodes().iter().position(|node| node.name == "bank.c0.sn").expect("`Top` reaches `bank.c0.sn`");
    assert_eq!(top.node(reached).expect("a bound node").path(), "Top.bank.c0.sn");
}

#[test]
fn a_missing_item_through_a_template_param_is_e0343() {
    // §8.2.8, §8.4.8: at elaboration, an item the concrete module lacks is `E0161` (re-pinned from `E0343` by GEN-02 AC 2), one it
    // keeps private `E0343`
    for (item, code) in [("missing", "E0161"), ("hidden", "E0343")] {
        let source = format!(
            "{BANK}module Top() {{ signal x: Electrical; let bank = Bank::<_>(x) {{ cell: Dram {{ cs: 2.0 }} }}; signal probe: Electrical; }}\n\
             analog for Top {{ i(probe, gnd) +> v(probe, gnd) - v(bank.c0.{item}); }}"
        );
        let diagnostics = SourceElaboration::run(&source, "Top").expect_err("the item is out of reach");
        assert!(SourceElaboration::codes(&diagnostics).contains(&code.to_string()), "{item}: {diagnostics:?}");
    }
}

#[test]
fn a_node_of_a_child_of_a_child_is_reached_without_a_template() {
    // §8.2.8: `bank.c0.sn` names a `pub` node of the module a `pub let` of the bank places, a template or not
    let source = "module Dram(a: Electrical) { cs: f64 = 1.0; pub signal sn: Electrical; }\n\
        analog for Dram { i(a, gnd) +> v(a, gnd); i(sn, gnd) +> v(sn, gnd) - cs; }\n\
        module Bank(a: Electrical) { pub let c0 = Dram(a) { cs: 2.0 }; }\n\
        module Top() { signal x: Electrical; let bank = Bank(x); signal probe: Electrical; }\n\
        analog for Top { i(probe, gnd) +> v(probe, gnd) - v(bank.c0.sn); }";
    let ir = SourceElaboration::ir(source, "Top");
    let top = ir.instance_at("Top").expect("the top");
    let reached = top.body().nodes().iter().position(|node| node.name == "bank.c0.sn").expect("`Top` reaches `bank.c0.sn`");
    assert_eq!(top.node(reached).expect("a bound node").path(), "Top.bank.c0.sn");
}

#[test]
fn a_cell_of_a_generated_bank_is_read_through_its_indexes() {
    // §8.2.23, §8.4.8: `bank.cells[r][c].sn` names the storage node of the cell the iteration `(r, c)` places
    let source = "module Dram(a: Electrical) { cs: f64 = 1.0; pub signal sn: Electrical; }\n\
        analog for Dram { i(a, gnd) +> v(a, gnd); i(sn, gnd) +> v(sn, gnd) - cs; }\n\
        module Bank<C: Fn(Electrical), const ROWS: usize, const COLS: usize>(a: Electrical) { cell: C; for r in 0..ROWS { for c in 0..COLS { pub let cells = cell(a); } } }\n\
        module Top() { signal x: Electrical; let bank = Bank::<_, 2, 3>(x) { cell: Dram { cs: 2.0 } }; signal probe: Electrical; }\n\
        analog for Top { i(probe, gnd) +> v(probe, gnd) - v(bank.cells[1][2].sn); }";
    let ir = SourceElaboration::ir(source, "Top");
    let top = ir.instance_at("Top").expect("the top");
    let reached = top.body().nodes().iter().position(|node| node.name == "bank.cells[1][2].sn").expect("`Top` reaches the cell");
    assert_eq!(top.node(reached).expect("a bound node").path(), "Top.bank.cells[1][2].sn");
}

/// The source texts of designs built on template modules: a bank over a callable param, a swappable pair and a generic cell.
struct TemplateSources;

impl TemplateSources {
    /// A cell with a `pub` storage node and `pub` param `cs`, and a bank that places it through the callable param `cell` and reads
    /// the cell in its own analog block (`items` is the read).
    fn own_bank(visibility: &str, items: &str) -> String {
        format!(
            "module Dram(a: Electrical) {{ pub cs: f64 = 1.0; pub signal sn: Electrical; }}\n\
             analog for Dram {{ i(a, gnd) +> v(a, gnd); i(sn, gnd) +> v(sn, gnd) - cs; }}\n\
             module Bank<C: Fn(Electrical)>(a: Electrical) {{ cell: C; {visibility}let c0 = cell(a); }}\n\
             analog<C> for Bank<C> {{ {items} }}\n\
             module Top() {{ signal x: Electrical; {visibility}let bank = Bank::<_>(x) {{ cell: Dram {{ cs: 2.0 }} }}; }}"
        )
    }

    /// A swappable pair: `Pair<N: Mosfet + Fn(..)>` reads `fet.gain()` where `reads` puts it.
    fn mosfet_pair(params: &str, analog: &str) -> String {
        format!(
            "trait Mosfet {{ fn gain(self) -> f64; }}\n\
             module Square(g: Electrical, d: Electrical) {{ k: f64 = 1.0; }}\n\
             analog for Square {{ potential(d) +> k * v(g) * v(g); }}\n\
             impl Mosfet for Square {{ fn gain(self) -> f64 {{ self.k * 2.0 }} }}\n\
             module Linear(g: Electrical, d: Electrical) {{ k: f64 = 1.0; }}\n\
             analog for Linear {{ potential(d) +> k * v(g); }}\n\
             impl Mosfet for Linear {{ fn gain(self) -> f64 {{ self.k * 0.5 }} }}\n\
             module Pair<N: Mosfet + Fn(Electrical, Electrical)>(g: Electrical, d: Electrical) {{ fet: N; {params} signal s: Electrical; let left = fet(g, d); }}\n\
             analog<N> for Pair<N> {{ {analog} }}\n\
             module Top() {{ signal g: Electrical; signal d: Electrical; let a = Pair::<_>(g, d) {{ fet: Square {{ k: 3.0 }} }}; let b = Pair::<_>(g, d) {{ fet: Linear {{ k: 3.0 }} }}; }}"
        )
    }

    /// A generic module with a const parameter and a `where`, its behavior, and `tail` after it.
    fn generic_cell(tail: &str) -> String {
        format!(
            "module G<const N: usize>(a: Electrical) where N >= 1 {{ k: f64 = 1.0; }}\n\
             analog<N> for G<N> {{ i(a, gnd) +> v(a, gnd) * k; }}\n{tail}"
        )
    }
}

#[test]
fn instance_name_in_the_module_that_places_the_template_reads_the_concrete_module() {
    // §8.4.8: `v(c0.sn)` in the bank's own analog block names the storage node of the `Dram` the template places
    let ir = SourceElaboration::ir(&TemplateSources::own_bank("", "i(a, gnd) +> v(c0.sn);"), "Top");
    let bank = ir.instance_at("Top.bank").expect("the bank");
    let reached = bank.body().nodes().iter().position(|node| node.name == "c0.sn").expect("the bank reaches `c0.sn`");
    assert_eq!(bank.node(reached).expect("a bound node").path(), "Top.bank.c0.sn");
}

#[test]
fn a_non_node_item_through_a_template_reads_the_concrete_module() {
    // §8.4.8: `c0.cs` (a `pub` param), `c0.twice` (a `pub let` over it), a `let` with no type bound to the read and `bank.c0.cs`
    // from the parent read the `Dram` the template names, at its `cs = 2`; each takes the type its context wants
    let bank = |items: &str, extra: &str| {
        format!(
            "module Dram(a: Electrical) {{ pub cs: f64 = 1.0; pub let twice = cs * 2.0; pub signal sn: Electrical; }}\n\
             analog for Dram {{ i(a, gnd) +> v(a, gnd); i(sn, gnd) +> v(sn, gnd) - cs; }}\n\
             module Bank<C: Fn(Electrical)>(a: Electrical) {{ cell: C; pub let c0 = cell(a); signal p: Electrical; }}\n\
             analog<C> for Bank<C> {{ {items} }}\n\
             module Top() {{ signal x: Electrical; pub let bank = Bank::<_>(x) {{ cell: Dram {{ cs: 2.0 }} }}; signal q: Electrical; }}\n{extra}"
        )
    };
    for (items, extra, printed) in [
        ("i(p, gnd) +> c0.cs;", "", "b0.flow +> direct 2.0"),
        ("i(p, gnd) +> c0.cs * c0.twice;", "", "b0.flow +> direct (2.0 * (2.0 * 2.0))"),
        ("let g = c0.cs; i(p, gnd) +> -g;", "", "let g = 2.0"),
        ("if c0.cs > 1.0 { i(p, gnd) +> 1.0; }", "", "if (2.0 > 1.0)"),
        ("", "analog for Top { i(q, gnd) +> bank.c0.cs + bank.c0.twice; }", "b0.flow +> direct (2.0 + (2.0 * 2.0))"),
    ] {
        let printed_ir = SourceElaboration::ir(&bank(items, extra), "Top").print_structural();
        assert!(printed_ir.contains(printed), "{items}{extra}: {printed_ir}");
    }
}

#[test]
fn a_non_node_item_through_a_template_of_another_type_is_e0180_at_elaboration() {
    // §8.4.8, §3 rule 9: the read takes the type its context wants (`f64` in a contribution), and the concrete `n: u32` of the
    // module the template names is an error of the instantiation, naming both types
    let source = "module Dram(a: Electrical) { pub n: u32 = 3; }\nanalog for Dram { i(a, gnd) +> v(a, gnd); }\n\
                  module Bank<C: Fn(Electrical)>(a: Electrical) { cell: C; let c0 = cell(a); signal p: Electrical; }\n\
                  analog<C> for Bank<C> { i(p, gnd) +> c0.n; }\n\
                  module Top() { signal x: Electrical; let bank = Bank::<_>(x) { cell: Dram { } }; }";
    let diagnostics = SourceElaboration::run(source, "Top").expect_err("`n` is a `u32`");
    assert_eq!(SourceElaboration::codes(&diagnostics), ["E0180"]);
    assert!(diagnostics[0].diagnostic.message.contains("the item `n` of module `Dram` is `u32`, and the read wants `f64`"), "{diagnostics:?}");
}

#[test]
fn a_generated_cells_param_reads_the_iteration_its_indexes_name() {
    // §8.2.23, §8.4.8: `bank.cells[1].cs` reads the template's `cs` at the iteration 1, and `row.cells[2].k` the value the
    // placement in generation gives at the iteration 2; an iteration the loop does not make is `E0342`
    let modules = "module Dram(a: Electrical) { pub cs: f64 = 1.0; pub k: f64 = 0.0; }\nanalog for Dram { i(a, gnd) +> v(a, gnd) * cs; }\n\
                   module Bank<C: Fn(Electrical), const ROWS: usize>(a: Electrical) { cell: C; for r in 0..ROWS { pub let cells = cell(a); } }\n\
                   module Row(a: Electrical) { for r in 0..3 { pub let cells = Dram(a) { k: r as f64 }; } }\n\
                   module Top() { signal x: Electrical; let bank = Bank::<_, 2>(x) { cell: Dram { cs: 2.0 } }; let row = Row(x); signal q: Electrical; }\n";
    let printed = SourceElaboration::ir(&format!("{modules}analog for Top {{ i(q, gnd) +> bank.cells[1].cs + row.cells[2].k; }}"), "Top").print_structural();
    assert!(printed.contains("b0.flow +> direct (2.0 + 2.0)"), "{printed}");
    let diagnostics = SourceElaboration::run(&format!("{modules}analog for Top {{ i(q, gnd) +> bank.cells[2].cs; }}"), "Top").expect_err("no third row");
    assert_eq!(SourceElaboration::codes(&diagnostics), ["E0342"]);
}

#[test]
fn an_out_of_range_generated_cell_names_its_element_and_the_length_of_its_own_loop() {
    // §8.2.23, §8.4.8: on a 2x3 bank `[2][0]` is past the 2 rows and `[0][3]` past the 3 columns of row 0, whatever the flat count (6)
    let bank = "module Dram(a: Electrical) { cs: f64 = 1.0; pub signal sn: Electrical; }\n\
        analog for Dram { i(a, gnd) +> v(a, gnd); i(sn, gnd) +> v(sn, gnd) - cs; }\n\
        module Bank<C: Fn(Electrical), const ROWS: usize, const COLS: usize>(a: Electrical) { cell: C; for r in 0..ROWS { for c in 0..COLS { pub let cells = cell(a); } } }\n\
        module Top() { signal x: Electrical; let bank = Bank::<_, 2, 3>(x) { cell: Dram { cs: 2.0 } }; signal probe: Electrical; }\n";
    for (read, element, length) in [("bank.cells[2][0].sn", 2, 2), ("bank.cells[0][3].sn", 3, 3)] {
        let source = format!("{bank}analog for Top {{ i(probe, gnd) +> v(probe, gnd) - v({read}); }}");
        let diagnostics = SourceElaboration::run(&source, "Top").expect_err("the cell is past the generation");
        assert_eq!(SourceElaboration::codes(&diagnostics), ["E0342"], "{read}");
        let expected = format!("the element {element} of the generated array `cells` does not exist: it has {length}");
        assert!(diagnostics[0].diagnostic.message.contains(&expected), "{read}: {diagnostics:?}");
    }
}

#[test]
fn the_trait_of_a_combined_bound_dispatches_to_the_template_modules_impl() {
    // §8.4.5, §3.1.4: `fet.gain()` through `N: Mosfet + Fn(..)` runs the `impl Mosfet` of the module the template names, in a body
    // `let` and straight in the `analog` block; each placement keeps its own model's answer
    for analog in ["let gain = fet.gain(); potential(s) +> gain;", "potential(s) +> fet.gain();"] {
        let printed = SourceElaboration::ir(&TemplateSources::mosfet_pair("", analog), "Top").print_structural();
        let body_of = |model: &str| printed.split("\nbody ").find(|body| body.starts_with(&format!("\"Pair::<module `{model}`>"))).unwrap_or_else(|| panic!("no body for {model}: {printed}")).to_string();
        let (square, linear) = (body_of("Square"), body_of("Linear"));
        assert!(square.contains("direct 6.0") || square.contains("let gain = 6.0"), "{analog}: {square}");
        assert!(linear.contains("direct 1.5") || linear.contains("let gain = 1.5"), "{analog}: {linear}");
        assert!(!square.contains("1.5") && !linear.contains("6.0"), "{analog}: a body holds only its own model's gain");
    }
}

#[test]
fn a_template_of_a_generic_module_names_its_arguments() {
    // §8.4.3 (GN-21 AC 1): `G::<2> { k: 3.0 }(x)` placed in place, from a `const` of type `G<2>`, and through a param of a
    // callable bound each place the instance `G::<2>(x) { k: 3.0 }` places
    let direct = SourceElaboration::ir(&TemplateSources::generic_cell("module Top() { signal x: Electrical; let c = G::<2>(x) { k: 3.0 }; }"), "Top");
    let written = [
        "module Top() { signal x: Electrical; let c = G::<2> { k: 3.0 }(x); }",
        "const T: G<2> = G::<2> { k: 3.0 };\nmodule Top() { signal x: Electrical; let c = T(x); }",
        "module H<C: Fn(Electrical)>(a: Electrical) { cell: C; pub let c = cell(a); }\nmodule Top() { signal x: Electrical; pub let h = H::<_>(x) { cell: G::<2> { k: 3.0 } }; }",
    ];
    for tail in written {
        let ir = SourceElaboration::ir(&TemplateSources::generic_cell(tail), "Top");
        let path = if tail.contains("H::<_>") { "Top.h.c" } else { "Top.c" };
        let instance = ir.instance_at(path).unwrap_or_else(|| panic!("{tail}: no instance at {path}"));
        assert_eq!(instance.body().name(), "G::<2>", "{tail}");
        assert_eq!(Placed::first_param(&ir, path), Placed::first_param(&direct, "Top.c"), "{tail}");
    }
}

#[test]
fn two_templates_of_one_generic_module_with_different_arguments_are_two_values() {
    // §8.4.3: `G::<2> { k: 3.0 }` and `G::<3> { k: 3.0 }` differ by their arguments, so a bank placing each keeps two bodies; equal
    // arguments are one value
    let bank = "module H<C: Fn(Electrical)>(a: Electrical) { cell: C; let c = cell(a); }\n\
        module Top() { signal x: Electrical; let two = H::<_>(x) { cell: G::<2> { k: 3.0 } }; let three = H::<_>(x) { cell: G::<3> { k: 3.0 } }; let again = H::<_>(x) { cell: G::<2> { k: 3.0 } }; }";
    let ir = SourceElaboration::ir(&TemplateSources::generic_cell(bank), "Top");
    let body = |path: &str| ir.instance_at(path).map(|i| i.body().name().to_string());
    assert_eq!(body("Top.two.c").as_deref(), Some("G::<2>"));
    assert_eq!(body("Top.three.c").as_deref(), Some("G::<3>"));
    assert_eq!(body("Top.again"), body("Top.two"), "equal templates are one value");
    assert_ne!(body("Top.two"), body("Top.three"));
}

#[test]
fn a_template_of_a_generic_module_obeys_its_where_and_names_its_missing_arguments() {
    // §8.4.3: the `where` of `G` is discharged for the template's arguments (false is `E0317`, §8.1.1), and an argument nothing gives is `E0181`
    let zero = TemplateSources::generic_cell("const T: G<0> = G::<0> { k: 3.0 };\nmodule Top() { signal x: Electrical; let c = T(x); }");
    let found = SourceElaboration::codes(&SourceElaboration::run(&zero, "Top").expect_err("N = 0 breaks the where"));
    assert_eq!(found, ["E0317"]);
    let open = TemplateSources::generic_cell("module Top() { signal x: Electrical; let c = G { k: 3.0 }(x); }");
    let found = SourceElaboration::run(&open, "Top").expect_err("N is never given");
    assert_eq!(SourceElaboration::codes(&found), ["E0181"], "{found:?}");
}

#[test]
fn a_param_default_dispatches_the_trait_of_a_template_param() {
    // §8.1.16, §8.4.5: `level: f64 = fet.gain()` reads the earlier param `fet` and runs the `impl Mosfet` of the module its template
    // names, folded per placement: 3.0 * 2.0 for `Square`, 3.0 * 0.5 for `Linear`
    let ir = SourceElaboration::ir(&TemplateSources::mosfet_pair("level: f64 = fet.gain();", "potential(s) +> level;"), "Top");
    let level = |path: &str| ir.instance_at(path).unwrap_or_else(|| panic!("no instance {path}")).param(1).copied();
    assert_eq!(level("Top.a"), Some(TypeConstant::Real(IrReal::new(3.0 * 2.0))));
    assert_eq!(level("Top.b"), Some(TypeConstant::Real(IrReal::new(3.0 * 0.5))));
}

#[test]
fn a_placement_through_a_template_of_a_nature_generic_module_places_its_instance() {
    // §8.4.3, §8.4.9: a template of `S<K>`, whose ports are typed by `K`, placed from a `const`, a param of type `S<Electrical>`
    // and a param bounded by `Fn(Electrical, Electrical)`, places the instance `S::<Electrical>(x, y) { r: 2.0 }` places
    let module = "module S<K: Conservative>(a: K, b: K) { r: f64 = 1.0; }\nanalog<K> for S<K> { flow(a, b) +> potential(a, b) / r; }\n";
    let direct = SourceElaboration::ir(&format!("{module}module Top() {{ signal x: Electrical; signal y: Electrical; let c = S::<Electrical>(x, y) {{ r: 2.0 }}; }}"), "Top");
    for (tail, path) in [
        ("const T: S<Electrical> = S::<Electrical> { r: 2.0 };\nmodule Top() { signal x: Electrical; signal y: Electrical; let c = T(x, y); }", "Top.c"),
        ("module H(a: Electrical, b: Electrical) { cell: S<Electrical>; let c = cell(a, b); }\nmodule Top() { signal x: Electrical; signal y: Electrical; let h = H(x, y) { cell: S::<Electrical> { r: 2.0 } }; }", "Top.h.c"),
        ("module H<C: Fn(Electrical, Electrical)>(a: Electrical, b: Electrical) { cell: C; let c = cell(a, b); }\nmodule Top() { signal x: Electrical; signal y: Electrical; let h = H::<_>(x, y) { cell: S::<Electrical> { r: 2.0 } }; }", "Top.h.c"),
    ] {
        let ir = SourceElaboration::ir(&format!("{module}{tail}"), "Top");
        let instance = ir.instance_at(path).unwrap_or_else(|| panic!("{tail}: no instance at {path}"));
        assert_eq!(instance.body().name(), "S::<Electrical>", "{tail}");
        assert_eq!(Placed::first_param(&ir, path), Placed::first_param(&direct, "Top.c"), "{tail}");
    }
}

#[test]
fn gnd_at_a_placement_through_a_callable_bound_is_ground() {
    // §8.1.10, §8.4.5, §8.4.9: `cell(a, gnd)` through `C: Fn(Electrical, Electrical)` places the instance `R(a, gnd)` places
    let module = "module R(a: Electrical, b: Electrical) { r: f64 = 1.0; }\nanalog for R { i(a, b) +> v(a, b) / r; }\n";
    let through = SourceElaboration::ir(&format!("{module}module H<C: Fn(Electrical, Electrical)>(a: Electrical) {{ cell: C; let c = cell(a, gnd); }}\nmodule Top() {{ signal x: Electrical; let h = H::<_>(x) {{ cell: R {{ r: 2.0 }} }}; }}"), "Top");
    let direct = SourceElaboration::ir(&format!("{module}module H(a: Electrical) {{ let c = R(a, gnd) {{ r: 2.0 }}; }}\nmodule Top() {{ signal x: Electrical; let h = H(x); }}"), "Top");
    let nodes = |ir: &Ir| ir.instance_at("Top.h.c").map(|instance| format!("{:?}", instance.bindings())).unwrap_or_else(|| panic!("no instance Top.h.c"));
    assert_eq!(nodes(&through), nodes(&direct), "the second port is ground in both");
    assert_eq!(Placed::first_param(&through, "Top.h.c"), Placed::first_param(&direct, "Top.h.c"));
}

#[test]
fn a_template_that_leaves_an_option_param_out_places_none() {
    // §8.1.17, §3.2.10, §8.4.9: `const T: D = D { r: 2.0 };` leaves `o: Option<f64>` out; the instance it places reads `None`,
    // the same values the written placement `D(x) { r: 2.0 }` gives
    let module = "module D(a: Electrical) { r: f64 = 1.0; o: Option<f64>; }\nanalog for D { i(a, gnd) +> v(a, gnd) * o.unwrap_or(r); }\n";
    let through = SourceElaboration::ir(&format!("{module}const T: D = D {{ r: 2.0 }};\nmodule Top() {{ signal x: Electrical; let d = T(x); }}"), "Top");
    let direct = SourceElaboration::ir(&format!("{module}module Top() {{ signal x: Electrical; let d = D(x) {{ r: 2.0 }}; }}"), "Top");
    let params = |ir: &Ir| ir.instance_at("Top.d").map(|instance| instance.params().to_vec()).expect("the instance");
    assert_eq!(params(&through), params(&direct));
}

#[test]
fn a_cast_of_a_template_item_is_e0181_not_a_node_conversion() {
    // §1.4.5, §8.4.8: `c0.n as f64` gives the read no type (a cast types its result), so the design is refused with `E0181` at
    // the read, never `E0182` "no `as` conversion from `node`"
    let source = "module Dram(a: Electrical) { pub n: u8 = 3; }\nanalog for Dram { i(a, gnd) +> v(a, gnd); }\n\
                  module Bank<C: Fn(Electrical)>(a: Electrical) { cell: C; let c0 = cell(a); signal p: Electrical; }\n\
                  analog<C> for Bank<C> { i(p, gnd) +> v(p, gnd) * (c0.n as f64); }\n\
                  module Top() { signal x: Electrical; let bank = Bank::<_>(x) { cell: Dram { } }; }";
    let diagnostics = SourceElaboration::run(source, "Top").expect_err("the cast gives the read no type");
    assert_eq!(SourceElaboration::codes(&diagnostics), ["E0181"]);
    assert_eq!(&source[diagnostics[0].diagnostic.span().range()], "c0.n", "at the read");
}

#[test]
fn an_unread_let_of_a_template_item_is_e0181_not_an_elaboration_refusal() {
    // §8.4.8: an unread `let x = c0.cs;` is refused by the checker with `E0181` at the read, never with the elaborator's `P0001`s
    let source = "module Dram(a: Electrical) { pub cs: f64 = 1.0; }\nanalog for Dram { i(a, gnd) +> v(a, gnd); }\n\
                  module Bank<C: Fn(Electrical)>(a: Electrical) { cell: C; let c0 = cell(a); signal p: Electrical; }\n\
                  analog<C> for Bank<C> { let x = c0.cs; i(p, gnd) +> 1.0; }\n\
                  module Top() { signal x: Electrical; let bank = Bank::<_>(x) { cell: Dram { } }; }";
    let diagnostics = SourceElaboration::run(source, "Top").expect_err("nothing types `x`");
    assert_eq!(SourceElaboration::codes(&diagnostics), ["E0181"]);
    assert_eq!(&source[diagnostics[0].diagnostic.span().range()], "c0.cs", "at the read");
}

#[test]
fn a_template_param_value_over_the_placing_modules_params_folds_per_instance() {
    // §8.4.6 (finding 36): a template handed to a param of module type is a const expression over the placing module's params,
    // which become structural: a template literal, a binning function and a choice over them fold per instance, in the top module
    // and in a placed one whose param its parent binds
    let head = format!(
        "{CELL}module Plain(a: Electrical) {{ cell: Cell; let c0 = cell(a); }}\nfn sized(l: f64) -> Cell {{ Cell {{ cs: l }} }}\n\
         fn pick(big: bool) -> Cell {{ if big {{ Cell {{ cs: 30.0 }} }} else {{ Cell {{ cs: 1.0 }} }} }}\n"
    );
    let cs = |value: f64| TypeConstant::Real(IrReal::new(value));
    for (form, wanted) in [
        ("Plain(x) { cell: Cell { cs: l } }", 2.0),
        ("Plain(x) { cell: sized(l * 2.0) }", 4.0),
        ("Plain(x) { cell: pick(sel) }", 30.0),
        ("Plain(x) { cell: if sel { Cell { cs: l } } else { Cell } }", 2.0),
    ] {
        let ir = SourceElaboration::ir(&format!("{head}module Top() {{ l: f64 = 2.0; sel: bool = true; signal x: Electrical; let b = {form}; }}"), "Top");
        assert_eq!(Placed::first_param(&ir, "Top.b.c0"), cs(wanted), "{form}");
    }
    // a placed `Mid` whose `l` its parent binds, twice with two values: two bodies, each its own cell
    let mid = format!("{head}module Mid(a: Electrical) {{ l: f64 = 1.0; sel: bool = false; let p = Plain(a) {{ cell: if sel {{ sized(l) }} else {{ Cell {{ cs: l * 10.0 }} }} }}; }}\n");
    let ir = SourceElaboration::ir(&format!("{mid}module Top() {{ signal x: Electrical; let m = Mid(x) {{ l: 3.0, sel: true }}; let n = Mid(x) {{ l: 0.5 }}; }}"), "Top");
    assert_eq!(Placed::first_param(&ir, "Top.m.p.c0"), cs(3.0));
    assert_eq!(Placed::first_param(&ir, "Top.n.p.c0"), cs(5.0));
}

#[test]
fn a_bare_module_name_used_as_a_value_places_its_template_with_every_default() {
    // §8.4.1 amendment (finding 35): `Cell` used as a value is `Cell {}`, so `let t = Cell; t(x)`, `(Cell)(x)`, a function's
    // result and a param value place the instance `Cell(x)` places; a required param it leaves out is `E0319`, alone
    let head = format!("{CELL}fn cell() -> Cell {{ Cell }}\nmodule Holder(a: Electrical) {{ cell: Cell = Cell; let c = cell(a); }}\n");
    let direct = SourceElaboration::ir(&format!("{CELL}module Top() {{ signal x: Electrical; let b = Cell(x); }}"), "Top");
    for form in ["let t = Cell; let b = t(x);", "let b = (Cell)(x);", "let b = cell()(x);", "let b = q(x); let q = Cell;"] {
        let ir = SourceElaboration::ir(&format!("{head}module Top() {{ signal x: Electrical; {form} }}"), "Top");
        assert_eq!(Placed::first_param(&ir, "Top.b"), Placed::first_param(&direct, "Top.b"), "{form}");
    }
    let held = SourceElaboration::ir(&format!("{head}module Top() {{ signal x: Electrical; let b = Holder(x) {{ cell: Cell }}; }}"), "Top");
    assert_eq!(Placed::first_param(&held, "Top.b.c"), Placed::first_param(&direct, "Top.b"));
    let defaulted = SourceElaboration::ir(&format!("{head}module Top() {{ signal x: Electrical; let b = Holder(x); }}"), "Top");
    assert_eq!(Placed::first_param(&defaulted, "Top.b.c"), Placed::first_param(&direct, "Top.b"));
    let sizing = "module Sizing(a: Electrical) { size: f64; }\nanalog for Sizing { i(a, gnd) +> v(a, gnd) * size; }\n";
    for form in ["let t = Sizing; let b = t(x);", "let b = (Sizing)(x);"] {
        let diagnostics = SourceElaboration::run(&format!("{sizing}module Top() {{ signal x: Electrical; {form} }}"), "Top").expect_err("`size` is required");
        assert_eq!(SourceElaboration::codes(&diagnostics), ["E0319"], "{form}");
    }
}

#[test]
fn every_callee_form_elaborates_to_what_it_names() {
    // Part III `callee` (findings 33 and 34): every template-valued callee form places the `Cell` its value names, and every
    // function-valued one is a value of the body, in either text order of the `let` that holds it
    let head = format!("{CELL}const C1: Cell = Cell {{ cs: 30.0 }};\nfn pick(big: bool) -> Cell {{ if big {{ Cell {{ cs: 30.0 }} }} else {{ Cell {{ cs: 1.0 }} }} }}\nfn twice(y: f64) -> f64 {{ y * 2.0 }}\nfn doubler() -> fn(f64) -> f64 {{ twice }}\n");
    let direct = SourceElaboration::ir(&format!("{CELL}module Top() {{ signal x: Electrical; let b = Cell(x) {{ cs: 30.0 }}; }}"), "Top");
    for form in [
        "let b = pick(true)(x);",
        "let b = (Cell { cs: 30.0 })(x);",
        "let b = (C1)(x);",
        "let b = (if true { Cell { cs: 30.0 } } else { C1 })(x);",
        "let b = (match n { 0 => C1, _ => Cell { cs: 1.0 } })(x);",
        "let b = ({ C1 })(x);",
        "let b = q(x); let q = if n == 0 { C1 } else { Cell { cs: 1.0 } };",
    ] {
        let ir = SourceElaboration::ir(&format!("{head}module Top() {{ n: u8 = 0; signal x: Electrical; {form} }}"), "Top");
        assert_eq!(Placed::first_param(&ir, "Top.b"), Placed::first_param(&direct, "Top.b"), "{form}");
    }
    for form in ["let b = doubler()(1.0);", "let b = (|y: f64| y * 2.0)(1.0);", "let b = (twice)(1.0);", "let b = q(1.0); let q = |y: f64| y * 2.0;"] {
        SourceElaboration::ir(&format!("{head}module Top() {{ n: u8 = 0; signal x: Electrical; {form} signal p: Electrical; }}\nanalog for Top {{ i(p, gnd) +> v(p) * b; }}"), "Top");
    }
}

#[test]
fn an_array_of_templates_places_the_element_at_an_index() {
    // §8.4.1, §8.4.4 (GAPS L88): `fs[1](x)` is the placement the element names, by a written index, a `const` index and the
    // index of a generation `for`: the instance `Cell(x) { cs: 2.0 }` places, one per element in generation
    let direct = SourceElaboration::ir(&format!("{CELL}module Top() {{ signal x: Electrical; let c1 = Cell(x) {{ cs: 2.0 }}; }}"), "Top");
    let written = format!("{CELL}module Top() {{ signal x: Electrical; let fs = [Cell {{ }}, Cell {{ cs: 2.0 }}]; let c1 = fs[1](x); }}");
    let constant = format!("{CELL}const FS: [Cell; 2] = [Cell {{ }}, Cell {{ cs: 2.0 }}];\nmodule Top() {{ signal x: Electrical; let c1 = FS[1](x); }}");
    let by_param = format!("{CELL}module Top() {{ pick: usize = 1; signal x: Electrical; let fs = [Cell {{ }}, Cell {{ cs: 2.0 }}]; let c1 = fs[pick](x); }}");
    for source in [written, constant, by_param] {
        let ir = SourceElaboration::ir(&source, "Top");
        assert_eq!(Placed::first_param(&ir, "Top.c1"), Placed::first_param(&direct, "Top.c1"), "{source}");
        assert_eq!(ir.instance_at("Top.c1").map(|i| i.body().name().to_string()), direct.instance_at("Top.c1").map(|i| i.body().name().to_string()), "{source}");
    }
    let generated = format!("{CELL}module Top() {{ signal x: Electrical; let fs = [Cell {{ }}, Cell {{ cs: 2.0 }}, Cell {{ cs: 3.0 }}]; for k in 0..3 {{ let c = fs[k](x); }} }}");
    let ir = SourceElaboration::ir(&generated, "Top");
    for (k, cs) in [1.0, 2.0, 3.0].into_iter().enumerate() {
        assert_eq!(Placed::real(&ir, &format!("Top.c[{k}]")), TypeConstant::Real(IrReal::new(cs)), "element {k} of the generated placements");
    }
}

#[test]
fn an_array_of_templates_of_a_module_with_a_result_gives_each_read_its_elements_params() {
    // §8.4.4 with §8.3.12: the result of `fs[k](x)` is the module's result at the element's params, by a written index and by
    // the index of a generation `for` (`x * r` at `r` of the element)
    let module = "module Scale(x: f64) -> f64 { r: f64 = 1.0; x * r }\n";
    let written = format!("{module}module Top() {{ signal y: Bit<f64>; let fs = [Scale {{ }}, Scale {{ r: 2.0 }}]; let t = Scale {{ r: 3.0 }}; let a = fs[1](5.0); let b = t(1.0); y = a + b; }}");
    let ir = SourceElaboration::ir(&written, "Top");
    let printed = ir.print_structural();
    assert!(printed.contains("(5.0 * 2.0)") && printed.contains("(1.0 * 3.0)"), "{printed}");
    let generated = format!("{module}module Top() {{ signal y: [Bit<f64>; 2]; let fs = [Scale {{ r: 2.0 }}, Scale {{ r: 4.0 }}]; for k in 0..2 {{ let s = fs[k](1.0); y[k] = s; }} }}");
    let ir = SourceElaboration::ir(&generated, "Top");
    let printed = ir.print_structural();
    assert!(printed.contains("(1.0 * 2.0)") && printed.contains("(1.0 * 4.0)"), "{printed}");
}

#[test]
fn an_array_of_templates_written_as_a_repeat_is_that_many_equal_templates() {
    // §1.5 (an array repeat `[e; N]` is `N` copies of `e`) with §8.4.1: `[Scale { r: 7.0 }; N]` holds `N` equal templates, as a `let`,
    // as a param default, as a `const` given to a param, as an override and with a length a generation `for` walks; the result of
    // every element is `x * r` of the repeated template
    let scale = "module Scale(x: f64) -> f64 { r: f64 = 1.0; x * r }\n";
    let outer = "module Outer(x: f64) -> f64 { n: f64 = 7.0; fs: [Scale; 2] = [Scale { r: n }; 2]; fs[1](x) }\n";
    let (x, r) = (1.0, 7.0);
    for top in [
        "module Top() { signal y: Bit<f64>; let fs = [Scale { r: 7.0 }; 2]; let a = fs[1](1.0); y = a; }",
        "module Top() { fs: [Scale; 2] = [Scale { r: 7.0 }; 2]; signal y: Bit<f64>; let a = fs[1](1.0); y = a; }",
        "module Top() { signal y: Bit<f64>; let a = Outer(1.0); y = a; }",
        "const SEVENS: [Scale; 2] = [Scale { r: 7.0 }; 2];\nmodule Top() { signal y: Bit<f64>; let a = Outer(1.0) { n: 2.0, fs: SEVENS }; y = a; }",
        "module Top() { signal y: Bit<f64>; let a = Outer(1.0) { fs: [Scale { r: 7.0 }; 2] }; y = a; }",
    ] {
        let printed = SourceElaboration::ir(&format!("{scale}{outer}{top}"), "Top").print_structural();
        let result = format!("drive y = ({x:?} * {r:?})");
        assert!(printed.contains(&result), "{top}: wants `{result}` in\n{printed}");
    }
    // the default reads the frame's `n`: an override of `n` is the template every element repeats
    let printed = SourceElaboration::ir(&format!("{scale}{outer}module Top() {{ signal y: Bit<f64>; let a = Outer(1.0) {{ n: 4.0 }}; y = a; }}"), "Top").print_structural();
    assert!(printed.contains(&format!("drive y = ({x:?} * {:?})", 4.0)), "{printed}");
    let length = 3;
    let printed = SourceElaboration::ir(&format!("{scale}module Top() {{ signal y: [Bit<f64>; {length}]; let fs = [Scale {{ r: 2.0 }}; {length}]; for k in 0..{length} {{ let s = fs[k](1.0); y[k] = s; }} }}"), "Top").print_structural();
    for k in 0..length {
        assert!(printed.contains(&format!("drive y[{k}] = ({x:?} * {:?})", 2.0)), "element {k}:\n{printed}");
    }
    // an index past the repeat's length is the panic of §1 rule 11, naming the length the repeat gives
    let past = format!("{scale}module Top() {{ signal y: Bit<f64>; let fs = [Scale {{ r: 7.0 }}; 2]; let a = fs[2](1.0); y = a; }}");
    let refused = SourceElaboration::run(&past, "Top").expect_err("an index past the repeat");
    assert_eq!(SourceElaboration::codes(&refused), ["E0104"]);
    assert!(refused[0].diagnostic.message.contains("the index 2 is out of range for an array of 2 elements"), "{}", refused[0].diagnostic.message);
}

/// A module placing the elements of its param `pair` (an array of templates of `Cell`) at the written index 1 and at every index of a generation `for`.
const PAIR_TOP: &str = "module Top() { pair: [Cell; 2] = [Cell { }, Cell { cs: 2.0 }]; signal x: Electrical; let c1 = pair[1](x); for k in 0..2 { let g = pair[k](x); } }";

#[test]
fn a_param_declared_as_an_array_of_templates_runs_by_default_and_by_override() {
    // §8.1, §8.4.4 (GAPS L89): the default array places `pair[1](x)` and every `pair[k](x)` of a generation `for`; an override by a
    // literal, a `const` and a choice over a param places the elements the override names
    let cs = |value: f64| TypeConstant::Real(IrReal::new(value));
    let ir = SourceElaboration::ir(&format!("{CELL}{PAIR_TOP}"), "Top");
    assert_eq!(Placed::real(&ir, "Top.c1"), cs(2.0));
    assert_eq!(
        (Placed::real(&ir, "Top.g[0]"), Placed::real(&ir, "Top.g[1]")),
        (cs(1.0), cs(2.0))
    );
    let top = "module Top() { signal x: Electrical; let m = Mid(x) { pair: PICK }; }";
    let mid = "module Mid(x: Electrical) { sel: bool = false; pair: [Cell; 2] = [Cell { }, Cell { cs: 2.0 }]; let c1 = pair[1](x); for k in 0..2 { let g = pair[k](x); } }";
    let literal = format!(
        "{CELL}{mid}\n{}",
        top.replace("PICK", "[Cell { cs: 5.0 }, Cell { cs: 6.0 }]")
    );
    let constant = format!(
        "{CELL}{mid}\nconst PAIR: [Cell; 2] = [Cell {{ cs: 5.0 }}, Cell {{ cs: 6.0 }}];\n{}",
        top.replace("PICK", "PAIR")
    );
    let choice = format!(
        "{CELL}module Mid(x: Electrical) {{ sel: bool = true; pair: [Cell; 2] = if sel {{ [Cell {{ cs: 5.0 }}, Cell {{ cs: 6.0 }}] }} else {{ [Cell {{ }}, Cell {{ }}] }}; let c1 = pair[1](x); for k in 0..2 {{ let g = pair[k](x); }} }}\nmodule Top() {{ signal x: Electrical; let m = Mid(x) {{ sel: true }}; }}"
    );
    let elements = format!(
        "{CELL}{mid}\nmodule Top() {{ signal x: Electrical; let m = Mid(x) {{ pair: [Cell {{ cs: 5.0 }}, if true {{ Cell {{ cs: 6.0 }} }} else {{ Cell {{ }} }}] }}; }}"
    );
    for source in [literal, constant, choice, elements] {
        let ir = SourceElaboration::ir(&source, "Top");
        assert_eq!(Placed::real(&ir, "Top.m.c1"), cs(6.0), "{source}");
        assert_eq!(
            (
                Placed::real(&ir, "Top.m.g[0]"),
                Placed::real(&ir, "Top.m.g[1]")
            ),
            (cs(5.0), cs(6.0)),
            "{source}"
        );
    }    // §8.3.12: the same param in a module with a result (`Outer` is hoisted, its frame holds the array as a key): the result
    // `fs[1](x)` is `x * r` of the element, `r` the default's 3.0 or the override's 6.0, by a literal, a `const`, an element chosen
    // by a param and through a second hoisted level (`Wrap` gives its own param `gs` to `Outer`'s `fs`)
    let scale = "module Scale(x: f64) -> f64 { r: f64 = 1.0; x * r }\n";
    let outer = "module Outer(x: f64) -> f64 { k: u32 = 1; fs: [Scale; 2] = [Scale { }, Scale { r: 3.0 }]; fs[k](x) }\n";
    let wrap = "module Wrap(x: f64) -> f64 { gs: [Scale; 2] = [Scale { r: 5.0 }, Scale { r: 6.0 }]; Outer(x) { fs: gs } }\n";
    let placed = |placement: &str| format!("{scale}{outer}{wrap}const SIX: [Scale; 2] = [Scale {{ r: 5.0 }}, Scale {{ r: 6.0 }}];\nmodule Top() {{ signal y: Bit<f64>; let a = {placement}; y = a; }}");
    let x = 2.0;
    for (placement, r) in [
        ("Outer(2.0)", 3.0),
        ("Outer(2.0) { fs: [Scale { r: 5.0 }, Scale { r: 6.0 }] }", 6.0),
        ("Outer(2.0) { fs: SIX }", 6.0),
        ("Outer(2.0) { k: 0, fs: SIX }", 5.0),
        ("Wrap(2.0)", 6.0),
    ] {
        let printed = SourceElaboration::ir(&placed(placement), "Top").print_structural();
        let result = format!("drive y = ({x:?} * {r:?})");
        assert!(printed.contains(&result), "{placement}: wants `{result}` in\n{printed}");
    }
}

#[test]
fn the_params_an_array_of_templates_reads_become_structural() {
    // §8.4.6: `l` is read by an element of the array a param holds, so each value of `l` is its own body with its own cell
    let mid = format!(
        "{CELL}module Mid(x: Electrical) {{ l: f64 = 1.0; pair: [Cell; 2] = [Cell {{ cs: l }}, Cell {{ cs: l * 2.0 }}]; let c1 = pair[1](x); }}\n"
    );
    let ir = SourceElaboration::ir(
        &format!(
            "{mid}module Top() {{ signal x: Electrical; let a = Mid(x) {{ l: 3.0 }}; let b = Mid(x) {{ l: 0.5 }}; }}"
        ),
        "Top",
    );
    assert_eq!(
        Placed::real(&ir, "Top.a.c1"),
        TypeConstant::Real(IrReal::new(6.0))
    );
    assert_eq!(
        Placed::real(&ir, "Top.b.c1"),
        TypeConstant::Real(IrReal::new(1.0))
    );
    let bodies = |path: &str| ir.instance_at(path).map(|i| i.body().name().to_string());
    assert_ne!(
        bodies("Top.a"),
        bodies("Top.b"),
        "two values of `l`, two bodies"
    );
}

#[test]
fn a_template_carrying_composite_params_places_with_and_without_a_result() {
    // §8.4.1, §8.3.12: a template whose block gives an array, a tuple, a struct or an array of arrays is a value of the elaboration; a
    // placement through it, by a `let`, a `const` or an element of an array, binds the composite to the param, for a module with
    // a result and for one without
    let inner = "module Inner(x: f64) -> f64 { c: [f64; 2] = [1.0, 2.0]; x * c[1] }\n";
    let from_let = format!("{inner}module Top() {{ signal y: Bit<f64>; let t = Inner {{ c: [3.0, 9.0] }}; let b = t(1.0); y = b; }}");
    let from_const = format!("{inner}const T: Inner = Inner {{ c: [3.0, 9.0] }};\nmodule Top() {{ signal y: Bit<f64>; let b = T(1.0); y = b; }}");
    let from_element = format!("{inner}module Top() {{ signal y: Bit<f64>; let fs = [Inner {{ }}, Inner {{ c: [3.0, 9.0] }}]; let b = fs[1](1.0); y = b; }}");
    for source in [from_let, from_const, from_element] {
        let printed = SourceElaboration::ir(&source, "Top").print_structural();
        assert!(printed.contains("([3.0, 9.0] : [f64; 2])[1i32]"), "the read `c[1]` goes through the template's array:\n{printed}");
    }
    let cell = "module Cell(a: Electrical) { cs: [f64; 2] = [1.0, 2.0]; }\nanalog for Cell { i(a, gnd) +> v(a, gnd) * cs[1]; }\n";
    let by_let = format!("{cell}module Top() {{ signal x: Electrical; let t = Cell {{ cs: [3.0, 4.0] }}; let c = t(x); }}");
    let ir = SourceElaboration::ir(&by_let, "Top");
    assert!(matches!(ir.instance_at("Top.c").and_then(|i| i.param(0).copied()), Some(TypeConstant::Aggregate(_))), "the instance holds the array");
    let option = "module Inner(x: f64) -> f64 { c: Option<f64> = Some(2.0); x * c.unwrap_or(5.0) }\nmodule Top() { signal y: Bit<f64>; let t = Inner { c: Some(4.0) }; let b = t(1.0); y = b; }";
    // re-pinned by T250 (C148): the param's constant is the variant `Some(4.0)` of the `Option<f64>` enum
    let printed = ArenaPaths::named(&SourceElaboration::ir(option, "Top").print_structural());
    assert!(printed.contains("(\"Option<f64>\"::Some(4.0) : type \"std::option::Option<f64>\")"), "a template gives the param its own `Option`:\n{printed}");
    let tuple = "module Cell(a: Electrical) { p: (f64, f64) = (1.0, 2.0); }\nanalog for Cell { i(a, gnd) +> v(a, gnd) * p.1; }\nmodule Top() { signal x: Electrical; let t = Cell { p: (5.0, 6.0) }; let c = t(x); }";
    SourceElaboration::ir(tuple, "Top");
    let record = "struct P { a: f64, b: f64 }\nmodule Cell(a: Electrical) { p: P = P { a: 1.0, b: 2.0 }; }\nanalog for Cell { i(a, gnd) +> v(a, gnd) * p.b; }\nmodule Top() { signal x: Electrical; let t = Cell { p: P { a: 5.0, b: 6.0 } }; let c = t(x); }";
    SourceElaboration::ir(record, "Top");
    let nested = "module Inner(x: f64) -> f64 { c: [[f64; 2]; 2] = [[1.0, 2.0], [3.0, 4.0]]; x * c[1][0] }\nmodule Top() { signal y: Bit<f64>; let t = Inner { c: [[5.0, 6.0], [7.0, 8.0]] }; let b = t(1.0); y = b; }";
    assert!(SourceElaboration::ir(nested, "Top").print_structural().contains("[[5.0, 6.0], [7.0, 8.0]]"));
}

#[test]
fn two_templates_with_equal_composite_params_are_one_value() {
    // §8.4 (two equal templates are one value): a template block's array, compared by its elements, selects one body variant
    let cell = "module Cell(a: Electrical) { cs: [f64; 2] = [1.0, 2.0]; }\nanalog for Cell { i(a, gnd) +> v(a, gnd) * cs[1]; }\nmodule Inner() { cell: Cell; signal x: Electrical; let c1 = cell(x); }\n";
    let equal = format!("{cell}module Top() {{ let a = Inner {{ cell: Cell {{ cs: [3.0, 4.0] }} }}(); let b = Inner {{ cell: Cell {{ cs: [3.0, 4.0] }} }}(); }}");
    let ir = SourceElaboration::ir(&equal, "Top");
    let body = |path: &str| ir.instance_at(path).map(|i| i.body().name().to_string());
    assert_eq!(body("Top.a"), body("Top.b"));
    let different = format!("{cell}module Top() {{ let a = Inner {{ cell: Cell {{ cs: [3.0, 4.0] }} }}(); let b = Inner {{ cell: Cell {{ cs: [3.0, 5.0] }} }}(); }}");
    let ir = SourceElaboration::ir(&different, "Top");
    let body = |path: &str| ir.instance_at(path).map(|i| i.body().name().to_string());
    assert_ne!(body("Top.a"), body("Top.b"));
}

#[test]
fn equal_arrays_of_templates_share_one_body_keyed_by_value() {
    // §8.4 (two equal templates are one value), §8.4.6: the param `pair` is structural, and its body is keyed by what the array holds, so two
    // placements with equal arrays (the default, and a literal equal to it) are one body, a different array is another, and the body's
    // name shows the templates, never the arena id of the aggregate
    let mid = format!("{CELL}module Mid(x: Electrical) {{ pair: [Cell; 2] = [Cell {{ cs: 5.0 }}, Cell {{ cs: 6.0 }}]; let c1 = pair[1](x); }}\n");
    let ir = SourceElaboration::ir(&format!("{mid}module Top() {{ signal x: Electrical; let a = Mid(x); let b = Mid(x) {{ pair: [Cell {{ cs: 5.0 }}, Cell {{ cs: 6.0 }}] }}; let c = Mid(x) {{ pair: [Cell {{ cs: 5.0 }}, Cell {{ cs: 7.0 }}] }}; }}"), "Top");
    let bodies = |path: &str| ir.instance_at(path).map(|i| i.body().name().to_string());
    assert_eq!(bodies("Top.a"), bodies("Top.b"), "equal arrays, one body");
    assert_ne!(bodies("Top.a"), bodies("Top.c"), "different arrays, two bodies");
    for path in ["Top.a", "Top.b", "Top.c"] {
        assert!(!bodies(path).unwrap_or_default().contains("agg"), "{path}: the body name shows the value, not an arena id");
    }
    assert_eq!(Placed::real(&ir, "Top.a.c1"), TypeConstant::Real(IrReal::new(6.0)));
    assert_eq!(Placed::real(&ir, "Top.c.c1"), TypeConstant::Real(IrReal::new(7.0)));
}

#[test]
fn a_template_param_of_a_module_with_a_result_places_the_templates_params() {
    // §8.4.4, §8.3.12: `t(x)` in the body of `Mid`, a module with a result, places the template `t` holds in the frame of its own
    // placement: the default's params, and the params of the template the placement of `Mid` overrides it with, scalar or composite
    let scalar = |declared: &str, over: &str| format!("module Inner(x: f64) -> f64 {{ r: f64 = 3.0; x * r }}\nmodule Mid(x: f64) -> f64 {{ t: Inner = {declared}; let q = t(x); q }}\nmodule Top() {{ signal y: Bit<f64> = 0.0; let r = Mid(1.0){over}; }}\ndigital for Top {{ on at(1n) {{ y <- r; }} }}");
    let read = |source: String| SourceElaboration::ir(&source, "Top").print_structural();
    assert!(read(scalar("Inner { r: 8.0 }", "")).contains("y <- (1.0 * 8.0)"));
    assert!(read(scalar("Inner { r: 8.0 }", " { t: Inner { r: 1.5 } }")).contains("y <- (1.0 * 1.5)"));
    let array = |declared: &str, over: &str| format!("module Inner(x: f64) -> f64 {{ c: [f64; 2] = [3.0, 4.0]; x * c[1] }}\nmodule Mid(x: f64) -> f64 {{ t: Inner = {declared}; let q = t(x); q }}\nmodule Top() {{ signal y: Bit<f64> = 0.0; let r = Mid(1.0){over}; }}\ndigital for Top {{ on at(1n) {{ y <- r; }} }}");
    assert!(read(array("Inner { c: [8.0, 9.0] }", "")).contains("([8.0, 9.0] : [f64; 2])[1i32]"));
    assert!(read(array("Inner { c: [8.0, 9.0] }", " { t: Inner { c: [1.0, 2.0] } }")).contains("([1.0, 2.0] : [f64; 2])[1i32]"));
}

/// A module with two params, each read by its behaviour, and an alias that binds the second.
const TWO: &str = "module Two(a: Electrical) { cs: f64 = 1.0; g: f64 = 5.0; }\nanalog for Two { i(a, gnd) +> v(a, gnd) * cs * g; }\nalias Wide = Two { g: 7.0 };\n";

#[test]
fn call05_ac1_x_p_v_written_x_module_alias() {
    // CALL-05 AC 1 (P5.5): `X { p: v }` binds a module, an alias or a template value, which may be bound again, a later
    // binding replacing an earlier one; `X(conns) { block }` is `X { block }(conns)`
    let body = "signal x: Electrical; let t = Two { cs: 30.0 }; let u = t { g: 2.0 }; let w = u { cs: 3.0 }; \
                let a = w(x); let b = t(x) { g: 4.0 }; let c = Wide { cs: 9.0 }(x); let d = Wide(x) { cs: 8.0 }; \
                let e = (Two { cs: 6.0 })(x) { g: 8.0 }; let f = (t { g: 11.0 })(x);";
    let ir = SourceElaboration::ir(&format!("{TWO}module Top() {{ {body} }}"), "Top");
    let expected = [("a", 3.0, 2.0), ("b", 30.0, 4.0), ("c", 9.0, 7.0), ("d", 8.0, 7.0), ("e", 6.0, 8.0), ("f", 30.0, 11.0)];
    for (name, cs, g) in expected {
        let instance = ir.instance_at(&format!("Top.{name}")).unwrap_or_else(|| panic!("no instance {name}"));
        assert_eq!(instance.param(0), Some(&TypeConstant::Real(IrReal::new(cs))), "cs of {name}");
        assert_eq!(instance.param(1), Some(&TypeConstant::Real(IrReal::new(g))), "g of {name}");
    }
}

#[test]
fn call05_ac3_generic_arguments_written_alias_module_no_generic() {
    // CALL-05 AC 3: generic arguments on a module or an alias with no generic list, or that do not match its list, are `E0187`
    let generic = "module Sized<const N: usize>(a: Electrical) { g: f64 = 1.0; }\nanalog<N> for Sized<N> { i(a, gnd) +> v(a, gnd) * g; }\n";
    for placement in ["let a = Two::<u8>(x);", "let a = Wide::<u8>(x);", "let t = Two::<u8> { cs: 2.0 }; let a = t(x);", "let a = Sized::<1, 2>(x);"] {
        let source = format!("{TWO}{generic}module Top() {{ signal x: Electrical; {placement} }}");
        let design = piperine_language::pom::Design::builder().source("top.msl", source.as_str()).build();
        let found = match design.diagnostics() {
            [] => piperine_language::elaboration::Elaborator::new(&design).run("Top").err().unwrap_or_default(),
            resolved => resolved.to_vec(),
        };
        let codes: Vec<String> = found.iter().map(|d| d.diagnostic.code.to_string()).collect();
        assert!(!codes.is_empty() && codes.iter().all(|code| code == "E0187"), "{placement}: {codes:?}");
    }
}
