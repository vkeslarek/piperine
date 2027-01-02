//! An `analog` block over the bound of one function, printed in runs (`BlockChunks`): every statement once, in order,
//! no function longer than the bound, and the bodies under the bound printed as before.

use piperine_ir::{Ir, IrBuilder};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_plan::{BodyPlan, PlanMode};
use piperine_transpile::print::{AnalogPrinter, BlockChunks};

/// A module whose `analog` block is a chain of `let`s over a potential, each reading the one before it, two
/// contributions in the middle and one at the end; and its printed `terms` function.
struct LongBlock;

impl LongBlock {
    /// The design of a block of `links` `let`s.
    fn design(links: usize) -> Ir {
        let mut lines = vec!["let x0 = v(a) * 0.5;".to_string()];
        for link in 1..links {
            lines.push(format!("let x{link} = x{previous} * 0.999 + v(a) * 1.0e-3;", previous = link - 1));
            if link == links / 2 {
                lines.push(format!("i(a, gnd) +> x{link} * 1.0e-6;"));
                lines.push(format!("i(a, gnd) +> x{link} * x0 * 1.0e-9;"));
            }
        }
        lines.push(format!("i(a, gnd) +> x{} * 1.0e-3;", links - 1));
        let text = format!(
            "module Long(a: Electrical) {{}}\nanalog for Long {{ {} }}\nmodule Top() {{ signal a: Electrical; let long = Long(a); }}",
            lines.join(" ")
        );
        SourceElaboration::ir(&text, "Top")
    }

    /// The design of a block that is one `if`, each arm a chain of `links` `let`s and a contribution.
    fn conditional(links: usize) -> Ir {
        let arm = |prefix: &str, scale: &str| {
            let mut lines = vec![format!("let {prefix}0 = v(a) * {scale};")];
            lines.extend((1..links).map(|link| format!("let {prefix}{link} = {prefix}{previous} * 0.999 + v(a) * 1.0e-3;", previous = link - 1)));
            lines.push(format!("i(a, gnd) +> {prefix}{} * 1.0e-3;", links - 1));
            lines.join(" ")
        };
        let text = format!(
            "module Long(a: Electrical) {{}}\nanalog for Long {{ if v(a) > 0.5 {{ {} }} else {{ {} }} }}\nmodule Top() {{ signal a: Electrical; let long = Long(a); }}",
            arm("x", "0.5"),
            arm("y", "0.25")
        );
        SourceElaboration::ir(&text, "Top")
    }

    /// A block whose first statement spells `level` as a field before the local `level` is bound, and whose last spells `gain` after
    /// an `if` whose arms bind one.
    fn spelled_fields() -> Ir {
        SourceElaboration::ir(
            "struct Bias { level: f64, gain: f64 }\nfn scaled(bias: Bias) -> f64 { bias.level * bias.gain }\nmodule Long(a: Electrical) {}\n\
             analog for Long {\n    let start = scaled(Bias { level: v(a), gain: 2.0 });\n    let raised = start + 1.0;\n    let doubled = raised * 2.0;\n    \
             let level = 0.0;\n    if v(a) > 0.5 { level = raised; }\n    \
             if v(a) > 0.25 { let gain = v(a) * 4.0; level += gain; } else { let gain = 1.0; level -= gain; }\n    let kept = level + doubled;\n    \
             let last = scaled(Bias { level: kept, gain: 0.5 });\n    i(a, gnd) +> last;\n}\nmodule Top() { signal a: Electrical; let long = Long(a); }",
            "Top",
        )
    }

