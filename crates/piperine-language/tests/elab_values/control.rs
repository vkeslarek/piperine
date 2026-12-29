//! Scope: mutation, loops, exits, patterns and function values lowered by `piperine_language::elaboration` (docs/spec Part I §1.5 to §1.8, §3). Each test
//! elaborates a design of `Top` and reads the IR it gives: the locals, the statements and the
//! codes of what is refused. Run-time values are proven from source in `piperine-parity`'s
//! `source_control`.



use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::{ElaborationForms, IrReading};
#[test]
fn let_mut_lowers_to_mutable_locals_and_assignments() {
    // §1.5.12: `let mut` is a mutable local, `x = e` and `x op= e` assign it; a plain `let` and a
    // parameter stay immutable. The IR passes its own check.
    let items = "fn work(a: f64) -> f64 { let x = a; x = x + 1.0; x += 2.0; x *= 3.0; let y = x; y }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["work(1.0)"]), "Top");
    let function = ir.functions().find(|f| f.name() == "work").expect("work");
    let flags: Vec<(String, bool)> = function.locals().iter().map(|l| (l.name.clone(), l.mutable)).collect();
    assert_eq!(flags, vec![("a".to_string(), false), ("x".to_string(), true), ("y".to_string(), false)]);
    let text = IrReading::function_text(&ir, "work");
    for printed in ["x = (x + 1", "x += 2", "x *= 3"] {
        assert!(text.contains(printed), "`{printed}` in:\n{text}");
    }

    // §1.7.5: `let x;` is a local first assigned later; it is assignable in the IR though the
    // source wrote no `mut`.
    let items = "fn pick(c: bool) -> u8 { let r: u8; if c { r = 1; } else { r = 2; } r }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["pick(true)"]), "Top");
    let function = ir.functions().find(|f| f.name() == "pick").expect("pick");
    let flags: Vec<(String, bool)> = function.locals().iter().map(|l| (l.name.clone(), l.mutable)).collect();
    assert_eq!(flags, vec![("c".to_string(), false), ("r".to_string(), true)]);
    let text = IrReading::function_text(&ir, "pick");
    assert!(text.contains("r = 1") && text.contains("r = 2"), "{text}");
}

#[test]
fn loops_lower_to_the_loops_of_the_ir() {
    // §1.8.7 to §1.8.12: every form stays the IR's own loop in a function;
    // `break value` gives the loop its value's type.
    let items = "fn work(n: u8) -> u8 {\n\
                 let s = 0u8; let i = 0u8;\n\
                 while i < n { s += i; i += 1; }\n\
                 let first = loop { if s > 3 { break s; } s += 1; };\n\
                 for k in 0..n { if k == 2 { continue; } s += k; }\n\
                 for k in 1..=n { s += k; }\n\
                 first + s }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["work(5)"]), "Top");
    let text = IrReading::function_text(&ir, "work");
    for printed in ["while (i < n)", "loop {", "break s", "continue", "for k in 0u8..n", "for k in 1u8..=n"] {
        assert!(text.contains(printed), "`{printed}` in:\n{text}");
    }

    // In a reaction a `for` that leaves early is the IR's own `for` as well: no value may be unknown (§3.3), so
    // there is no counting `while` to merge.
    let body = "let hit = 0u8; for k in 0..9u8 { if k > 3 { hit = k; break; } } q <- hit;";
    let ir = SourceElaboration::ir(&ElaborationForms::reacting("", body), "Top");
    let text = ir.print_structural();
    assert!(text.contains("for k in") && !text.contains("while"), "{text}");
}

#[test]
fn a_function_returning_an_option_is_one_ir_function() {
    // MD-67 item 2 (CV-03) as C148 amends it (T250, renamed from `..._is_two_ir_functions`): an `Option` is the arena enum,
    // so a function that returns one is one IR function, as any function is; its `?` is the call of `Try::branch` and its
    // `unwrap_or` the call of the `std` method, each an instance of its own.
    let items = "fn halved(x: Option<u8>) -> Option<u8> { let v = x?; Some(v / 2) }";
    let src = ElaborationForms::reacting(items, "q <- halved(Some(8)).unwrap_or(99);");
    let ir = SourceElaboration::ir(&src, "Top");
    let names: Vec<String> = ir.functions().map(|f| f.name().to_string()).collect();
    assert_eq!(names, ["halved", "std::option::Option<T>.std::traits::Try.branch::<T, std::option::Option<U>>::<u8, u8>", "std::option::Option<T>.unwrap_or::<u8>"]);
}

/// The `Lag` case: a result that reads its own node, hoisted into each body that places it.
const LAG: &str = "module Lag(x: f64) -> f64 { tau: f64 = 1m; signal y: State; potential(y) }\nanalog for Lag { flow(y) +> tau * ddt(y) + potential(y) - x; }\n";

