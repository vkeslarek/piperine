//! Whether a carrier of a body is a `PORT` pin, answered from the design's table of carrier uses, against the scan of
//! the children, the reaches of every body and the drives that answered it before: a carrier port bound by a child, a
//! carrier a parent reads as `inst.name`, an array signal one of whose elements a definition writes, and a signal none
//! of them meets. The table is built in one pass over the bodies, however many questions are asked.

use piperine_ir::{Body, CarrierRole, Ir, ReachedItem};
use piperine_ir_fixtures::circuits::HandCircuits;
use piperine_ir_fixtures::devices::Devices;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_plan::BodyPlan;

/// The design that meets carriers in each of the ways a `signal` becomes a port.
const MEETING_DESIGN: &str = "\
module Inv(in a: Bit, out y: Bit) {
    pub signal inner: Bit;
    inner = !a;
    y = inner;
}
module Top(in a: Bit, out y: Bit, out z: Bit, out w: Bit) {
    signal s: Bit;
    signal lone: Bit;
    signal xs: [Bit; 2];
    let first = Inv(a, s);
    let second = Inv(s, y);
    xs[0] = a;
    xs[1] = s;
    lone = !a;
    z = first.inner;
    w = lone;
}
";

/// The designs and the scan the table is held to.
struct CarrierScan;

impl CarrierScan {
    /// The hand-built designs and the elaborated one.
    fn designs() -> Vec<Ir> {
        vec![HandCircuits::divider(), HandCircuits::rc_lowpass(), Devices::design_of_every_device(), CarrierScan::meeting_design()]
    }

    /// The design of `MEETING_DESIGN`, elaborated.
    fn meeting_design() -> Ir {
        SourceElaboration::ir(MEETING_DESIGN, "Top")
    }

    /// Whether carrier `c` of `body` is a port, by the scan the plan made before the table: its role, then each child's
    /// bound carriers, each body's reaches into a child of this body, and the body's drives.
    fn scanned_port(ir: &Ir, body: Body<'_>, c: u32) -> bool {
        match body.carriers()[c as usize].role {
            CarrierRole::In | CarrierRole::Out | CarrierRole::Reached | CarrierRole::Resolved { .. } => true,
            CarrierRole::Signal | CarrierRole::Internal => {
                let bound = (0..body.children().len()).any(|k| body.child_carriers(k).contains(&Some(c)));
                let reached = ir.bodies().any(|parent| {
                    parent.reaches().iter().any(|r| matches!(r.item, ReachedItem::Carrier { child_carrier, .. } if child_carrier == c) && parent.children().get(r.child as usize).is_some_and(|child| child.body == body.id()))
                });
                let element = body.drives().iter().any(|drive| drive.carrier == c && drive.element.is_some() && drive.after.is_none());
                bound || reached || element
            }
        }
    }

    /// Whether the carrier named `name` of the body named `body` of `ir` is a port, as the plan answers it.
    fn port(ir: &Ir, body: &str, name: &str) -> bool {
        let body = ir.bodies().find(|b| b.name() == body).unwrap_or_else(|| panic!("a body `{body}`"));
        let c = body.carriers().iter().position(|carrier| carrier.name == name).unwrap_or_else(|| panic!("a carrier `{name}`"));
        BodyPlan::carrier_is_port(body, c as u32)
    }
}

#[test]
fn the_ports_and_pins_of_a_body_are_what_the_scan_answers() {
    for ir in CarrierScan::designs() {
        for body in ir.bodies() {
            for c in 0..body.carriers().len() as u32 {
                assert_eq!(BodyPlan::carrier_is_port(body, c), CarrierScan::scanned_port(&ir, body, c), "carrier {c} of `{}`", body.name());
            }
        }
    }
    let ir = CarrierScan::meeting_design();
    assert!(CarrierScan::port(&ir, "Top", "s"), "a signal a child's port is bound to is a port");
    assert!(CarrierScan::port(&ir, "Inv", "inner"), "a signal a parent reads as `first.inner` is a port");
    assert!(CarrierScan::port(&ir, "Top", "xs"), "an array signal one of whose elements a definition writes is a port");
    assert!(!CarrierScan::port(&ir, "Top", "lone"), "a signal nothing else meets is private");
}

#[test]
fn a_reached_body_is_answered_from_one_pass_over_the_bodies() {
    let ir = CarrierScan::meeting_design();
    assert_eq!(ir.carrier_use_passes(), 0, "nothing is built before the first question");
    let mut answers = 0;
    for _ in 0..3 {
        for body in ir.bodies() {
            for c in 0..body.carriers().len() as u32 {
                answers += usize::from(body.is_reached(c)) + usize::from(body.is_bound_by_child(c)) + usize::from(body.is_element_driven(c));
            }
        }
    }
    assert!(answers > 0, "the design meets carriers");
    assert_eq!(ir.carrier_use_passes(), 1, "every question after the first reads the table");
}
