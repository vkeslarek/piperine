//! `std::mcu` (§22.15): `GenericMcu`'s ports, its `firmware` param, its electrical params with their defaults and `where`
//! clauses, read through the POM and the elaboration of a design that places it over a module of `McuIo`.

use piperine_language::pom::{Design, Reflect};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// Designs that place `GenericMcu` over a stand-in firmware: a plain module of the signature `Fn(McuIo)`.
struct McuDesign;

impl McuDesign {
    /// The stand-in firmware and a top that places `GenericMcu` over it with `params` (`{ .. }` text, empty for the
    /// defaults).
    fn placed(params: &str) -> String {
        format!(
            "use std::mcu::{{GenericMcu, McuIo}};\n\
             module Firmware(io: McuIo) {{}}\n\
             module Top() {{\n\
             signal gpio: [Electrical; 16];\n\
             signal adc: [Electrical; 4];\n\
             signal dac: [Electrical; 2];\n\
             signal vdd: Electrical;\n\
             let mcu = GenericMcu(gpio, adc, dac, vdd, gnd) {{ firmware: Firmware{params} }};\n\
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
fn generic_mcu_has_the_ports_and_firmware_param() {
    let design = McuDesign::design(&McuDesign::placed(""));
    let module = design.std_crate().find("mcu::GenericMcu").and_then(|decl| decl.as_module()).expect("std::mcu declares the module `GenericMcu`");
    let ports: Vec<(String, String)> = module.ports().iter().map(|port| (port.name().unwrap_or_default().to_string(), port.value_type().text().to_string())).collect();
    let wanted = [("gpio", "[Electrical; 16]"), ("adc", "[Electrical; 4]"), ("dac", "[Electrical; 2]"), ("vdd", "Electrical"), ("vss", "Electrical")];
    assert_eq!(ports, wanted.map(|(name, carrier)| (name.to_string(), carrier.to_string())), "PIN-01: the ports in order");
    let firmware = module.param("firmware").expect("the param `firmware`");
    assert_eq!(firmware.value_type().text(), "F", "the firmware is the module bound to `F: Fn(McuIo)`");
    // the design places it, and the firmware instance is `core` inside it
    let ir = SourceElaboration::ir(&McuDesign::placed(""), "Top");
    let core = ir.instance_at("Top.mcu.core").expect("the firmware instance `Top.mcu.core`");
    assert!(core.body().name().contains("Firmware"), "{}", core.body().name());
}

#[test]
fn generic_mcu_params_and_where_clauses() {
    let design = McuDesign::design(&McuDesign::placed(""));
    let module = design.std_crate().find("mcu::GenericMcu").and_then(|decl| decl.as_module()).expect("std::mcu declares the module `GenericMcu`");
    let defaults: Vec<(String, String)> = module
        .params()
        .iter()
        .filter_map(|param| Some((param.name()?.to_string(), param.default()?.text().to_string())))
        .collect();
    let wanted = [
        ("ron", "25.0"),
        ("rpull", "45k"),
        ("vth", "1.65"),
        ("hyst", "0.33"),
        ("tr", "10n"),
        ("vref", "3.3"),
        ("adc_bits", "12"),
        ("dac_bits", "8"),
        ("rdac", "1k"),
        ("rleak", "1e12"),
    ];
    assert_eq!(defaults, wanted.map(|(name, value)| (name.to_string(), value.to_string())), "PIN-02 with A6: the params and their defaults");
    // the defaults elaborate; bits outside 1 to 16 and resistances that are not positive are refused by the `where` clauses
    assert_eq!(McuDesign::refused(&McuDesign::placed("")), Vec::<String>::new(), "the defaults hold");
    for refused in ["{ adc_bits: 0 }", "{ adc_bits: 17 }", "{ dac_bits: 0 }", "{ dac_bits: 17 }", "{ ron: 0.0 }", "{ rpull: -1.0 }", "{ rdac: 0.0 }", "{ rleak: 0.0 }"] {
        let source = McuDesign::placed("").replace("{ firmware: Firmware }", &format!("{{ firmware: Firmware, {} }}", refused.trim_matches(['{', '}', ' '])));
        let codes = McuDesign::refused(&source);
        assert_eq!(codes, ["E0317"], "{refused} is refused by its `where` clause, and by nothing else");
    }
    for accepted in ["adc_bits: 1", "adc_bits: 16", "dac_bits: 1", "dac_bits: 16", "ron: 1.0"] {
        let source = McuDesign::placed("").replace("{ firmware: Firmware }", &format!("{{ firmware: Firmware, {accepted} }}"));
        assert_eq!(McuDesign::refused(&source), Vec::<String>::new(), "{accepted} is accepted");
    }
}