#[test]
fn an_analog_loop_that_contributes_or_places_is_unrolled() {
    // §11 rule 12 (CV-02 AC 2): a loop that contributes, with a constant trip count, is its unrolling;
    // the loop variable is its constant in each iteration. The IR holds no loop.
    let src = "module Top() { signal o: Electrical; signal a: Electrical; }\nanalog for Top { for k in 0..3u8 { i(o) +> (k as f64) * v(a); } }";
    let ir = SourceElaboration::ir(src, "Top");
    let text = ir.print_structural();
    assert_eq!(text.matches(" +> ").count(), 3, "{text}");
    assert!(!text.contains("for k in"), "{text}");
    for k in 0..3 {
        assert!(text.contains(&format!("(({k}u8 as f64) * probe(a, gnd))")), "iteration {k} reads its own constant:\n{text}");
    }

    // §8.3.4 (CV-02 AC 2): each iteration's placement is a distinct instance, named by its
    // position as written and the index of the loop (§21 rule 3), and its argument reads that iteration's loop variable.
    let src = format!("{LAG}module Top() {{ signal a: Electrical; signal o: Electrical; }}\nanalog for Top {{ for k in 0..3u8 {{ i(o) +> Lag(v(a) * (k as f64)); }} }}");
    let ir = SourceElaboration::ir(&src, "Top");
    let top = ir.bodies().find(|b| b.name() == "Top").expect("Top");
    let names: Vec<&str> = top.nodes().iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["a", "o", "Lag#[0][0].y", "Lag#[0][1].y", "Lag#[0][2].y"], "one node per iteration");
    assert_eq!(top.hoisted().iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), ["Lag#[0][0]", "Lag#[0][1]", "Lag#[0][2]"]);
    let text = ir.print_structural();
    for k in 0..3 {
        assert!(text.contains(&format!("(probe(a, gnd) * ({k}u8 as f64))")), "instance {k} takes its iteration's argument:\n{text}");
    }

    // A nested loop: the inner trip count reads the outer variable; 0 + 1 + 2 iterations.
    let src = "module Top() { signal o: Electrical; }\nanalog for Top { for j in 0..3u8 { for k in 0..j { i(o) +> 1.0; } } }";
    let ir = SourceElaboration::ir(src, "Top");
    assert_eq!(ir.print_structural().matches(" +> ").count(), 3);

    // An empty range contributes nothing (edge case).
    let src = "module Top() { signal o: Electrical; }\nanalog for Top { for k in 2..2u8 { i(o) +> 1.0; } i(o) +> 2.0; }";
    assert_eq!(SourceElaboration::ir(src, "Top").print_structural().matches(" +> ").count(), 1);
}

#[test]
fn a_contributing_analog_loop_without_a_constant_trip_count_is_e0416() {
    // §11 rule 12 (CV-02 AC 3): a trip count that reads a probe, and a `while`, are not constants.
    let src = "module Top() { signal o: Electrical; }\nanalog for Top { for k in 0..(v(o) as u8) { i(o) +> 1.0; } }";
    let refused = SourceElaboration::run(src, "Top").expect_err("a probe is no trip count");
    assert_eq!(SourceElaboration::codes(&refused), ["E0416"]);
    let src = "module Top() { signal o: Electrical; }\nanalog for Top { let n = 0u8; while n < 3 { i(o) +> 1.0; n += 1; } }";
    let refused = SourceElaboration::run(src, "Top").expect_err("a while has no trip count");
    assert_eq!(SourceElaboration::codes(&refused), ["E0416"]);

    // §11 rule 12: the same for a placement is the same code, `E0416` (`E0351` is retired).
    let src = format!("{LAG}module Top() {{ signal a: Electrical; signal o: Electrical; }}\nanalog for Top {{ for k in 0..(v(a) as u8) {{ i(o) +> Lag(v(a)); }} }}");
    let refused = SourceElaboration::run(&src, "Top").expect_err("a placement in a loop over a probe");
    assert_eq!(SourceElaboration::codes(&refused), ["E0416"], "a contribution in the body is named first");
    let src = format!("{LAG}module Top() {{ signal a: Electrical; signal o: Electrical; }}\nanalog for Top {{ for k in 0..(v(a) as u8) {{ let y = Lag(v(a)); }} }}");
    let refused = SourceElaboration::run(&src, "Top").expect_err("a placement in a loop over a probe");
    assert_eq!(SourceElaboration::codes(&refused), ["E0416"]);
    assert_eq!(refused[0].diagnostic.message, "a loop whose body adds structure must have a constant trip count: a bound reads something that is not known at elaboration (a probe, a carrier or a local); a bound may read only params, constants and the loop variables of the loops around it (§11 rule 12, §8.3.4)");
}

#[test]
fn a_recursion_reached_from_analog_is_residual() {
    // §3 rule 12: a recursion that makes no structure is a residual recursive function in `analog` as anywhere else, whether
    // constants decide its depth or not.
    let items = "fn tri(n: u8, x: f64) -> f64 { if n == 0 { 0.0 } else { x + tri(n - 1, x) } }";
    let ir = SourceElaboration::ir(&ElaborationForms::analog_calling(items, "tri(3, v(a))"), "Top");
    let text = IrReading::function_text(&ir, "tri");
    assert_eq!(text.matches("tri(").count(), 2, "its signature and the call of itself:\n{text}");
    assert!(!ir.print_structural().contains("let tri.n"), "nothing is expanded:\n{}", ir.print_structural());

    // Through a function that is not itself recursive.
    let items = "fn tri(n: u8, x: f64) -> f64 { if n == 0 { 0.0 } else { x + tri(n - 1, x) } }\nfn twice(x: f64) -> f64 { tri(2, x) + tri(2, x) }";
    let ir = SourceElaboration::ir(&ElaborationForms::analog_calling(items, "twice(v(a))"), "Top");
    assert!(["tri", "twice"].iter().all(|name| ir.functions().any(|f| f.name() == *name)), "{}", ir.print_structural());

    // A recursion no analog block reaches is the same recursion of the IR.
    let items = "fn tri(n: u8, x: f64) -> f64 { if n == 0 { 0.0 } else { x + tri(n - 1, x) } }";
    let src = format!("{items}\nmodule Top(in clk: Bit, out q: Bit<u8> = 0) {{ }}\ndigital for Top {{ on clk.rise() {{ q <- tri(3, 1.0) as u8; }} }}");
    let ir = SourceElaboration::ir(&src, "Top");
    assert!(ir.functions().any(|f| f.name() == "tri"));
}

#[test]
fn an_unfoldable_recursion_from_analog_is_residual() {
    // §3 rule 12: a depth read from a probe, and a recursion with no decision at all, make no structure: each elaborates to a
    // recursive function, and the run bounds its depth (`E0105` past 1 024 calls).
    let items = "fn tri(n: u8, x: f64) -> f64 { if n == 0 { 0.0 } else { x + tri(n - 1, x) } }";
    let ir = SourceElaboration::ir(&ElaborationForms::analog_calling(items, "tri(v(a) as u8, v(a))"), "Top");
    assert!(ir.functions().any(|f| f.name() == "tri"), "{}", ir.print_structural());

    let items = "fn forever(x: f64) -> f64 { forever(x) }";
    let ir = SourceElaboration::ir(&ElaborationForms::analog_calling(items, "forever(v(a))"), "Top");
    assert!(ir.functions().any(|f| f.name() == "forever"), "{}", ir.print_structural());
}

