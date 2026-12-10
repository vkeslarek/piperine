//! The name index and the layout per net of a bound plan: a host write finds its net and layout by index.

use piperine_abi::layout::BIT;
use piperine_device_fixtures::binding::PlanBinding;
use piperine_device_fixtures::digital::Inverter;
use piperine_digital_solver::net::DigitalNetId;
use piperine_digital_solver::tick::TickResolution;

#[test]
fn a_host_write_finds_its_net_and_layout_without_a_scan() {
    let devices = vec![("inv", Inverter::handle(), vec![("a", "q"), ("y", "dn")])];
    let plan = PlanBinding::bind_by_name(devices, TickResolution::default()).expect("the plan binds");
    for (at, net) in plan.nets.iter().enumerate() {
        let id = DigitalNetId(at as u32);
        assert_eq!(plan.net_by_name(&net.name), Some(id), "`{}` is found by name", net.name);
        let scanned = plan.nets.iter().position(|other| other.name == net.name);
        assert_eq!(scanned, Some(at), "the index agrees with a scan");
    }
    assert_eq!(plan.net_by_name("no such net"), None);
    let layout = plan.net_layout(plan.net_by_name("q").expect("q is a net")).expect("a pin reads q");
    assert_eq!((layout.size, layout.align), (BIT.size, BIT.align), "q has the layout of a bit");
    assert!(plan.net_layout(DigitalNetId(u32::MAX)).is_none(), "an id past the nets has no layout");
}
