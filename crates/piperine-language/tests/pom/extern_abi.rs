//! Scope: the ABI string of an extern module (Part III §8.5.8, `mcu-cosim` T2): the set is `"osdi"` and `"cosim"`, with
//! `"intrinsic"` in `std` only; any other string is `E0371` at the string.

use piperine_language_fixtures::pom::PomSource;
use piperine_language_fixtures::prelude_design::PreludeDesign;

#[test]
fn unknown_abi_string_is_e0371() {
    let src = "\
extern \"verilog\" module Foreign(in a: Bit<u8>) { }
extern \"cosim\" module Core(in a: Bit<u8>, out b: Bit<u8>) { cost: f64 = 1.0; }
extern \"osdi\" module Diode(p: Electrical, n: Electrical) { is: f64 = 1e-14; }
extern \"Cosim\" module Spelled(out b: Bit<u8>) { }
";
    let design = PreludeDesign::with_prelude(src);
    let found = PreludeDesign::with_code(&design, "E0371");
    let at: Vec<&str> = found.iter().map(|d| PreludeDesign::primary_text(&design, d)).collect();
    assert_eq!(at, ["\"verilog\"", "\"Cosim\""], "one E0371 at each string outside the set, and none for \"osdi\" or \"cosim\"");
    let first = &found[0].diagnostic;
    assert_eq!(first.span().range(), src.find("\"verilog\"").map(|start| start..start + "\"verilog\"".len()).expect("the source writes it"), "the span is the string");
    assert!(first.message.contains("\"osdi\"") && first.message.contains("\"cosim\""), "the message names the closed set: {}", first.message);
    assert_eq!(PomSource::codes(&design).iter().filter(|code| code.as_str() != "E0371").count(), 0, "nothing else is reported: {:?}", design.diagnostics());
}

#[test]
fn known_abi_strings_and_std_intrinsics_raise_no_e0371() {
    let design = PreludeDesign::with_prelude("extern \"cosim\" module Core(out b: Bit<u8>) { }\nextern \"osdi\" module Diode(p: Electrical) { }\n");
    assert!(PreludeDesign::with_code(&design, "E0371").is_empty(), "the embedded std, with its `extern \"intrinsic\"` modules, and the two ABIs raise none: {:?}", design.diagnostics());
}