#[test]
fn phase_a_forms_fold_in_const_contexts() {
    // CV-36 AC 1: every form of phase A evaluates at elaboration to the value it has at run time, in
    // a `const`, a `const fn`, a param default and a `where`. The expected values are the same
    // computations in Rust.
    let gcd = |mut x: u32, mut y: u32| {
        while y != 0 {
            (x, y) = (y, x % y);
        }
        x
    };
    let items = "\
        fn gcd(a: u32, b: u32) -> u32 { let x = a; let y = b; while y != 0 { let t = x % y; x = y; y = t; } x }\n\
        fn fact(n: u32) -> u32 { if n == 0 { 1 } else { n * fact(n - 1) } }\n\
        fn first_square_over(limit: u32) -> u32 { let k = 0u32; loop { k += 1; if k * k > limit { break k; } } }\n\
        fn weigh(x: u32) -> f64 { match x { 0 => 0.0, 1..=3 => 1.5, n if n % 2 == 0 => 2.5, _ => 3.5 } }\n\
        fn early(n: u32) -> u32 { for k in 0..n { if k * k >= 30 { return k; } } n }\n\
        fn through_closure(n: u32) -> u32 { let double = |x: u32| x * 2; let s = 0u32; for k in 1..=n { if k == 3 { continue; } s += double(k); } s }\n\
        fn pick(v: u32) -> u32 { if let 0..=2 = v { return 10; } let 3 = v else { return 99; }; let n = 0u32; while let 0..=4 = n { n += 2; } 30 + n }\n\
        const GCD: u32 = gcd(84, 36);\n\
        const FACT: u32 = fact(5);\n";
    let src = format!(
        "{items}module Top() {{\n\
            a: f64 = GCD as f64;\n\
            b: f64 = FACT as f64;\n\
            c: f64 = first_square_over(40) as f64;\n\
            d: f64 = weigh(0) + weigh(2) + weigh(8) + weigh(9);\n\
            e: f64 = early(100) as f64;\n\
            f: f64 = through_closure(5) as f64 where f > 0.0;\n\
            h: f64 = (pick(1) + pick(3) + pick(7)) as f64;\n\
        }}\nmodule Unused() {{ }}"
    );
    let ir = SourceElaboration::ir(&src, "Top");
    let real = |name: &str| match IrReading::default_of(&ir, name) {
        piperine_ir::TypeConstant::Real(r) => r.get(),
        other => panic!("{name} is {other:?}"),
    };
    assert_eq!(real("a"), f64::from(gcd(84, 36)), "a `while` over mutable locals (§1.8.8)");
    assert_eq!(real("b"), 120.0, "a recursion (§3 rule 12)");
    assert_eq!(real("c"), 7.0, "`loop` with `break value` (§1.8.9)");
    let weigh = |x: u32| match x {
        0 => 0.0,
        1..=3 => 1.5,
        n if n % 2 == 0 => 2.5,
        _ => 3.5,
    };
    assert_eq!(real("d"), weigh(0) + weigh(2) + weigh(8) + weigh(9), "range patterns, a guard and a binder (§1.8.4)");
    assert_eq!(real("e"), 6.0, "`return` from inside a `for` (§1.8.12)");
    assert_eq!(real("f"), f64::from((1..=5u32).filter(|k| *k != 3).map(|k| k * 2).sum::<u32>()), "a closure, `continue` and `..=` (§1.8.10)");

    assert_eq!(real("h"), 10.0 + 36.0 + 99.0, "`if let`, `let .. else` and `while let` with range patterns (§1.7.5, §1.8.4)");

    // The `where` of a param folds the same forms: a condition over a `const fn` that loops.
    let src = format!("{items}module Top() {{ g: f64 = 1.0 where gcd(12, 18) == 6 && fact(4) == 24; }}");
    SourceElaboration::ir(&src, "Top");
    let src = format!("{items}module Top() {{ g: f64 = 1.0 where gcd(12, 18) == 7; }}");
    let refused = SourceElaboration::run(&src, "Top").expect_err("the `where` is false");
    assert_eq!(SourceElaboration::codes(&refused), ["E0317"]);
}

#[test]
fn a_panic_in_a_const_evaluation_names_the_expression() {
    // §1 rule 11 and Q5 (CV-36 AC 2): a division by zero reached through a loop and a call nested past 1 024
    // are elaboration errors, `E0104`, at the expression; a loop that never ends is `E0106` (below).
    let division = "fn bad() -> u32 { let s = 0u32; loop { s += 1; if s > 3 { break; } } 10 / (s - 4) }\nconst X: u32 = bad();\nmodule Top() { a: f64 = X as f64; }";
    let refused = SourceElaboration::run(division, "Top").expect_err("a division by zero");
    assert_eq!(SourceElaboration::codes(&refused), ["E0104"]);
    let message = &refused[0].diagnostic.message;
    assert!(message.contains("division by zero"), "{message}");
    let span = refused[0].diagnostic.span();
    assert_eq!(&division[span.start..span.end], "10 / (s - 4)", "the diagnostic sits on the expression that panics");

    let endless = "fn spin() -> u32 { let s = 0u32; loop { s += 1; } }\nconst X: u32 = spin();\nmodule Top() { a: f64 = X as f64; }";
    // Re-pinned by EVAL-07 (Appendix C.2): each iteration is a step, so a loop that never ends is cut by the step limit of the
    // evaluation (2^24, `E0106`) before the limit of one loop (2^24 iterations, `E0104`) can be passed; the loop's own limit
    // binds only where a host raises the step limit.
    let refused = SourceElaboration::run(endless, "Top").expect_err("a loop with no end");
    assert_eq!(SourceElaboration::codes(&refused), ["E0106"]);
    assert!(refused[0].diagnostic.message.contains("`spin`") && refused[0].diagnostic.message.contains("step limit"), "{:?}", refused[0].diagnostic.message);

    let deep = "fn down(n: u32) -> u32 { if n == 0 { 0 } else { down(n - 1) } }\nconst X: u32 = down(2000);\nmodule Top() { a: f64 = X as f64; }";
    let refused = SourceElaboration::run(deep, "Top").expect_err("a call nested too deep");
    assert_eq!(SourceElaboration::codes(&refused), ["E0104"]);
    assert!(refused[0].diagnostic.message.contains("1 024"), "{:?}", refused[0].diagnostic.message);
    // the same recursion within the bound is the value
    let within = "fn down(n: u32) -> u32 { if n == 0 { 7 } else { down(n - 1) } }\nconst X: u32 = down(1000);\nmodule Top() { a: f64 = X as f64; }";
    assert_eq!(IrReading::default_of(&SourceElaboration::ir(within, "Top"), "a"), piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(7.0)));
}

