//! Scope: a design is compiled from a thread with the stack a thread has by default, 2 MiB, however long its chains of `let`s, of
//! `const`s, of params, of carriers and of operators are and however large its models: the host asks from the thread it has, and an overflow would end its
//! process. A design here is taken up to its printed Rust; `rustc` is a process of its own.

use piperine_api::{CompileStage, Failure, Project, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_plan::DerivePlan;

/// Designs compiled from a small thread.
struct SmallThread;

impl SmallThread {
    /// The stack of a thread by default, in bytes: 2 MiB.
    const STACK: usize = 2 << 20;

    /// The `let`s, the `const`s, the params and the carriers of a chain.
    const LINKS: usize = 10_000;

    /// The operators of an expression.
    const OPERATORS: usize = 2_000;

    /// Prints the design `source` on a thread of [`STACK`](Self::STACK); a refusal is the panic of the test. Gives how
    /// many params of a parent its derivations looked at.
    fn prints(source: String) -> u64 {
        let thread = std::thread::Builder::new().stack_size(Self::STACK).spawn(move || Self::printed(&source).map(|()| DerivePlan::params_visited_on_this_thread()));
        thread.expect("the system starts a thread").join().expect("the compile ends").unwrap_or_else(|failure| panic!("{failure}"))
    }

    /// The stages of an open of `source` up to its printed Rust.
    fn printed(source: &str) -> Result<(), Failure> {
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("deep.msl");
        std::fs::write(&file, source).expect("the source is written");
        let project = Project::file(&file)?;
        let spec = project.request(None, &RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), ..RequestOverrides::default() })?;
        Session::open_until(&project, &spec, &CompileCache::shared().settings(), CompileStage::Print).map(drop)
    }

    /// The chain `x1 = x0 + 1`, `x2 = x1 + 1`, … of `keyword` (`let`), each link of the type `ty` when one is written.
    fn chain(keyword: &str, ty: &str) -> String {
        (1..=Self::LINKS).map(|link| format!("{keyword} x{link}{ty} = x{} + 1.0;\n", link - 1)).collect()
    }

    /// A sum of the name `term`, of [`OPERATORS`](Self::OPERATORS) terms.
    fn sum(term: &str) -> String {
        vec![term; Self::OPERATORS].join(" + ")
    }

    /// A design of one resistor `R` whose conductance is `conductance`, with `items` beside it and `code` in its `analog` block
    /// before the current `current`.
    fn resistor(items: &str, conductance: &str, code: &str, current: &str) -> String {
        format!("{items}\nmodule R(a: Electrical) {{ g: f64 = {conductance}; }}\nanalog for R {{\n{code}i(a) +> {current};\n}}\nmodule Top() {{ signal o: Electrical; let r = R(o); }}\n")
    }
}

#[test]
fn the_largest_module_of_the_spice_library_compiles_from_a_small_thread() {
    // BSIMSOI 4 is the longest file of `std::spice`, and HiSIM2 the module that overflowed
    SmallThread::prints(
        "use std::spice::soi::Bsim4Soi;\nuse std::spice::hisim::Hisim2;\nmodule Top() {\n    signal d: Electrical;\n    signal g: Electrical;\n    let soi = Bsim4Soi(d, g, gnd, gnd) { l: 0.1u, w: 1u };\n    let bulk = Hisim2(d, g, gnd, gnd) { l: 0.1u, w: 10u };\n}\n".to_string(),
    );
}

#[test]
fn a_chain_of_ten_thousand_lets_compiles_from_a_small_thread() {
    let links = SmallThread::chain("let", "");
    let last = format!("x{}", SmallThread::LINKS);
    // in an `analog` block, in a function and in the body of a module
    SmallThread::prints(SmallThread::resistor("", "1.0", &format!("let x0 = v(a);\n{links}"), &format!("{last} * g")));
    SmallThread::prints(SmallThread::resistor(&format!("fn f(x0: f64) -> f64 {{\n{links}{last}\n}}"), "1.0", "", "f(v(a))"));
    SmallThread::prints(format!("module Top() {{\nlet x0 = 1.0;\n{links}signal c: Bit<f64> = {last};\n}}\n"));
}

#[test]
fn a_chain_of_ten_thousand_constants_compiles_from_a_small_thread() {
    let constants = SmallThread::chain("const", ": f64");
    SmallThread::prints(SmallThread::resistor(&format!("const x0: f64 = 1.0;\n{constants}"), &format!("x{}", SmallThread::LINKS), "", "v(a) * g"));
}

#[test]
fn a_chain_of_ten_thousand_params_compiles_from_a_small_thread() {
    // each default reads the param before it, so each is folded over the ones before it (§8.1.16)
    let params: String = (1..=SmallThread::LINKS).map(|link| format!("p{link}: f64 = p{} + 1.0;\n", link - 1)).collect();
    let last = SmallThread::LINKS;
    let visited = SmallThread::prints(format!("module R(a: Electrical) {{ p0: f64 = 1.0;\n{params}}}\nanalog for R {{ i(a) +> v(a) * p{last}; }}\nmodule Top() {{ signal o: Electrical; let r = R(o); }}\n"));
    // each default reads one param, and is planned, followed for gradients and printed: the work is what is read, not the
    // module's params once for each default
    let links = SmallThread::LINKS as u64;
    assert!((links..=3 * links).contains(&visited), "{visited} params visited for {links} defaults");
}

#[test]
fn a_chain_of_ten_thousand_carriers_compiles_from_a_small_thread() {
    // each definition reads the signal before it, which is no loop however long the chain is (§8.2.3)
    let links: String = (1..=SmallThread::LINKS).map(|link| format!("signal s{link}: Bit; s{link} = !s{};\n", link - 1)).collect();
    SmallThread::prints(format!("module Top() {{ signal s0: Bit = false;\n{links}}}\n"));
}

#[test]
fn a_sum_of_two_thousand_operands_compiles_from_a_small_thread() {
    // of values of the run, of a function, of constants and of carriers
    SmallThread::prints(SmallThread::resistor("", "1.0", "", &SmallThread::sum("v(a)")));
    SmallThread::prints(SmallThread::resistor(&format!("fn f(x: f64) -> f64 {{ {} }}", SmallThread::sum("x")), "1.0", "", "f(v(a))"));
    SmallThread::prints(SmallThread::resistor("", &SmallThread::sum("1.0"), "", "v(a) * g"));
    SmallThread::prints(format!("module Top() {{ signal p: Bit<u8> = 0; signal q: Bit<u8>; q = {}; }}\n", SmallThread::sum("p")));
}
