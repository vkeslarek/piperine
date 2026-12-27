//! A tangent a `ddx` binds is left out of the functions that read its value alone: the block of `terms` of a level 2
//! MOSFET calls no tangent function, and the functions that read `gm`, `gds` and the junction conductances still do.

use std::sync::Arc;

use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_transpile::Transpiler;

/// The text of the printed source, read function by function.
struct PrintedFunctions(String);

impl PrintedFunctions {
    /// The printed source of one `Mos2`.
    fn of_a_mos2() -> PrintedFunctions {
        let text = "use std::spice::mosfet::Mos2;\nmodule Top() { signal d: Electrical; signal g: Electrical; let x = Mos2 {}(d, g, gnd, gnd); }";
        PrintedFunctions(Transpiler::new(Arc::new(SourceElaboration::ir(text, "Top"))).expect("checked").source().expect("source"))
    }

    /// The lines of every function whose name `wanted` takes, each from its signature to the brace that closes it.
    fn lines_of(&self, wanted: impl Fn(&str) -> bool) -> String {
        let mut taken = String::new();
        let mut closing: Option<String> = None;
        for line in self.0.lines() {
            let code = line.trim_start();
            if closing.is_none()
                && let Some(rest) = code.strip_prefix("fn ")
                && wanted(rest.split(['(', '<']).next().unwrap_or(""))
            {
                closing = Some(format!("{}}}", &line[..line.len() - code.len()]));
            }
            if let Some(end) = &closing {
                taken.push_str(line);
                taken.push('\n');
                if line == end {
                    closing = None;
                }
            }
        }
        taken
    }
}

#[test]
fn the_terms_block_calls_no_tangent_function_and_the_readers_of_the_tangents_do() {
    let printed = PrintedFunctions::of_a_mos2();
    let block = printed.lines_of(|name| name.starts_with("terms_block"));
    assert!(block.contains("fn terms_block"), "no terms block in the source");
    let called: Vec<&str> = block.lines().filter(|line| line.contains("_stangent")).collect();
    assert_eq!(called, Vec::<&str>::new(), "the terms block calls a tangent function");
    let others = printed.lines_of(|name| !name.starts_with("terms_block") && !name.ends_with("_stangent"));
    assert!(others.contains("_stangent"), "no other function calls a tangent function");
}