#[test]
fn a_limit_in_a_loop_that_is_not_unrolled_is_e0416_and_in_an_unrolled_loop_is_a_site_each() {
    // §14.7.5a: a site has one result per solve, so a `while` that reads one once per iteration is refused by name
    let src = "module Top() { signal a: Electrical; signal o: Electrical; }\nanalog for Top { let m = v(a); let n = 0u8; while n < 2 { m = m * 3.0; let d = limit(a, |new, old| new); i(o) +> d * m; n += 1; } }";
    let refused = SourceElaboration::run(src, "Top").expect_err("a limit in a while is no site");
    assert_eq!(SourceElaboration::codes(&refused), ["E0416"]);
    // an unrolled `for` is one site per copy
    let src = "module Top() { signal a: Electrical; signal o: Electrical; signal held: [Tracked; 2]; }\nanalog for Top { let m = v(a); for j in 0..2u8 { potential(held[j]) +> m * m; let d = limit(held[j], |new, old| new); i(o) +> d; m = m * 3.0; } }";
    assert!(SourceElaboration::run(src, "Top").is_ok());
}

#[test]
fn a_for_with_a_constant_trip_count_that_holds_only_a_limit_unrolls_to_a_site_each() {
    // §14.7.5a: a `limit` is a reason to unroll, as a `delay` is; the `for` holds nothing else, two copies are two sites
    let src = "module Top() { signal a: Electrical; signal o: Electrical; signal held: [Tracked; 2]; }\nanalog for Top { let s = 0.0; for j in 0..2 { potential(held[j]) +> v(a) * (j as f64 + 1.0); s = s + limit(held[j], |new, old| new); } v(o) +> s; }";
    let printed = format!("{}", SourceElaboration::run(src, "Top").expect("a limit in a constant-trip for unrolls"));
    assert!(printed.contains("limit L0 \"limit0\"") && printed.contains("limit L1 \"limit1\"") && !printed.contains("limit L2"), "{printed}");
    // a `while` that holds only a `limit` has no trip count: `E0416`
    let src = "module Top() { signal a: Electrical; signal o: Electrical; }\nanalog for Top { let s = 0.0; let n = 0; while n < 2 { s = s + limit(a, |new, old| new); n += 1; } v(o) +> s; }";
    let refused = SourceElaboration::run(src, "Top").expect_err("a limit in a while is no site");
    assert_eq!(SourceElaboration::codes(&refused), ["E0416"]);
}

#[test]
fn a_ddx_that_reads_its_own_result_through_a_runtime_loop_is_refused_by_name() {
    // §14.2.3, the loop rule: `d = ddx(d)` in a `while` reads a tangent one order higher each iteration; no twins of a fixed order
    // hold it, so the loop needs a constant trip count (`E0416`, §11 rule 12), never cut off at an order that reads the next one as zero
    let src = "module Top() { signal a: Electrical; signal o: Electrical; }\nanalog for Top { let n = 0; let d = v(a) * v(a) * v(a); while n < 2 { d = ddx(d, v(a)); n += 1; } v(o) +> d; }";
    let refused = SourceElaboration::run(src, "Top").expect_err("a ddx of its own result in a while has no fixed order");
    assert_eq!(SourceElaboration::codes(&refused), ["E0416"]);
    assert_eq!(refused[0].diagnostic.message, "a `ddx` in a loop reads, through a local the loop assigns, a value made from its own result: its order grows with the iterations (§14.2.3, \"The loop rule\")");
}

#[test]
fn a_ddt_or_a_noise_in_a_loop_with_no_trip_count_is_e0416_naming_the_site() {
    // §11 rule 12: a `ddt` and a `noise` are sites, so a `while` that holds one has no trip count to unroll by
    // and so has a `loop`, even one that a `break` leaves after its first pass
    for call in ["ddt(a)", "noise(1e-16, None)"] {
        for looped in [format!("let n = 0; while n < 2 {{ s = s + {call}; n += 1; }}"), format!("loop {{ s = s + {call}; break; }}")] {
            let src = format!("module Top() {{ signal a: Electrical; signal o: Electrical; }}\nanalog for Top {{ let s = 0.0; {looped} v(o) +> s; }}");
            let refused = SourceElaboration::run(&src, "Top").expect_err("a site in a loop with no trip count");
            assert_eq!(SourceElaboration::codes(&refused), ["E0416"], "{looped}");
            assert_eq!(refused[0].diagnostic.message, "a loop whose body adds structure must have a constant trip count: a `while` or a `loop` has no trip count (§11 rule 12, §8.3.4)");
        }
        // and so has a `for` whose range reads a probe or a local, whose trip count does not fold, and a `for` over an array
        for (looped, reason) in [("let n = 0; for k in 0..((v(a) * 3.0) as i64)", FOR_OVER_A_PROBE_REASON), ("let n = 2; for k in 0..n", FOR_OVER_A_PROBE_REASON), ("let n = 0; for k in [1.0, 2.0]", FOR_NOT_OVER_A_RANGE_REASON)] {
            let src = format!("module Top() {{ signal a: Electrical; signal o: Electrical; }}\nanalog for Top {{ let s = 0.0; {looped} {{ s = s + {call}; }} v(o) +> s; }}");
            let refused = SourceElaboration::run(&src, "Top").expect_err("a site in a for with no constant trip count");
            assert_eq!(SourceElaboration::codes(&refused), ["E0416"], "{call} in {looped}");
            assert_eq!(refused[0].diagnostic.message, format!("{ADDS_STRUCTURE}{reason}"));
        }
    }
}

