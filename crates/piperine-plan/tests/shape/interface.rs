//! The interface shape of an external body (Part III §8.5.11): a `PARAMETER` pin per listed param, then one `PORT` discrete
//! pin per carrier in port order, a bundle port standing for its leaves in field order, each with the layout, element count
//! and initial value of its type, and no function or reaction; the direction of each port is kept beside the shape.

use piperine_abi::raw::{RawShape, linkage_kind};
use piperine_ir::Ir;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_plan::{BodyPlan, InterfaceDirection, InterfacePort};

/// The design that places a firmware core over the bundle `McuIo`, at an absolute link (the source has no directory).
const MCU_DESIGN: &str = "\
struct McuIo {
    out drive: [Bit<u8>; 16] = [2; 16],
    out pull: [Bit<u8>; 16] = [0; 16],
    in level: [Bit<u8>; 16] = [0; 16],
    out adc_request: [Bit<u32>; 4] = [0; 4],
    in adc_reply: [Bit<u32>; 4] = [0; 4],
    in adc_code: [Bit<u32>; 4] = [0; 4],
    out dac_code: [Bit<u32>; 2] = [0; 2],
    in adc_bits: Bit<u8> = 12,
    in dac_bits: Bit<u8> = 8,
}
#[link(\"/opt/firmware/libblink.so\")]
extern \"cosim\" module Blink(io: McuIo) { period: f64 = 0.5; ticks: u32 = 3; }
module Top() { signal io: McuIo; let core = Blink(io); }
";

/// The interface of the body `Blink` of `MCU_DESIGN`.
struct McuInterface;

impl McuInterface {
    /// The elaborated design.
    fn design() -> Ir {
        SourceElaboration::ir(MCU_DESIGN, "Top")
    }

    /// The interface plan of `Blink`.
    fn plan(ir: &Ir) -> BodyPlan {
        let body = ir.bodies().find(|body| body.name() == "Blink").expect("the body of `Blink`");
        BodyPlan::interface(body).expect("the interface of an external body plans")
    }

    /// `(name, linkage kind, port position, size, alignment, element count, initial value)` of each discrete pin of `shape`.
    fn pins(shape: &RawShape<'_>) -> Vec<(String, u32, u32, u32, u32, u64, Vec<u8>)> {
        shape
            .discrete_pins
            .iter()
            .map(|pin| (pin.name.as_str().to_string(), pin.linkage.linkage_kind, pin.linkage.port_position, pin.layout.size, pin.layout.align, pin.element_count, pin.initial_value.as_slice().to_vec()))
            .collect()
    }
}

#[test]
fn mcu_io_interface_shape() {
    let ir = McuInterface::design();
    let plan = McuInterface::plan(&ir);
    let shape = plan.shape();
    let (port, parameter) = (linkage_kind::PORT, linkage_kind::PARAMETER);
    let half: f64 = 0.5;
    // an array's repeat form holds one element (ABI §4.2); an `in` port holds no initial value: the net's is its writer's
    assert_eq!(
        McuInterface::pins(shape),
        vec![
            ("period".to_string(), parameter, 0, 8, 8, 0, half.to_le_bytes().to_vec()),
            ("ticks".to_string(), parameter, 0, 4, 4, 0, 3u32.to_le_bytes().to_vec()),
            ("io.drive".to_string(), port, 0, 1, 1, 16, vec![2]),
            ("io.pull".to_string(), port, 1, 1, 1, 16, vec![0]),
            ("io.level".to_string(), port, 2, 1, 1, 16, vec![]),
            ("io.adc_request".to_string(), port, 3, 4, 4, 4, vec![0; 4]),
            ("io.adc_reply".to_string(), port, 4, 4, 4, 4, vec![]),
            ("io.adc_code".to_string(), port, 5, 4, 4, 4, vec![]),
            ("io.dac_code".to_string(), port, 6, 4, 4, 2, vec![0; 4]),
            ("io.adc_bits".to_string(), port, 7, 1, 1, 0, vec![]),
            ("io.dac_bits".to_string(), port, 8, 1, 1, 0, vec![]),
        ],
        "the params, then one port per leaf of the bundle in field order, each with its layout, element count and initial value"
    );
    assert!(shape.continuous_pins.is_empty() && shape.event_pins.is_empty(), "no continuous or event pin");
    assert!(shape.functions.is_empty() && shape.reactions.is_empty() && plan.functions().is_empty() && plan.reactions().is_empty(), "no function and no reaction");
    let (input, output) = (InterfaceDirection::In, InterfaceDirection::Out);
    let directions = [output, output, input, output, input, input, output, input, input];
    let expected: Vec<InterfacePort> = directions.iter().enumerate().map(|(position, direction)| InterfacePort { position: position as u32, direction: *direction }).collect();
    assert_eq!(plan.interface_ports(), expected.as_slice(), "the direction of each port, by its position");
    // a generated body has no interface, and its plan lists no interface port
    let top = ir.bodies().find(|body| body.name() == "Top").expect("the body of `Top`");
    let refused = BodyPlan::interface(top).expect_err("only an external body has an interface");
    assert!(refused.to_string().contains("only an external body has an interface shape"), "{refused}");
    assert!(BodyPlan::build(top).expect("the top plans").interface_ports().is_empty(), "a generated body's plan lists no interface port");
}

