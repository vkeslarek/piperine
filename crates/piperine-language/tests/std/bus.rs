//! `std::bus` (§22.16): the ports and params of each far end and monitor, read through the POM, and what their `where`
//! clauses refuse through the elaboration of a design that places them.

use piperine_language::pom::{Design, Reflect};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// A module of `std::bus` as a design that names it reads it.
struct BusModule;

impl BusModule {
    /// The design that takes `name` from `std::bus`, with no diagnostic.
    fn design(name: &str) -> Design {
        let design = SourceElaboration::design(&format!("use std::bus::{name};\nmodule Top() {{}}\n"));
        assert_eq!(design.diagnostics(), &[], "the design reads");
        design
    }

    /// The ports of `std::bus::<file>::<name>`: each name and type, in order.
    fn ports(file: &str, name: &str) -> Vec<(String, String)> {
        let design = BusModule::design(name);
        let module = design.std_crate().find(&format!("bus::{file}::{name}")).and_then(|decl| decl.as_module()).expect("std::bus declares it");
        module.ports().iter().map(|port| (port.name().unwrap_or_default().to_string(), port.value_type().text().to_string())).collect()
    }

    /// The params of `std::bus::<file>::<name>` that have a default: each name and default, in order.
    fn params(file: &str, name: &str) -> Vec<(String, String)> {
        let design = BusModule::design(name);
        let module = design.std_crate().find(&format!("bus::{file}::{name}")).and_then(|decl| decl.as_module()).expect("std::bus declares it");
        module.params().iter().filter_map(|param| Some((param.name()?.to_string(), param.default()?.text().to_string()))).collect()
    }

    /// The codes of the elaboration of `source`: none when it elaborates.
    fn refused(source: &str) -> Vec<String> {
        match SourceElaboration::run(source, "Top") {
            Ok(_) => Vec::new(),
            Err(found) => SourceElaboration::codes(&found),
        }
    }

    /// The pairs of `list` as owned strings.
    fn owned(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect()
    }
}

/// A design that places the I2C target with `params`.
struct I2cDesign;

impl I2cDesign {
    /// The design.
    fn placed(params: &str) -> String {
        format!(
            "use std::bus::I2cTarget;\n\
             module Top() {{\n\
             signal sda: Electrical;\n\
             signal scl: Electrical;\n\
             signal vdd: Electrical;\n\
             signal ready: Bit = true;\n\
             signal reply: [Bit<u8>; 1] = [0x5A];\n\
             signal received: Bit<u8>;\n\
             signal written: Bit<u32>;\n\
             let target = I2cTarget(sda, scl, vdd, gnd, ready, reply, received, written) {params};\n\
             }}\n"
        )
    }
}

#[test]
fn the_line_ends_and_the_i2c_target_have_their_ports_and_params() {
    let wanted = [("low", "Bit"), ("line", "Electrical"), ("vss", "Electrical")];
    assert_eq!(BusModule::ports("line", "OpenDrain"), BusModule::owned(&wanted));
    assert_eq!(BusModule::params("line", "OpenDrain"), BusModule::owned(&[("ron", "40.0"), ("roff", "1e12"), ("tf", "10n")]));
    let wanted = [("line", "Electrical"), ("vdd", "Electrical"), ("vss", "Electrical"), ("high", "Bit")];
    assert_eq!(BusModule::ports("line", "LineReceiver"), BusModule::owned(&wanted));
    assert_eq!(BusModule::params("line", "LineReceiver"), BusModule::owned(&[("vil", "0.3"), ("vih", "0.7")]));
    let wanted = [
        ("sda", "Electrical"),
        ("scl", "Electrical"),
        ("vdd", "Electrical"),
        ("vss", "Electrical"),
        ("ready", "Bit"),
        ("reply", "[Bit<u8>; N]"),
        ("received", "Bit<u8>"),
        ("written", "Bit<u32>"),
    ];
    assert_eq!(BusModule::ports("i2c", "I2cTarget"), BusModule::owned(&wanted));
    let wanted = [("address", "0x44"), ("ten_bit", "false"), ("ron", "40.0"), ("stretch", "0.0")];
    assert_eq!(BusModule::params("i2c", "I2cTarget"), BusModule::owned(&wanted));
    for accepted in ["{ address: 0x3FF, ten_bit: true }", "{ stretch: 30u }"] {
        assert_eq!(BusModule::refused(&I2cDesign::placed(accepted)), Vec::<String>::new(), "{accepted}");
    }
    for refused in ["{ address: 0x400 }", "{ ron: 0.0 }", "{ stretch: -1.0 }"] {
        assert_eq!(BusModule::refused(&I2cDesign::placed(refused)), ["E0317"], "{refused}");
    }
}