/// The start of the `E0416` message for a loop with no constant trip count, before the reason it has none.
const ADDS_STRUCTURE: &str = "a loop whose body adds structure";

/// The rest of the `E0416` message for a `for` whose range reads a probe, after the start of the message.
const FOR_OVER_A_PROBE_REASON: &str = " must have a constant trip count: a bound reads something that is not known at elaboration (a probe, a carrier or a local); a bound may read only params, constants and the loop variables of the loops around it (§11 rule 12, §8.3.4)";

/// The rest of the `E0416` message for a `for` over something other than a range, after the start of the message.
const FOR_NOT_OVER_A_RANGE_REASON: &str = " must have a constant trip count: a `for` that is not over a range with both bounds has no constant trip count (§11 rule 12, §8.3.4)";

#[test]
fn a_placement_a_site_and_a_contribution_in_a_loop_with_no_trip_count_are_one_code() {
    // §11 rule 12 is one rule, so its one code: a `while` or a `loop` that holds a placement of a module, a core site (a
    // placement too, §8.3.6) or a contribution is `E0416` with the one message of the rule (`E0351` is retired)
    for statement in ["let y = Lag(v(a)); s = s + y;", "s = s + ddt(a);", "i(a) +> 1.0;"] {
        for looped in [format!("let n = 0; while n < 2 {{ {statement} n += 1; }}"), format!("loop {{ {statement} break; }}")] {
            let src = format!("{LAG}module Top() {{ signal a: Electrical; signal o: Electrical; }}\nanalog for Top {{ let s = 0.0; {looped} v(o) +> s; }}");
            let refused = SourceElaboration::run(&src, "Top").expect_err("a loop with no trip count that makes structure");
            assert_eq!(SourceElaboration::codes(&refused), ["E0416"], "{looped}");
            assert_eq!(refused[0].diagnostic.message, "a loop whose body adds structure must have a constant trip count: a `while` or a `loop` has no trip count (§11 rule 12, §8.3.4)");
        }
        // a `for` whose range reads a probe has no constant trip count either (`for k in 0..(v(a) as u8)`)
        let src = format!("{LAG}module Top() {{ signal a: Electrical; signal o: Electrical; }}\nanalog for Top {{ let s = 0.0; for k in 0..(v(a) as u8) {{ {statement} }} v(o) +> s; }}");
        let refused = SourceElaboration::run(&src, "Top").expect_err("a for over a probe that makes structure");
        assert_eq!(SourceElaboration::codes(&refused), ["E0416"], "{statement} in a for over a probe");
        assert_eq!(refused[0].diagnostic.message, format!("{ADDS_STRUCTURE}{FOR_OVER_A_PROBE_REASON}"));
    }
}

#[test]
fn each_copy_of_an_unrolled_for_makes_its_own_ddt_and_noise_reading_the_loop_variable() {
    // §11 rule 12 and §14.8.2: each copy is an instance of its own, its input read with the copy's constant `j`; the values a
    // `ddt` keeps the past of are the elements of an array of signals, each its own expression (§6 rule 19)
    let src = "module Top() { signal a: Electrical; signal o: Electrical; signal q: [Charge; 2]; }\nanalog for Top { let s = 0.0; for j in 0..2 { charge(q[j]) +> v(a) * 1m * (j as f64 + 1.0); s = s + ddt(q[j]) + noise(1e-16 * (j as f64 + 1.0), None); } v(o) +> s; }";
    let printed = format!("{}", SourceElaboration::run(src, "Top").unwrap_or_else(|report| panic!("{report:?}")));
    for site in ["d0", "d1", "noise0", "noise1"] {
        assert!(printed.contains(&format!("\"{site}\"")), "{site}: {printed}");
    }
    assert!(!printed.contains("\"d2\"") && !printed.contains("\"noise2\""), "{printed}");
}

#[test]
fn each_copy_of_an_unrolled_for_makes_its_own_delay_convolve_and_last_accepted_site() {
    // §11 rule 12, "one copy per iteration": a site is made per copy over that copy's input, never the first copy's read by both:
    // the element each iteration contributes is an explicit node (§6 rule 19), so its past is that of its expression
    let sites = [("delay(held[j], 1n)", "delay"), ("convolve(held[j], |lag| lag, 1.0, |f| (1.0, 0.0))", "convolution"), ("last_accepted(held[j]).unwrap_or(0.0)", "last_accepted")];
    for (call, site) in sites {
        let src = format!("module Top() {{ signal a: Electrical; signal o: Electrical; signal held: [Tracked; 2]; }}\nanalog for Top {{ let s = 0.0; for j in 0..2 {{ potential(held[j]) +> v(a) * (j as f64 + 1.0); s = s + {call}; }} v(o) +> s; }}");
        let printed = format!("{}", SourceElaboration::run(&src, "Top").unwrap_or_else(|report| panic!("{site}: {report:?}")));
        // each copy's input is written once: at its site, or in the block where the site reads it from
        for copy in 0..2 {
            let input = format!("(probe(a, gnd) * (({copy}i32 as f64) + 1.0))");
            assert!(printed.contains(&format!("  {site}{copy}(")) && printed.matches(&input).count() == 1, "copy {copy}: {printed}");
        }
        assert!(!printed.contains(&format!("  {site}2(")), "{printed}");
    }
}

