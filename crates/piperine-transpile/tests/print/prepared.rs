//! The values params alone give (`PreparedValues`): a function of their own computes them once in `f64`, so the generic function
//! Newton evaluates holds none of their arithmetic and does not grow with their number; a step that can fault is an attempt, and
//! its fault is raised where the statement stood and where its value is read.

use std::sync::Arc;

use piperine_ir::Ir;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_plan::{BodyPlan, PlanMode};
use piperine_transpile::Transpiler;
use piperine_transpile::print::{AnalogPrinter, PreparedPrinter};

/// The printed functions of one body of a design.
struct PrintedBody {
    /// `terms_block` and `terms`.
    terms: String,
    /// `prepared_block` and `prepared_values`.
    prepared: String,
}

impl PrintedBody {
    /// The functions of the body `name` of `ir`.
    fn of(ir: &Ir, name: &str) -> PrintedBody {
        let body = ir.bodies().find(|body| body.name() == name).unwrap_or_else(|| panic!("a body named {name}"));
        let plan = BodyPlan::build(body).unwrap_or_else(|error| panic!("{name} plans: {error:?}"));
        let position = |mode: PlanMode| plan.functions().iter().position(|function| function.mode == mode).unwrap_or_else(|| panic!("{name} has a function {mode:?}"));
        let printer = AnalogPrinter::new(body, &plan);
        PrintedBody {
            terms: printer.terms(position(PlanMode::Terms)).unwrap_or_else(|error| panic!("{name}: {error}")),
            prepared: PreparedPrinter::new(&printer).function(position(PlanMode::Prepared)).unwrap_or_else(|error| panic!("{name}: {error}")),
        }
    }
}

/// A module of a chain of body `let`s over its params, each read twice by the next, the last read by its `analog` block.
struct ParamChain;

impl ParamChain {
    /// The source of a chain of `links` `let`s, in the module `Chain<links>`.
    fn source(links: usize) -> String {
        let mut lets = vec!["let c0 = g * 0.5 + r.sqrt();".to_string()];
        lets.extend((1..links).map(|link| format!("let c{link} = c{previous} * 0.5 + c{previous}.exp() * 1.0e-3;", previous = link - 1)));
        let last = links - 1;
        format!(
            "module Chain{links}(a: Electrical) {{ g: f64 = 1.0; r: f64 = 4.0; {} }}\nanalog for Chain{links} {{ i(a, gnd) +> v(a) * c{last} * 1.0e-3 + c{last} * 1.0e-6; }}",
            lets.join(" ")
        )
    }

    /// The two chains of `short` and `long` links, placed by one top.
    fn design(short: usize, long: usize) -> Ir {
        let text = format!("{}\n{}\nmodule Top() {{ signal a: Electrical; let short = Chain{short}(a); let long = Chain{long}(a); }}", Self::source(short), Self::source(long));
        SourceElaboration::ir(&text, "Top")
    }

    /// The generic `terms_block` of the chain of `links`, after the check that `prepared_block` computes the chain.
    fn block(ir: &Ir, links: usize) -> String {
        let printed = PrintedBody::of(ir, &format!("Chain{links}"));
        assert!(printed.prepared.contains(&format!("let c{} = ", links - 1)), "{links} links: `prepared_block` computes the chain:\n{}", printed.prepared);
        let block = printed.terms.split("fn terms(").next().expect("the block comes first").to_string();
        // every term is affine, so the one block is that of their constants and slopes
        assert!(block.contains("fn terms_affine_block<R: RuntimeReal>"), "{links} links: the block is printed first:\n{}", printed.terms);
        assert!(!block.contains(".exp()") && !block.contains(".sqrt()"), "{links} links: the block holds none of the chain:\n{block}");
        block
    }
}

#[test]
fn a_param_only_chain_adds_no_line_to_the_generic_function() {
    // FS-26: a chain of 10 links and one of 100 over params alone print the same number of lines of `terms_block`: the function
    // `prepared:values` computes the chain and the block reads its last link from the pin
    let ir = ParamChain::design(10, 100);
    let (short, long) = (ParamChain::block(&ir, 10), ParamChain::block(&ir, 100));
    assert_eq!(short.lines().count(), long.lines().count(), "the generic block of a chain of 100 has the lines of a chain of 10");
}

