//! The engine's table of a fused unit (design.md §8.5): `DigitalPlan::bind_fused` checks it against the unit's shape and
//! refuses one that does not fit, by name, and a host waiter on a plan that holds a unit is refused by name.

use piperine_device_fixtures::binding::PlanBinding;
use piperine_device_fixtures::fused::TwoSlotUnit;
use piperine_digital_solver::host_watch::{HostWatch, WatchCondition};
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::error::DigitalError;
use piperine_digital_solver::fused::FusedUnit;
use piperine_digital_solver::landing::TimePointRule;
use piperine_digital_solver::limits::DigitalLimits;
use piperine_digital_solver::net::DigitalNetSpec;
use piperine_digital_solver::plan::DigitalPlan;
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

/// The two-slot unit placed at `u`, its table changed by `change` before bind.
struct UnitPlacement;

impl UnitPlacement {
    /// The plan of the unit at `u` on the nets `clk` and `d`, with its table as `change` leaves it.
    fn bind(change: impl FnOnce(&mut FusedUnit, &[DigitalNetSpec])) -> Result<DigitalPlan, DigitalError> {
        let placed = vec![("u", TwoSlotUnit::handle(), vec![("clk", "clk"), ("d", "d")])];
        PlanBinding::bind_units(
            placed,
            TwoSlotUnit::members(),
            |nets| {
                let mut table = TwoSlotUnit::table(nets, "u");
                change(&mut table, nets);
                vec![(0, table)]
            },
            TickResolution::default(),
        )
    }

    /// The rule and the text of a bind refusal.
    fn refusal(result: Result<DigitalPlan, DigitalError>) -> (&'static str, String) {
        match result {
            Err(DigitalError::Bind { rule, what }) => (rule, what.join(" | ")),
            Err(other) => panic!("not a bind refusal: {other}"),
            Ok(_) => panic!("the table was accepted"),
        }
    }
}

#[test]
fn a_unit_table_that_does_not_fit_its_shape_is_refused() {
    // DP-25: the table of a unit names the unit's own state pins; one whose `registers` is a port's net, whose `trigger`
    // is a discrete net, or which has no member, does not describe the device it is placed with
    let port = UnitPlacement::refusal(UnitPlacement::bind(|table, nets| table.registers = Some(PlanBinding::net_in(nets, "clk"))));
    assert_eq!(port.0, "fused");
    assert!(port.1.starts_with("u:") && port.1.contains("`registers`") && port.1.contains("no private discrete pin"), "{}", port.1);
    let trigger = UnitPlacement::refusal(UnitPlacement::bind(|table, nets| table.trigger = Some(PlanBinding::net_in(nets, "u.derived"))));
    assert_eq!(trigger.0, "fused");
    assert!(trigger.1.contains("`trigger`") && trigger.1.contains("no private event pin"), "{}", trigger.1);
    let empty = UnitPlacement::refusal(UnitPlacement::bind(|table, _| table.members.clear()));
    assert!(empty.1.contains("no member"), "{}", empty.1);
    let bound = UnitPlacement::refusal(UnitPlacement::bind(|table, nets| table.slots[0].net = PlanBinding::net_in(nets, "d")));
    assert!(bound.1.contains("`d` is no member net"), "{}", bound.1);
    // a table that fits binds, and its member nets read as slices of its state
    let plan = UnitPlacement::bind(|_, _| {}).expect("the table fits");
    let unit = plan.fused_unit(0).expect("instance 0 is a unit");
    assert_eq!(unit.members, ["ff", "inv"]);
    let q = plan.slice(PlanBinding::net_named(&plan, "ff.q")).expect("ff.q is a slice");
    assert_eq!((q.state, q.offset, q.length, q.mask_bit), (PlanBinding::net_named(&plan, "u.registers"), 0, 1, Some(0)));
    assert!(plan.slice(PlanBinding::net_named(&plan, "clk")).is_none(), "a net a pin is bound to is no slice");
}

#[test]
fn a_unit_table_without_the_place_of_each_member_is_refused() {
    // a failed call of a unit is reported by where its member stands unfused: a table that places fewer members than
    // it names is refused before any call reads a place
    let short = UnitPlacement::refusal(UnitPlacement::bind(|table, _| {
        table.places.pop();
    }));
    assert_eq!(short.0, "fused");
    assert!(short.1.starts_with("u:") && short.1.contains("2 members and the places of 1"), "{}", short.1);
}

#[test]
fn a_slot_past_its_state_net_is_refused() {
    // DP-25: a slot's bytes lie inside its state net; one byte past `registers` (2 bytes) or `derived` (1 byte) is refused
    let past = UnitPlacement::refusal(UnitPlacement::bind(|table, _| table.slots[0].offset = 2));
    assert_eq!(past.0, "fused");
    assert!(past.1.contains("slot of `ff.q`") && past.1.contains("2..+1") && past.1.contains("past the 2 bytes of `u.registers`"), "{}", past.1);
    let derived = UnitPlacement::refusal(UnitPlacement::bind(|table, _| table.slots[1].offset = 1));
    assert!(derived.1.contains("slot of `inv.nq`") && derived.1.contains("past the 1 bytes of `u.derived`"), "{}", derived.1);
    let mask = UnitPlacement::refusal(UnitPlacement::bind(|table, _| table.slots[0].mask_bit = Some(8)));
    assert!(mask.1.contains("mask bit 8"), "{}", mask.1);
    // the slot at the last byte binds
    assert!(UnitPlacement::bind(|table, _| table.slots[0].offset = 1).is_ok());
}

#[test]
fn a_host_waiter_on_a_fused_plan_is_refused_by_name() {
    // design.md §8.5: a host waiter is an IRREVERSIBLE reaction of the host's, which a unit's passes do not stop for; the
    // instant after the wait is refused naming the waiter and the unit, and the same design without a waiter runs
    let mut engine = EngineDigital::new(UnitPlacement::bind(|_, _| {}).expect("binds"), DigitalLimits::default(), TimePointRule::default());
    engine.start().expect("start");
    let quiet = engine.run_instant(DigitalTick(0), &[], EngineHorizon::uniform(DigitalTick(10)), EngineMode::default());
    assert!(quiet.is_ok(), "{quiet:?}");
    let trigger = PlanBinding::net_named(engine.plan(), "u.trigger");
    engine.watch_host(vec![(0, HostWatch { place: (trigger, None), condition: WatchCondition::Change })], None);
    match engine.run_instant(DigitalTick(1), &[], EngineHorizon::uniform(DigitalTick(10)), EngineMode::default()) {
        Err(DigitalError::Bind { rule, what }) => {
            assert_eq!(rule, "wait");
            let text = what.join(" | ");
            assert!(text.contains("`u.trigger`") && text.contains("fused units u"), "{text}");
        }
        other => panic!("the waiter was not refused: {other:?}"),
    }
}