#[test]
fn name11_ac2_b_b_evaluated_b_type_bool_evaluate() {
    // NAME-11 AC 2, C89: `a && b` and `a || b` of two `bool`s evaluate `b` only where `a` does not decide: the IR keeps the
    // short-circuit operators, `i < n && xs[i] > 0.0` never reads `xs[i]` at `i == n`
    let items = "fn guarded(xs: [f64; 3], i: u8) -> bool { i < 3 && xs[i] > 0.0 }\nfn either(xs: [f64; 3], i: u8) -> bool { i >= 3 || xs[i] > 0.0 }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["guarded([1.0, 2.0, 3.0], 3)", "either([1.0, 2.0, 3.0], 3)"]), "Top");
    let guarded = IrReading::function_text(&ir, "guarded");
    let either = IrReading::function_text(&ir, "either");
    assert!(guarded.contains("(i < 3u8) && ") && guarded.contains("xs[i]"), "{guarded}");
    assert!(either.contains("(i >= 3u8) || ") && either.contains("xs[i]"), "{either}");
}

#[test]
fn name11_ac7_model_implements_logicalor_logicaland_type_crate_call() {
    // NAME-11 AC 7, C94: a model's `impl LogicalOr` and `impl LogicalAnd` for its type are what `||` and `&&` call, the right operand
    // passed as the closure `|| rhs`: the IR calls the instance of the `impl` function with a closure, never the `bool` operator
    let items = "struct Flag { lit: bool, weight: f64 }\n\
                 impl LogicalOr for Flag { fn logical_or<F: Fn() -> Flag>(self, rhs: F) -> Flag { if self.lit { self } else { rhs() } } }\n\
                 impl LogicalAnd for Flag { fn logical_and<F: Fn() -> Flag>(self, rhs: F) -> Flag { if self.lit { rhs() } else { self } } }\n\
                 fn flag(lit: bool, weight: f64) -> Flag { Flag { lit: lit, weight: weight } }\n\
                 fn pick() -> f64 { let a = flag(false, 4.0) || flag(true, 8.0); let b = a && flag(true, 16.0); b.weight }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["pick()"]), "Top");
    let pick = IrReading::function_text(&ir, "pick");
    // re-pinned at merge point 4g: T533 qualifies the IR name of a trait item by the trait's path (`Flag.std::traits::LogicalOr.logical_or`)
    assert!(pick.contains("let a = \"Flag.std::traits::LogicalOr.logical_or::<fn() -> struct `Flag`>\"(flag(false, 4.0), || flag(true, 8.0))"), "{pick}");
    assert!(pick.contains("let b = \"Flag.std::traits::LogicalAnd.logical_and::<fn() -> struct `Flag`>\"(a, || flag(true, 16.0))"), "the left operand is `self`, the right a closure: {pick}");
    let printed = ir.print_structural();
    assert!(printed.contains("// instance of Flag.std::traits::LogicalOr.logical_or") && printed.contains("if (self.0 : bool) { self } else { rhs() }"), "the impl calls its closure where it runs it: {printed}");
}

#[test]
fn name12_ac4_model_implements_try_type_crate_value_type() {
    // NAME-12 AC 4, C99: a model's `impl Try` for its type is what `?` calls: the IR calls the instance of its `branch`, holds the
    // `ControlFlow` it gives, reads the payload of `Continue` and returns the payload of `Break`
    let items = "struct Reading { ok: bool, value: f64 }\n\
                 struct Failed { code: f64 }\n\
                 impl Try<f64, Failed> for Reading { fn branch(self) -> ControlFlow<f64, Failed> { if self.ok { ControlFlow::Continue(self.value) } else { ControlFlow::Break(Failed { code: self.value }) } } }\n\
                 fn twice(r: Reading) -> Failed { let x = r?; Failed { code: x * 2.0 } }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["twice(Reading { ok: true, value: 5.0 })"]), "Top");
    let twice = IrReading::function_text(&ir, "twice");
    // re-pinned at merge point 4g: T533 qualifies the IR name of a trait item by the trait's path
    assert!(twice.contains("let branch = \"Reading.std::traits::Try.branch::<f64, Failed>\"(r);"), "the call of the impl, held in a local: {twice}");
    assert!(twice.contains("if matches!(branch, \"ControlFlow<f64, Failed>\"::Continue) {") && twice.contains("(return (branch as variant 1 .0 : t1) : f64)"), "`Continue` gives its payload and `Break` returns its own: {twice}");
}

/// The three places a value is lowered or folded: a param value, an analog body and a digital reaction, each calling `call`.
pub(super) struct ThreePositions;

impl ThreePositions {
    /// The source of a design whose `Top` reads `call` as a param value, in an analog body and in a reaction, after the `items`.
    pub(super) fn sources(items: &str, call: &str) -> Vec<(&'static str, String)> {
        let param = format!("{items}\nmodule Src(p: Electrical) {{ level: f64 = {call}; }}\nanalog for Src {{ v(p, gnd) +> level; }}\nmodule Top() {{ signal a: Electrical; let s = Src(a); }}");
        let body = format!("{items}\nmodule Src(p: Electrical) {{}}\nanalog for Src {{ v(p, gnd) +> {call}; }}\nmodule Top() {{ signal a: Electrical; let s = Src(a); }}");
        let reaction = format!("{items}\nmodule Src(in clk: Bit, out lv: Bit<f64> = 0.0) {{}}\ndigital for Src {{ on clk.rise() {{ lv <- {call}; }} }}\nmodule Top() {{ signal clk: Bit = false; signal lv: Bit<f64>; let s = Src(clk, lv); }}");
        vec![("a param value", param), ("an analog body", body), ("a digital reaction", reaction)]
    }
}