#[test]
fn a_step_that_can_fault_is_an_attempt_and_its_fault_is_raised_where_it_stood_and_where_it_is_read() {
    // `g` may panic (slot 0), `h` reads it (slot 1) and the value stored is `h` (slot 2): the pin holds 8 bytes and the byte
    // that marks the faults; the block raises slot 0 where `let g` stood and slot 2 where `h` is read
    let ir = SourceElaboration::ir(
        "use std::core::panic;\nmodule D(p: Electrical) { r: f64 = 4.0; }\n\
         analog for D { let g = if r < 0.0 { panic(\"r is negative\") } else { r.sqrt() }; let h = g * 2.0; i(p, gnd) +> h * v(p); }\n\
         module Top() { signal a: Electrical; let d = D(a); }",
        "Top",
    );
    let printed = PrintedBody::of(&ir, "D");
    for expected in ["let fault0_ = step0_.fault();", "let item0_: runtime::Attempt<R> = runtime::Attempt::of(|| {", "runtime::PreparedFaults::of(vec![fault0_, fault1_, fault2_])", "faults_.mark(&mut out_[8..9]);"] {
        assert!(printed.prepared.contains(expected), "no `{expected}` in\n{}", printed.prepared);
    }
    for expected in [
        "prepared_.raise(0);",
        "R::constant(prepared_.sound(2).at::<f64>(0))",
        "let prepared_reads_ = runtime::HeldReads::when(prepared_pin_.holds_mark(8), cx_, &[",
        "let prepared_faults_ = || prepared_reads_.faults(Self::prepared_faults);",
        "prepared_pin_.with_faults(&prepared_faults_);",
    ] {
        assert!(printed.terms.contains(expected), "no `{expected}` in\n{}", printed.terms);
    }
    for expected in ["#[inline(never)]\nfn prepared_faults(reads_: &runtime::HeldReads) -> Result<runtime::PreparedFaults, Fault> {", "let r = reads_.read::<f64>(ReadPosition::at(0))?;", "Ok(Self::prepared_block::<f64>(r).1)"] {
        assert!(printed.prepared.contains(expected), "no `{expected}` in\n{}", printed.prepared);
    }
    assert!(!printed.terms.contains("let r = cx_"), "`terms` uses no `r` and binds none:\n{}", printed.terms);
    assert!(!printed.terms.contains("r is negative"), "the message comes from the computation:\n{}", printed.terms);
}

#[test]
fn a_long_step_runs_under_its_tests_and_after_no_fault() {
    // slot 0 holds the panic, item 0 the test and item 1 the recursion, which asks the `where`, the panic and the test first
    let ir = SourceElaboration::ir(
        "use std::core::panic;\nfn paths(n: u32) -> f64 { if n < 2 { 1.0 } else { paths(n - 1) + paths(n - 2) } }\n\
         module D(p: Electrical) { r: f64 = 4.0 where r > 0.0; n: u32 = 3; }\n\
         analog for D { if r > 9.0 { panic(\"r is too large\"); } if n <= 20 { i(p, gnd) +> paths(n) * v(p); } }\n\
         module Top() { signal a: Electrical; let d = D(a); }",
        "Top",
    );
    let printed = PrintedBody::of(&ir, "D");
    for expected in ["let mut stop_ = runtime::PreparedStop::of(|| Self::r_check_block::<R>(r));", "stop_.after(&step0_);", "let item1_: runtime::Attempt<R> = stop_.attempt(|| item0_, || {"] {
        assert!(printed.prepared.contains(expected), "no `{expected}` in\n{}", printed.prepared);
    }
    assert!(printed.terms.contains("if prepared_.at::<bool>(0) {"), "the block asks the same test:\n{}", printed.terms);
}

/// The functions of a printed library and the reads each binds from its lens.
struct BoundReads<'s> {
    /// The source of the library.
    source: &'s str,
}

impl<'s> BoundReads<'s> {
    /// Each function that takes a lens, as its name and the lines of its body that are no comment.
    fn functions(&self) -> Vec<(&'s str, Vec<&'s str>)> {
        let mut found = Vec::new();
        let mut lines = self.source.lines();
        while let Some(line) = lines.next() {
            let Some((indent, header)) = line.split_once("fn ") else { continue };
            let Some((name, parameters)) = header.split_once('(') else { continue };
            if !indent.trim().is_empty() || !parameters.starts_with("cx_: &mut FunctionFrameLens") {
                continue;
            }
            let end = format!("{indent}}}");
            found.push((name, lines.by_ref().take_while(|line| *line != end).filter(|line| !line.trim_start().starts_with("//")).collect()));
        }
        found
    }

    /// The variable `line` binds from the lens, when it does.
    fn bound(line: &str) -> Option<&str> {
        let (name, value) = line.trim_start().strip_prefix("let ")?.split_once(" = ")?;
        ["cx_.read::<", "cx_.with_bytes(", "cx_.array("].iter().any(|access| value.starts_with(access)).then_some(name)
    }

    /// The times the word `name` stands in `body`.
    fn uses_of(body: &[&str], name: &str) -> usize {
        body.iter().flat_map(|line| line.split(|c: char| !(c.is_alphanumeric() || c == '_'))).filter(|word| *word == name).count()
    }

    /// Each read a function binds and does not use, as `function: name`.
    fn unused(&self) -> Vec<String> {
        let mut unused = Vec::new();
        for (function, body) in self.functions() {
            let names = body.iter().filter_map(|line| Self::bound(line));
            unused.extend(names.filter(|name| Self::uses_of(&body, name) == 1).map(|name| format!("{function}: {name}")));
        }
        unused
    }
}

#[test]
fn a_function_binds_no_read_its_body_does_not_use() {
    // a BSIM4 transistor: values of its params can fault, so its functions can ask for their messages, and the reads of that
    // computation are bound by `prepared_faults` alone
    let ir = SourceElaboration::ir(
        "use std::spice::bsim::Bsim4;\nmodule Top() { signal d: Electrical; signal g: Electrical; let m = Bsim4(d, g, gnd, gnd) { l: 1u, w: 10u }; }",
        "Top",
    );
    let source = Transpiler::new(Arc::new(ir)).expect("checked").source().expect("source");
    let bound = BoundReads { source: &source };
    assert!(source.contains("fn prepared_faults("), "a value of the params can fault");
    assert!(bound.functions().iter().any(|(_, body)| body.iter().any(|line| line.contains("runtime::HeldReads::when("))), "a function asks for the faults");
    assert_eq!(bound.unused(), Vec::<String>::new());
}
