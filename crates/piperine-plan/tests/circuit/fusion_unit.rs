//! A fused domain as one device shape (design.md §8.2): the shape freezes under the ABI's validator, holds the
//! function `evaluate` of the definitions, the event function `events` (a function that reads a change writes only
//! firings, ABI §7.3) and one reaction `react` on `trigger`, commits `registers` through statement 0, `fault` through
//! 1, then each member statement that commits an output, then each `emit` through a `RECORD` port bound to its member's stream; a domain with
//! no member reaction has no reaction.

use piperine_abi::raw::{RawShape, aspect, discrete_pin_flag, linkage_kind};
use piperine_abi::validate::Validator;
use piperine_plan::{FusedUnitPlan, FusionPlan, UnitPinBinding};

use crate::fusion_source::{CLOCK, DpwmSource, FusionSource, MIX};

/// The units of this module's designs.
struct Units;

impl Units {
    /// The plan of `design` and the unit of its only domain.
    fn only(design: &FusionSource) -> (FusionPlan, FusedUnitPlan) {
        let plan = FusionPlan::of(&design.ir, &design.plans);
        assert_eq!(plan.domains.len(), 1, "{}", plan.report(&design.ir).text());
        let unit = plan.unit(&design.ir, &design.plans, 0).unwrap_or_else(|e| panic!("the unit: {e}"));
        (plan, unit)
    }

    /// The index of the discrete pin named `name`.
    fn discrete(shape: &RawShape<'_>, name: &str) -> u32 {
        shape.discrete_pins.iter().position(|pin| pin.name.as_str() == name).unwrap_or_else(|| panic!("no pin {name}")) as u32
    }

    /// A monitor that emits on each edge besides the DPWM's.
    fn dpwm() -> FusionSource {
        FusionSource::of(&DpwmSource::design(), "Top")
    }
}

#[test]
fn the_shape_of_a_unit_is_valid() {
    let design = Units::dpwm();
    let (plan, unit) = Units::only(&design);
    let shape = unit.shape.raw();
    assert_eq!(Validator::check(shape), Ok(()));
    // the fixed order: the state, then one port per input, output and record, then `fault`, the globals, `pass_limit`
    let names: Vec<&str> = shape.discrete_pins.iter().map(|pin| pin.name.as_str()).collect();
    let domain = &plan.domains[0];
    let mut expected: Vec<String> = vec!["registers".to_string()];
    if domain.state.derived_pin_size > 0 {
        expected.push("derived".to_string());
    }
    expected.extend(domain.boundary.inputs.iter().map(|i| i.name.clone()));
    expected.extend(domain.boundary.outputs.iter().map(|o| o.name.clone()));
    expected.extend(domain.sites.sites.iter().map(|s| s.record_pin.clone()));
    expected.push("fault".to_string());
    assert_eq!(&names[..expected.len()], expected.iter().map(String::as_str).collect::<Vec<_>>().as_slice());
    assert_eq!(names.last(), Some(&FusedUnitPlan::PASS_LIMIT));
    // every port is bound, in port order
    let ports: Vec<u32> = shape.discrete_pins.iter().filter(|pin| pin.linkage.linkage_kind == linkage_kind::PORT).map(|pin| pin.linkage.port_position).collect();
    assert_eq!(ports, (0..unit.ports.len() as u32).collect::<Vec<_>>());
    // `registers` starts with the members' initial values
    let registers = shape.discrete_pins.get(Units::discrete(shape, "registers") as usize).expect("registers");
    assert_eq!(registers.initial_value.as_slice(), domain.state.initial_registers().as_slice());
    assert_eq!(registers.layout.size, domain.state.registers_size);
}