#[test]
fn a_right_operand_that_assigns_a_captured_local_is_refused_for_every_logical_operator() {
    // §1.5.12 and H.10: the right operand of `||` and `&&` is a closure, and a name a closure captures is no place: `E0183`, as for a
    // closure written out, for a user type's operator and for `bool`'s alike
    let flag = "struct Flag { lit: bool, weight: f64 }\n\
                impl LogicalOr for Flag { fn logical_or<F: Fn() -> Flag>(self, rhs: F) -> Flag { if self.lit { self } else { rhs() } } }\n\
                fn flag(lit: bool, weight: f64) -> Flag { Flag { lit: lit, weight: weight } }";
    let user = format!("{flag}\nfn pick() -> f64 {{ let n = 0.0; let b = flag(false, 4.0) || {{ n = n + 10.0; flag(true, 8.0) }}; b.weight + n }}");
    let cases = [
        user.as_str(),
        "fn pick() -> f64 { let n = 0.0; let b = false || { n = n + 10.0; true }; if b { n } else { 1.0 } }",
        "fn pick() -> f64 { let n = 0.0; let b = true && { n = n + 10.0; true }; if b { n } else { 1.0 } }",
    ];
    for items in cases {
        for (position, source) in ThreePositions::sources(items, "pick()") {
            let refused = SourceElaboration::run(&source, "Top").expect_err(position);
            assert_eq!(SourceElaboration::codes(&refused), ["E0183"], "{position}: {items}");
        }
    }
}

#[test]
fn an_exit_in_an_operand_runs_after_the_operands_before_it() {
    // §1.5.16 and §1.5.18, by hand in a param value: `counted` reaches `n` = 2, `w` = 1.5 and leaves in the operand after the block
    // that counts, 1.5 + 100 * 2; `nested` returns 7 from the argument of the argument; `chosen` leaves the `for` in its third pass,
    // from the condition of the `while`, with 3 + 20
    let items = "fn twice(x: f64) -> f64 { 2.0 * x }\n\
                 fn counted(x: f64) -> f64 { let (n, w) = (0.0, x); loop { w = { n += 1.0; w } + (if w > 1.0 { break w + 100.0 * n } else { 1.0 }); } }\n\
                 fn nested(x: f64) -> f64 { 1.0 + twice(x + twice(return x + 6.5)) }\n\
                 fn chosen(x: f64) -> f64 { let (n, w) = (0.0, x - 0.5); for i in 0..5 { while (if i == 2 { break } else { w < 3.0 }) { w += 1.0; } n += 10.0; } w + n }";
    for (position, source) in ThreePositions::sources(items, "counted(0.5) + 1000.0 * nested(0.5) + 1000000.0 * chosen(0.5)") {
        let ir = SourceElaboration::run(&source, "Top").unwrap_or_else(|refused| panic!("{position}: {refused:?}"));
        if position == "a param value" {
            let values: Vec<String> = ir.instance_at("Top.s").expect("the instance").params().iter().map(|value| value.to_string()).collect();
            assert_eq!(values, ["23007201.5"], "{position}");
            continue;
        }
        // the operand before the exit is written before it, and nothing after it
        let nested = IrReading::function_text(&ir, "nested");
        assert!(nested.contains("return (x + 6.5)") && !nested.contains("twice"), "{position}: {nested}");
    }
}

#[test]
fn a_return_in_a_loop_leaves_the_inlined_function_around_it() {
    // §1.8.11: a function that emits is lowered where it is called, so its `return` leaves the loops of its body one by one, each
    // before what reads the value of the loop, wherever the loop stands
    for body in [
        "let y = 1.0 + loop { if x > 2.0 { return 5.0; } x += 1.0; if x > 9.0 { break x; } }; emit(\"seen\", x: y); y",
        "let y = loop { if x > 2.0 { return 5.0; } break 1.0; }; y + 1.0",
        "loop { if x > 2.0 { return 5.0; } x += 1.0; }",
        "let y = 0.0; y = loop { x += 1.0; if x > 2.0 { return x; } if x < 0.0 { break x; } }; y",
        "if loop { x += 1.0; if x > 2.0 { return x; } if x < 0.0 { break true; } } { 1.0 } else { 2.0 }",
        "for i in 0..3 { let y = 1.0 + loop { if x > 2.0 { return 5.0; } x += 1.0; break x; }; x = y; } x",
    ] {
        let items = format!("fn noted(given: f64) -> f64 {{ let x = given; emit(\"called\", x: x); {body} }}");
        let source = format!("{items}\nmodule Top(in clk: Bit, in level: Bit<f64>, out q: Bit<f64> = 0.0) {{}}\ndigital for Top {{ on clk.rise() {{ q <- noted(level); }} }}");
        SourceElaboration::run(&source, "Top").unwrap_or_else(|refused| panic!("{body}: {refused:?}"));
    }
}

