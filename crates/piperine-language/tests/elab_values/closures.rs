//! Scope: the exits of a closure (docs/spec Part I §1.5.14, §1.5.15, Appendix H.10): a `return` and a `?` inside a closure leave
//! the closure with a value of its result type, never the function or the body around it, in a param value, an analog body and a
//! reaction. The values the bodies and reactions run to are read in `piperine-parity`'s `source_values` (`fixes.rs`).

use super::control::ThreePositions;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The items of the tests: `Reading` with an `impl Try` whose `Break` gives the value itself, and `pick`, whose closures leave
/// early through a `return`, a `?` of an `Option` and a `?` of the `impl Try`.
struct ClosureExitItems;

impl ClosureExitItems {
    /// `pick()` is `r(2) + r(0.25) + 100 (o(Some 1) + o(None)) + 1000 (t(failed 3) + t(3))` = `10 + 0.5 + 100 (2 - 1) + 1000 (3 +
    /// 3.25)` = 6 360.5: `r` returns 10 above 1, `o` returns `None` for `None`, `t` returns the value of a failed reading.
    const ITEMS: &'static str = "struct Reading { ok: bool, value: f64 }\n\
        impl Try<f64, f64> for Reading { fn branch(self) -> ControlFlow<f64, f64> { if self.ok { ControlFlow::Continue(self.value) } else { ControlFlow::Break(self.value) } } }\n\
        fn pick() -> f64 {\n\
            let r = |y: f64| -> f64 { if y > 1.0 { return 10.0; } y * 2.0 };\n\
            let o = |q: Option<f64>| -> Option<f64> { let w = q?; Some(w + 1.0) };\n\
            let t = |m: Reading| -> f64 { m? + 0.25 };\n\
            r(2.0) + r(0.25) + 100.0 * (o(Some(1.0)).unwrap_or(-1.0) + o(None).unwrap_or(-1.0)) + 1000.0 * (t(Reading { ok: false, value: 3.0 }) + t(Reading { ok: true, value: 3.0 }))\n\
        }";
}

/// `return` and `?` (of a model's own `impl Try` and of an `Option`) inside a closure give the closure's value: the param
/// value folds to 6 360.5, and the analog body and the reaction lower each exit as the closure's own `return`, which `Ir::check`
/// admits inside a closure, the function around it returning only its tail.
#[test]
fn a_return_and_a_try_leave_the_closure_alone() {
    for (position, source) in ThreePositions::sources(ClosureExitItems::ITEMS, "pick()") {
        let ir = SourceElaboration::run(&source, "Top").unwrap_or_else(|refused| panic!("{position}: {refused:?}"));
        if position == "a param value" {
            let values: Vec<String> = ir.instance_at("Top.s").expect("the instance").params().iter().map(|value| value.to_string()).collect();
            assert_eq!(values, ["6360.5"], "{position}");
            continue;
        }
        let text = ir.print_structural();
        let lines: Vec<&str> = text.lines().skip_while(|line| !line.starts_with("fn pick(")).take_while(|line| !line.starts_with("instance ")).collect();
        let bound = |name: &str| lines.iter().find(|line| line.starts_with(&format!("  let {name} = |"))).copied().unwrap_or_else(|| panic!("{position}: no closure {name}: {text}"));
        assert_eq!(bound("r"), "  let r = |y| { if (y > 1.0) { (return 10.0 : ()) } else { () }; (y * 2.0) }", "{position}");
        // re-pinned by T250 (C148): the `?` of an `Option` is the call of its `Try::branch`, as the `?` of `Reading` is, and the
        // closure's `return` gives the `Break`'s `Option<f64>`; `Some` builds the enum
        let option = format!("t{}", ir.types().iter().position(|ty| ty.path == "std::option::Option<f64>").expect("`Option<f64>` is in the arena"));
        let branch = "\"std::option::Option<T>.std::traits::Try.branch::<T, std::option::Option<U>>::<f64, f64>\"(q)";
        let tested = "if matches!(branch, \"ControlFlow<f64, std::option::Option<f64>>\"::Continue)";
        let exits = format!("{{ (^7 as variant 0 .0 : f64) }} else {{ (return (^7 as variant 1 .0 : {option}) : f64) }} }}; (\"Option<f64>\"::Some((w + 1.0)) : {option})");
        assert!(bound("o").contains(&format!("let w = {{ let branch = {branch}; {tested} {exits}")), "{position}: {text}");
        assert!(bound("t").contains("\"Reading.std::traits::Try.branch::<f64, f64>\"(m)") && bound("t").contains("as variant 1 .0 : f64) : f64) } } + 0.25)"), "{position}: {text}");
        // the function returns its tail: every `return` is a closure's
        let tail = lines.iter().rev().find(|line| !line.trim().is_empty()).expect("the tail");
        assert!(tail.starts_with("  (((r(2.0) + r(0.25))") && !tail.contains("return"), "{position}: {text}");
    }
}