#[test]
fn the_spi_target_and_the_ends_of_a_serial_line_have_their_ports_and_params() {
    let wanted = [
        ("sck", "Electrical"),
        ("mosi", "Electrical"),
        ("miso", "Electrical"),
        ("select", "Electrical"),
        ("vdd", "Electrical"),
        ("vss", "Electrical"),
        ("reply", "Bit<u8>"),
        ("received", "Bit<u8>"),
        ("count", "Bit<u32>"),
    ];
    assert_eq!(BusModule::ports("spi", "SpiTarget"), BusModule::owned(&wanted));
    assert_eq!(BusModule::params("spi", "SpiTarget"), BusModule::owned(&[("mode", "0"), ("rout", "40.0"), ("tr", "5n")]));
    let wanted = [("line_high", "Bit"), ("byte", "Bit<u8>"), ("framed", "Bit"), ("parity_ok", "Bit"), ("count", "Bit<u32>")];
    assert_eq!(BusModule::ports("uart", "UartReceiver"), BusModule::owned(&wanted));
    assert_eq!(BusModule::params("uart", "UartReceiver"), BusModule::owned(&[("baud", "115200.0"), ("data_bits", "8"), ("parity", "0")]));
    let wanted = [
        ("tx", "Electrical"),
        ("rx", "Electrical"),
        ("vdd", "Electrical"),
        ("vss", "Electrical"),
        ("host_tx", "Bit<u8>"),
        ("host_count", "Bit<u32>"),
        ("received", "Bit<u8>"),
        ("count", "Bit<u32>"),
    ];
    assert_eq!(BusModule::ports("uart", "UartEnd"), BusModule::owned(&wanted));
    let wanted = [("baud", "115200.0"), ("data_bits", "8"), ("parity", "0"), ("stop_bits", "1")];
    assert_eq!(BusModule::params("uart", "UartEnd"), BusModule::owned(&wanted));
}

#[test]
fn each_monitor_has_its_ports_and_params() {
    let wanted = [("sda", "Electrical"), ("scl", "Electrical"), ("vdd", "Electrical"), ("vss", "Electrical")];
    assert_eq!(BusModule::ports("monitor", "I2cMonitor"), BusModule::owned(&wanted));
    let wanted = [("sck", "Electrical"), ("mosi", "Electrical"), ("miso", "Electrical"), ("select", "Electrical"), ("vdd", "Electrical"), ("vss", "Electrical")];
    assert_eq!(BusModule::ports("monitor", "SpiMonitor"), BusModule::owned(&wanted));
    assert_eq!(BusModule::params("monitor", "SpiMonitor"), BusModule::owned(&[("mode", "0")]));
    let wanted = [("line", "Electrical"), ("vdd", "Electrical"), ("vss", "Electrical")];
    assert_eq!(BusModule::ports("monitor", "UartMonitor"), BusModule::owned(&wanted));
    assert_eq!(BusModule::params("monitor", "UartMonitor"), BusModule::owned(&[("baud", "115200.0"), ("data_bits", "8"), ("parity", "0")]));
}

#[test]
fn the_can_transceiver_has_its_ports_and_params() {
    let wanted = [("txd", "Bit"), ("rxd", "Bit"), ("can_high", "Electrical"), ("can_low", "Electrical"), ("vdd", "Electrical"), ("vss", "Electrical")];
    assert_eq!(BusModule::ports("can", "CanTransceiver"), BusModule::owned(&wanted));
    let wanted = [("rdominant", "30.0"), ("roff", "1e9"), ("threshold", "0.7"), ("hysteresis", "0.2"), ("tr", "20n")];
    assert_eq!(BusModule::params("can", "CanTransceiver"), BusModule::owned(&wanted));
}