#[test]
fn a_try_in_the_right_operand_of_a_logical_operator_leaves_its_closure() {
    // H.10 and §1.5.15: the right operand of `||` is the closure `|| rhs`, so its `?` and its `return` leave that closure, not the
    // function: `pick(None)` gives `Some(-1 + 100)` (the impl reads the closure's `None` as -1), `pick(Some(3))` gives `Some(6 + 100)`,
    // and `b(false)` reads the closure's `false`, so the sum is 106 + 1 000 * 99 + 10^6 * 2 + 10^7 * 1 = 12 099 106 in a param value;
    // the analog body and the reaction call the closure, whose `return`s are its own
    let items = "struct Flag { lit: bool, weight: f64 }\n\
                 impl LogicalOr<Option<f64>, f64> for Flag { fn logical_or<F: Fn() -> Option<f64>>(self, rhs: F) -> f64 { if self.lit { self.weight } else { rhs().unwrap_or(-1.0) } } }\n\
                 fn pick(x: Option<f64>) -> Option<f64> { let w = Flag { lit: false, weight: 4.0 } || Some(x? * 2.0); Some(w + 100.0) }\n\
                 fn b(c: bool) -> f64 { let r = c || { return false; }; if r { 1.0 } else { 2.0 } }";
    let call = "pick(Some(3.0)).unwrap_or(0.0) + 1000.0 * pick(None).unwrap_or(0.0) + 1000000.0 * b(false) + 10000000.0 * b(true)";
    for (position, source) in ThreePositions::sources(items, call) {
        let ir = SourceElaboration::run(&source, "Top").unwrap_or_else(|refused| panic!("{position}: {refused:?}"));
        if position == "a param value" {
            let values: Vec<String> = ir.instance_at("Top.s").expect("the instance").params().iter().map(|value| value.to_string()).collect();
            assert_eq!(values, ["12099106.0"], "{position}");
            continue;
        }
        // the `?` returns the closure's `None`, so `pick` is always `Some`; the `return` of `b` is the closure's `false`. Re-pinned by
        // T250 (C148): the `?` is the call of `Option`'s `Try::branch`, its `Break` the closure's `return`, and `pick` one function
        let option = format!("t{}", ir.types().iter().position(|ty| ty.path == "std::option::Option<f64>").expect("`Option<f64>` is in the arena"));
        let pick = IrReading::function_text(&ir, "pick");
        let branch = "let branch = \"std::option::Option<T>.std::traits::Try.branch::<T, std::option::Option<U>>::<f64, f64>\"(x); if matches!(branch, \"ControlFlow<f64, std::option::Option<f64>>\"::Continue)";
        let closure = format!("|| (\"Option<f64>\"::Some(({{ {branch} {{ (branch as variant 0 .0 : f64) }} else {{ (return (branch as variant 1 .0 : {option}) : f64) }} }} * 2.0)) : {option}))");
        assert!(pick.contains(&closure) && pick.trim_end().ends_with(&format!("\n  (\"Option<f64>\"::Some((w + 100.0)) : {option})")), "{position}: {pick}");
        assert!(IrReading::function_text(&ir, "b").contains("let r = (c || || { (return false : bool) }())"), "{position}: {}", ir.print_structural());
    }
    // the closure of a `bool` operator returns a `bool`, so a `?` of an `Option` in it is the `E0180` of a result `Try` does not give
    let refused = SourceElaboration::run(&ThreePositions::sources("fn f(x: Option<bool>) -> Option<bool> { Some(false || x?) }", "if f(None).unwrap_or(true) { 1.0 } else { 2.0 }")[1].1, "Top").expect_err("a `?` of an `Option` in a `bool` operand");
    assert_eq!(SourceElaboration::codes(&refused), ["E0180"]);
}

#[test]
fn q1c_gives_31_for_g_of_10_at_n_7() {
    // R-4 (probe `q1c.msl`): a closure that wraps itself in a run-time loop, `g = |x: u8| g(x) + i`, each wrap capturing the
    // `g` and the `i` of its making (§1.5.14). At `n = 7` it gives `10 + 0 + 1 + .. + 6 = 31`.
    let items = "fn wrap(n: u8) -> u8 { let g = |x: u8| x; let i = 0u8; while i < n { g = |x: u8| g(x) + i; i += 1; } g(10) }";

    // In a param value the elaborator evaluates the loop and every wrap: the default is 31.
    let values = IrReading::param_values(&ElaborationForms::with_params(items, "p: u8 = wrap(7);"));
    assert_eq!(values, vec!["31".to_string()]);

    // In a reaction the loop stays a run-time `while` and `g` holds the enum over its two leaves (T249 re-pins the closure
    // values and `$copy` lets of T240's record: the closures chosen at run time are now that enum, P2.2). The wrap is the variant
    // of its leaf whose fields are the `g` and the `i` of its making, so its environment holds a value of its own enum: the
    // nesting is `n` deep at run time, and the field is held indirectly (R-4, `TypeReach`).
    let ir = SourceElaboration::ir(&ElaborationForms::reacting(items, "q <- wrap(7);"), "Top");
    let text = IrReading::function_text(&ir, "wrap");
    assert!(text.contains("local mut g: t0"), "{text}");
    assert!(text.contains("let g = (Leaves::Leaf0() : t0)"), "{text}");
    assert!(text.contains("while (i < n) { g = (Leaves::Leaf1(g, i) : t0); i += 1u8 }"), "{text}");
    assert!(text.contains("wrap$leaves1(g, 10u8)"), "{text}");
    // the dispatch: the wrap's arm calls the dispatch again on the `g` it holds
    let dispatch = IrReading::function_text(&ir, "wrap$leaves1");
    assert!(dispatch.contains("(dispatch value { Leaves::Leaf0() => argument0; Leaves::Leaf1(g, i) => (wrap$leaves1(g, argument0) + i) } : u8)"), "{dispatch}");
    // the field of the wrap that holds `g` reaches its own enum, so it alone is held indirectly
    let leaves = piperine_ir::IrTypeId(ir.types().iter().position(|data| data.name == "Leaves").expect("the enum over the leaves") as u32);
    let piperine_ir::ModelTypeKind::Enum { variants, .. } = &ir.type_data(leaves).kind else { panic!("the leaves make an enum") };
    let reach = piperine_ir::TypeReach::new(ir.types());
    let indirect: Vec<Vec<bool>> = variants.iter().map(|variant| variant.fields.iter().map(|(_, held)| reach.is_indirect(leaves, held)).collect()).collect();
    assert_eq!(indirect, vec![vec![], vec![true, false]]);
}

#[test]
fn eval05_ac3_iterates_array_range_iterator_irrefutable_pattern_accept() {
    // EVAL-05 AC 3: a `for` over an array of tuples, over a range and an inclusive range, and over iterators (`enumerate`, `zip`),
    // each with an irrefutable pattern, is accepted and lowered
    let source = "fn walk(x: f64) -> f64 {\n\
                  let pairs = [(x, 2.0), (3.0, 4.0)]; let row = [1.0, 2.0]; let s = 0.0;\n\
                  for (a, b) in pairs { s += a * b; }\n\
                  for i in 0..3 { s += i as f64; }\n\
                  for _ in 0..=1 { s += 100.0; }\n\
                  for (k, v) in row.iter().enumerate() { s += (k as f64) * v; }\n\
                  for (a, b) in row.iter().zip([10.0, 20.0].iter()) { s += a * b; }\n\
                  s\n\
                  }\n\
                  module Top() { signal o: Electrical; }\n\
                  analog for Top { v(o, gnd) +> walk(v(o, gnd)); }";
    let ir = SourceElaboration::ir(source, "Top");
    assert!(ir.functions().any(|function| function.name() == "walk"), "{}", ir.print_structural());
}