    /// Asserts each run of `text` gives back only its parameters and what its own top-level `let`s bind; the count of names given.
    fn gives_what_it_binds(text: &str) -> usize {
        let mut given = 0;
        for run in text.split("fn terms_block_").skip(1) {
            let (header, body) = run.split_once('\n').expect("a body");
            let indent = body.len() - body.trim_start().len();
            let lines: Vec<&str> = body.lines().take_while(|line| line.trim().is_empty() || line.len() - line.trim_start().len() >= indent).collect();
            let top: Vec<&str> = lines.iter().filter(|line| line.len() - line.trim_start().len() == indent).map(|line| line.trim()).collect();
            let Some(names) = top.last().and_then(|line| line.strip_prefix('(')).and_then(|line| line.strip_suffix(",)")) else { continue };
            for name in names.split(", ") {
                let bound = top.iter().any(|line| line.contains(&format!("let {name} = ")) || line.contains(&format!("let mut {name} = ")));
                assert!(bound || header.contains(&format!("{name}: ")), "a run gives `{name}`, which it neither takes nor binds:\n{text}");
                given += 1;
            }
        }
        given
    }

    /// The printed `terms` function of the body `Long` of `ir`, with the block printed at `bound`.
    fn terms(ir: &Ir, bound: usize) -> String {
        let body = ir.bodies().find(|body| body.name() == "Long").expect("a body named Long");
        let plan = BodyPlan::build(body).unwrap_or_else(|error| panic!("Long plans: {error:?}"));
        let k = plan.functions().iter().position(|function| function.mode == PlanMode::Terms).expect("a terms function");
        AnalogPrinter::new(body, &plan).with_block_bound(bound).terms(k).unwrap_or_else(|error| panic!("Long: {error}"))
    }

    /// The statement lines of the block's functions in `text`, in the order the block runs them: the body of
    /// `terms_block` up to its first run call, then each run's body, then the rest of `terms_block`; without the calls
    /// of the runs and what a run gives back.
    fn statements(text: &str) -> Vec<String> {
        let functions = Self::functions(text);
        let block = functions.iter().find(|(name, _)| name == "terms_block").map(|(_, lines)| lines.clone()).expect("a terms_block");
        let runs: Vec<&Vec<String>> = functions.iter().filter(|(name, _)| name.starts_with("terms_block_")).map(|(_, lines)| lines).collect();
        let mut statements = Vec::new();
        for line in block {
            if line.contains("Self::terms_block_") {
                let k: usize = line.split("Self::terms_block_").nth(1).and_then(|rest| rest.split("::").next()).and_then(|k| k.parse().ok()).expect("a run index");
                statements.extend(runs[k].iter().filter(|line| !line.starts_with('(')).cloned());
            } else {
                statements.push(line);
            }
        }
        statements
    }

    /// Each `fn` of `text` whose name starts with `terms_block`, by name, with the trimmed lines of its body.
    fn functions(text: &str) -> Vec<(String, Vec<String>)> {
        let mut functions: Vec<(String, Vec<String>)> = Vec::new();
        let mut open: Option<(String, usize)> = None;
        for line in text.lines() {
            let indent = line.len() - line.trim_start().len();
            let trimmed = line.trim();
            match &open {
                None => {
                    if let Some(rest) = trimmed.strip_prefix("fn terms_block") {
                        let name = format!("terms_block{}", rest.split('<').next().unwrap_or_default());
                        open = Some((name.clone(), indent));
                        functions.push((name, Vec::new()));
                    }
                }
                Some((_, at)) if indent == *at && trimmed == "}" => open = None,
                Some(_) => functions.last_mut().expect("an open function").1.push(trimmed.to_string()),
            }
        }
        functions
    }
}

#[test]
fn the_runs_of_a_block_hold_every_statement_once_in_order() {
    // FS-24: a block of 60 `let`s and three contributions printed in runs of 8 holds the statements of the unsplit block,
    // each once and in the same order
    let ir = LongBlock::design(60);
    let (split, unsplit) = (LongBlock::terms(&ir, 8), LongBlock::terms(&ir, usize::MAX));
    assert!(split.contains("fn terms_block_7<R: RuntimeReal>"), "the block is printed in runs of 8:\n{split}");
    assert!(!unsplit.contains("fn terms_block_0"), "unsplit, the block is one function:\n{unsplit}");
    assert_eq!(LongBlock::statements(&split), LongBlock::statements(&unsplit), "the runs hold the block's statements in order");
}

