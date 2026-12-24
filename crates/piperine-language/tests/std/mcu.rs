//! `std::mcu` (§22.15): the generic chip `Mcu`, its ports, its `firmware` param, its electrical params with their defaults
//! and `where` clauses, and the pins of its package, read through the POM and the elaboration of a design that places it
//! over a module of `McuIo`.

use piperine_language::pom::{Design, Reflect};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// Designs that place `Mcu` over a stand-in firmware: a plain module of the signature `Fn(McuIo)`.
struct McuDesign;

impl McuDesign {
    /// The stand-in firmware and a top that places `Mcu` over it with `params` (`, name: value` text, empty for the
    /// defaults).
    fn placed(params: &str) -> String {
        format!(
            "use std::mcu::{{Mcu, McuIo, GenericPins}};\n\
             module Firmware(io: McuIo) {{}}\n\
             module Top() {{\n\
             signal pad: [Electrical; 16];\n\
             signal adc: [Electrical; 4];\n\
             signal dac: [Electrical; 2];\n\
             signal vdd: Electrical;\n\
             let mcu = Mcu(pad, adc, dac, vdd, vdd, gnd) {{ firmware: Firmware{params} }};\n\
             }}\n"
        )
    }

    /// The design of `source`, read and resolved, with no diagnostic.
    fn design(source: &str) -> Design {
        let design = SourceElaboration::design(source);
        assert_eq!(design.diagnostics(), &[], "the design reads");
        design
    }

    /// The codes of the elaboration of `Top` in `source`: the design's diagnostics, then the elaboration's.
    fn refused(source: &str) -> Vec<String> {
        match SourceElaboration::run(source, "Top") {
            Ok(_) => Vec::new(),
            Err(found) => SourceElaboration::codes(&found),
        }
    }
}

#[test]
fn mcu_has_the_ports_and_firmware_param() {
    let design = McuDesign::design(&McuDesign::placed(""));
    let module = design.std_crate().find("mcu::chip::Mcu").and_then(|decl| decl.as_module()).expect("std::mcu declares the module `Mcu`");
    let ports: Vec<(String, String)> = module.ports().iter().map(|port| (port.name().unwrap_or_default().to_string(), port.value_type().text().to_string())).collect();
    let wanted = [("pad", "[Electrical; N]"), ("adc", "[Electrical; A]"), ("dac", "[Electrical; D]"), ("reference", "Electrical"), ("vdd", "Electrical"), ("vss", "Electrical")];
    assert_eq!(ports, wanted.map(|(name, carrier)| (name.to_string(), carrier.to_string())), "the ports in order");
    let firmware = module.param("firmware").expect("the param `firmware`");
    assert_eq!(firmware.value_type().text(), "F", "the firmware is the module bound to `F: Fn(McuIo)`");
    // the design places it, and the firmware instance is `core` inside it
    let ir = SourceElaboration::ir(&McuDesign::placed(""), "Top");
    let core = ir.instance_at("Top.mcu.core").expect("the firmware instance `Top.mcu.core`");
    assert!(core.body().name().contains("Firmware"), "{}", core.body().name());
}

#[test]
fn mcu_params_and_where_clauses() {
    let design = McuDesign::design(&McuDesign::placed(""));
    let module = design.std_crate().find("mcu::chip::Mcu").and_then(|decl| decl.as_module()).expect("std::mcu declares the module `Mcu`");
    let defaults: Vec<(String, String)> = module
        .params()
        .iter()
        .filter_map(|param| Some((param.name()?.to_string(), param.default()?.text().to_string())))
        .collect();
    let wanted = [
        ("adc_bits", "12"),
        ("dac_bits", "8"),
        ("csample", "10p"),
        ("rsample", "500.0"),
        ("offset", "0.0"),
        ("gain", "1.0"),
        ("inl", "[0.0, 0.0, 0.0]"),
        ("noise", "0.0"),
        ("seed", "1"),
        ("rdac", "1k"),
        ("ron", "25.0"),
        ("rpull", "45k"),
        ("rleak", "1e12"),
        ("vil", "0.3"),
        ("vih", "0.7"),
        ("tr", "10n"),
        ("imax", "20m"),
        ("timax", "1u"),
        ("brown_out", "2.4"),
        ("hysteresis", "0.1"),
    ];
    assert_eq!(defaults, wanted.map(|(name, value)| (name.to_string(), value.to_string())), "the params and their defaults");
    // the defaults elaborate; bits outside 1 to 16, resistances, capacitances and times that are not positive and
    // thresholds that are not fractions in order are refused by the `where` clauses
    assert_eq!(McuDesign::refused(&McuDesign::placed("")), Vec::<String>::new(), "the defaults hold");
    for refused in [
        "adc_bits: 0",
        "adc_bits: 17",
        "dac_bits: 0",
        "dac_bits: 17",
        "csample: 0.0",
        "rsample: 0.0",
        "gain: 0.0",
        "noise: -1.0",
        "rdac: 0.0",
        "ron: 0.0",
        "rpull: -1.0",
        "rleak: 0.0",
        "vil: 0.0",
        "vih: 0.2",
        "vih: 1.0",
        "tr: 0.0",
        "imax: 0.0",
        "timax: 0.0",
        "hysteresis: -0.1",
    ] {
        let codes = McuDesign::refused(&McuDesign::placed(&format!(", {refused}")));
        assert_eq!(codes, ["E0317"], "{refused} is refused by its `where` clause, and by nothing else");
    }
    for accepted in ["adc_bits: 1", "adc_bits: 16", "dac_bits: 1", "dac_bits: 16", "ron: 1.0", "hysteresis: 0.0"] {
        assert_eq!(McuDesign::refused(&McuDesign::placed(&format!(", {accepted}"))), Vec::<String>::new(), "{accepted} is accepted");
    }
}

#[test]
fn the_fields_of_a_package_are_the_pins_of_its_description() {
    // `ChipDescription::GENERIC` has 64 pins named `GPIO0` to `GPIO63`, in order; the package's fields are those names in
    // lower case (this crate has no dependency on `piperine-embedded`, so the names are formed here)
    let design = McuDesign::design(&McuDesign::placed(""));
    let pins = design.std_crate().find("mcu::chip::GenericPins").and_then(|decl| decl.as_struct()).expect("std::mcu declares the struct `GenericPins`");
    let fields: Vec<String> = pins.fields().iter().filter_map(|field| field.name().map(str::to_string)).collect();
    let wanted: Vec<String> = (0..64).map(|pin| format!("gpio{pin}")).collect();
    assert_eq!(fields, wanted);
}