#[test]
fn a_unit_has_its_definitions_its_event_heads_and_one_reaction() {
    let design = Units::dpwm();
    let (plan, unit) = Units::only(&design);
    let shape = unit.shape.raw();
    assert!(plan.domains[0].state.derived_pin_size > 0, "the DPWM has definitions");
    let functions: Vec<&str> = shape.functions.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(functions, [FusedUnitPlan::EVALUATE, FusedUnitPlan::EVENTS]);
    let reactions: Vec<&str> = shape.reactions.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(reactions, [FusedUnitPlan::REACT]);
    let trigger = shape.event_pins.iter().position(|pin| pin.name.as_str() == "trigger").expect("the event pin `trigger`") as u32;
    assert_eq!(shape.event_pins.len(), 1);
    assert_eq!(shape.reactions.iter().next().map(|r| r.triggering_events.iter().copied().collect::<Vec<_>>()), Some(vec![trigger]));
    let (registers, derived) = (Units::discrete(shape, "registers"), Units::discrete(shape, "derived"));
    let mut functions = shape.functions.iter();
    let (evaluate, events) = (functions.next().expect("evaluate"), functions.next().expect("events"));
    // `evaluate` writes `derived`, reads `registers`' value and no change at all
    assert!(evaluate.writes.iter().any(|w| w.aspect == aspect::DISCRETE_PIN_VALUE && w.index == derived));
    assert!(evaluate.reads.iter().any(|r| r.aspect == aspect::DISCRETE_PIN_VALUE && r.index == registers));
    assert!(evaluate.reads.iter().all(|r| r.aspect != aspect::DISCRETE_PIN_CHANGED && r.aspect != aspect::EVENT_PIN_FIRED));
    // `events` reads the three aspects of both state pins and writes only the firing of `trigger`
    let writes: Vec<(u32, u32)> = events.writes.iter().map(|w| (w.aspect, w.index)).collect();
    assert_eq!(writes, [(aspect::EVENT_PIN_FIRED, trigger)]);
    for pin in [registers, derived] {
        let read: Vec<u32> = events.reads.iter().filter(|r| r.index == pin && r.aspect != aspect::EVENT_PIN_FIRED).map(|r| r.aspect).collect();
        assert_eq!(read, [aspect::DISCRETE_PIN_VALUE, aspect::DISCRETE_PIN_PREVIOUS, aspect::DISCRETE_PIN_CHANGED]);
    }
    // `pass_limit` is the unit's one parameter
    let parameters: Vec<&str> = shape.discrete_pins.iter().filter(|pin| pin.linkage.linkage_kind == linkage_kind::PARAMETER).map(|pin| pin.name.as_str()).collect();
    assert_eq!(parameters, [FusedUnitPlan::PASS_LIMIT]);
    // the `derived` pin holds the definition slots, not the scratch of the event heads
    let held = shape.discrete_pins.get(derived as usize).expect("derived");
    assert_eq!(held.layout.size, plan.domains[0].state.derived_pin_size);
}

#[test]
fn statement_zero_is_the_registers_and_each_emit_a_record_pin() {
    let design = Units::dpwm();
    let (plan, unit) = Units::only(&design);
    let shape = unit.shape.raw();
    let domain = &plan.domains[0];
    let react = shape.reactions.iter().next().expect("react");
    let sites: Vec<(u32, u32, u32)> = react.commit_sites.iter().map(|site| (site.target.index, site.offset, site.length)).collect();
    let registers = Units::discrete(shape, "registers");
    let fault = Units::discrete(shape, "fault");
    assert_eq!(sites[0], (registers, 0, domain.state.registers_size), "statement 0 commits the whole `registers` pin");
    assert_eq!(sites[1], (fault, 0, 4), "statement 1 commits `fault`");
    assert_ne!(shape.discrete_pins.get(fault as usize).expect("fault").flags & discrete_pin_flag::UNTRACKED, 0, "`fault` is QUIET");
    assert!(!domain.sites.sites.is_empty(), "the DPWM's monitor emits");
    for site in &domain.sites.sites {
        let (pin, _, length) = sites[site.statement as usize];
        let held = shape.discrete_pins.get(pin as usize).expect("the record pin");
        assert_eq!(held.name.as_str(), site.record_pin, "statement {} commits the record of {}", site.statement, site.path);
        assert_ne!(held.flags & discrete_pin_flag::RECORD_STREAM, 0);
        assert_eq!(length, held.layout.size);
        let port = held.linkage.port_position as usize;
        assert!(matches!(unit.ports[port], UnitPinBinding::Record { instance, .. } if instance == site.member), "the port is bound to the member's stream");
    }
    assert_eq!(sites.len() as u32, domain.sites.sites.last().map_or(2, |s| s.statement + 1));
}

#[test]
fn a_combinational_domain_has_no_reaction() {
    let source = format!(
        "{CLOCK}{MIX}module Late(in clk: Bit, out q: Bit<u32> = 0) {{}}\ndigital for Late {{\n    on clk.rise() {{\n        q <- q + 1 after 1n;\n    }}\n}}\n\
         module Top() {{\n    signal clk: Bit;\n    signal m: Bit<u32>;\n    signal c1: Bit<u32>;\n    signal c2: Bit<u32>;\n    let osc = Osc(clk);\n    let late = Late(clk, m);\n    let m1 = Mix(m, c1);\n    let m2 = Mix(c1, c2);\n}}\n"
    );
    let design = FusionSource::of(&source, "Top");
    let (plan, unit) = Units::only(&design);
    assert_eq!(design.member_paths(&[plan.domains[0].domain.clone()]), [vec!["Top.m1", "Top.m2"]]);
    let shape = unit.shape.raw();
    assert_eq!(shape.reactions.len(), 0);
    assert_eq!(shape.functions.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), [FusedUnitPlan::EVALUATE]);
    assert_eq!(shape.event_pins.len(), 0, "no `trigger`");
    let names: Vec<&str> = shape.discrete_pins.iter().map(|pin| pin.name.as_str()).collect();
    assert!(!names.contains(&"registers") && !names.contains(&"fault") && !names.contains(&FusedUnitPlan::PASS_LIMIT), "{names:?}");
    assert_eq!(Validator::check(shape), Ok(()));
}