#[test]
fn no_function_of_a_split_block_is_longer_than_the_bound() {
    // FS-24: a block of 400 `let`s is printed in runs; no function of the block holds more lines than the bound and the
    // return line of a run, a comment not counted
    // and a block that is one `if` with arms of 400 `let`s each: the arms are split inside the `if`
    for (ir, form) in [(LongBlock::design(400), "a block of 400"), (LongBlock::conditional(400), "an `if` with arms of 400")] {
        let text = LongBlock::terms(&ir, BlockChunks::BOUND);
        let functions = LongBlock::functions(&text);
        assert!(functions.len() >= 3, "{form} is printed in runs:\n{text}");
        for (name, lines) in &functions {
            let code = lines.iter().filter(|line| !line.starts_with("//")).count();
            assert!(code <= BlockChunks::BOUND + 1, "{form}: {name} holds {code} lines, over the bound {}", BlockChunks::BOUND);
        }
    }
}

#[test]
fn a_run_gives_back_only_what_it_takes_or_binds() {
    // the name of a field is no read of the local of that name: at a bound of 3 the first run spells `level` before the block binds
    // it, and the last spells `gain`, which only the arms of an `if` written whole bind
    let text = LongBlock::terms(&LongBlock::spelled_fields(), 3);
    assert!(text.contains("fn terms_block_2<"), "the block is printed in runs:\n{text}");
    assert!(LongBlock::gives_what_it_binds(&text) > 0, "the runs give back what the next ones read:\n{text}");
}

#[test]
fn the_runs_of_a_written_block_are_inlined_and_only_called_in_f64() {
    // step 1 of the writer of the derivatives: the block with partials is one function at run time; its runs are never
    // called by a dual number, which would build a dual instance of the whole block
    let text = LongBlock::terms(&IrBuilder::with_partials(LongBlock::design(400)), BlockChunks::BOUND);
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut inlined = 0;
    let mut outlined = 0;
    for (at, line) in lines.iter().enumerate() {
        let Some(rest) = line.strip_prefix("fn terms_") else { continue };
        let written = rest.starts_with("partials_block_") || rest.starts_with("affine_block_");
        if !written && !rest.starts_with("block_") {
            continue;
        }
        let attribute = lines[..at].iter().rev().find(|line| line.starts_with("#[inline")).expect("an inline attribute");
        assert_eq!(*attribute, if written { "#[inline(always)]" } else { "#[inline(never)]" }, "{line}");
        *(if written { &mut inlined } else { &mut outlined }) += 1;
    }
    assert!(inlined > 1 && outlined > 1, "both blocks are printed in runs ({inlined} written, {outlined} generic):\n{text}");
    for block in ["Self::terms_partials_block", "Self::terms_affine_block"] {
        for call in text.split(block).skip(1) {
            let generic = call.split('(').next().unwrap_or_default();
            // a run is called inside its block, in that block's `R`
            let run = generic.starts_with('_') && generic.ends_with("::<R>");
            assert!(run || generic == "::<f64>", "{block}{generic}: a written block is called in f64 alone");
        }
    }
}

#[test]
fn the_runs_of_a_large_written_block_stay_functions() {
    // past the size `rustc` builds as one function in reasonable time, the runs of a written block are called
    let attributes = |statements: usize| {
        let text = LongBlock::terms(&IrBuilder::with_partials(LongBlock::design(statements)), 2);
        let lines: Vec<String> = text.lines().map(|line| line.trim().to_string()).collect();
        let written = |line: &String| line.starts_with("fn terms_partials_block_");
        let inlines = lines.iter().enumerate().filter(|(_, line)| written(line));
        inlines.filter_map(|(at, _)| lines[..at].iter().rev().find(|line| line.starts_with("#[inline")).cloned()).collect::<Vec<_>>()
    };
    let (few, many) = (attributes(20), attributes(400));
    assert!(!few.is_empty() && few.len() <= 128 && few.iter().all(|attribute| attribute == "#[inline(always)]"), "{few:?}");
    assert!(many.len() > 128 && many.iter().all(|attribute| attribute == "#[inline(never)]"), "{} runs: {many:?}", many.len());
}
