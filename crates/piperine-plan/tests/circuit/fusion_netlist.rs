//! The netlist places a fused domain as one device (design.md §8.5): with `FusionChoice::Units` each domain whose
//! unit the supplier has is one device, bound under the ABI with the unit's shape, and its members are not placed; an
//! instance the fusion plan leaves out (a device of no MSL body, an oscillator's timer) is placed as its own device;
//! a domain with no module is placed as its members; `FusionChoice::Members` is the circuit of today. The unit's
//! `pass_limit` is the session's microstep bound, and each domain's unit is asked in the mode the request gives it.

use piperine_abi::raw::RawDeviceType;
use piperine_abi::validate::Validator;
use piperine_ir::BodyId;
use piperine_plan::{FusedUnitPlan, FusionChoice, FusionMode, FusionModeRequest, FusionPlan, Modules, PlanNetlist};
use piperine_solver::prelude::CircuitInstance;

use crate::fusion_order::ShapeOnly;
use crate::fusion_source::{DpwmSource, FusionSource};

/// A supplier of shape-only modules: one per planned body and one per unit of the design's fusion plan, the unit of
/// a domain in `withheld` left without a module.
struct ShapeOnlyUnits {
    bodies: Vec<Option<&'static RawDeviceType>>,
    plan: FusionPlan,
    units: Vec<FusedUnitPlan>,
    modules: Vec<Option<&'static RawDeviceType>>,
    /// Each unit asked of the supplier, as `(domain, mode)`, in the order asked.
    asked: std::cell::RefCell<Vec<(usize, FusionMode)>>,
}

impl ShapeOnlyUnits {
    /// The supplier of `design`, the units of the domains in `withheld` left without a module.
    fn of(design: &FusionSource, withheld: &[usize]) -> ShapeOnlyUnits {
        let bodies = design.plans.iter().enumerate().map(|(index, plan)| plan.as_ref().map(|plan| ShapeOnlyUnits::module(design.ir.body(BodyId(index as u32)).name(), plan.shared_shape()))).collect();
        let plan = FusionPlan::of(&design.ir, &design.plans);
        let units: Vec<FusedUnitPlan> = (0..plan.domains.len()).map(|domain| plan.unit(&design.ir, &design.plans, domain).unwrap_or_else(|e| panic!("unit {domain}: {e}"))).collect();
        let modules = units.iter().enumerate().map(|(domain, unit)| (!withheld.contains(&domain)).then(|| ShapeOnlyUnits::module(&format!("fused:{domain}"), &unit.shape))).collect();
        ShapeOnlyUnits { bodies, plan, units, modules, asked: std::cell::RefCell::new(Vec::new()) }
    }

    /// A module named `name` that serves `shape` and runs nothing; it lives as long as the test process.
    fn module(name: &str, shape: &piperine_abi::shape::builder::SharedShape) -> &'static RawDeviceType {
        let factory: &'static ShapeOnly = Box::leak(Box::new(ShapeOnly { shape: shape.clone() }));
        let name: &'static str = Box::leak(name.to_string().into_boxed_str());
        Box::leak(Box::new(RawDeviceType::made_by(name, factory)))
    }

    /// The circuit of `design` under `netlist`, as this supplier supplies it.
    fn circuit(&self, netlist: PlanNetlist<'_>) -> CircuitInstance {
        netlist.circuit(self).unwrap_or_else(|e| panic!("circuit: {e}"))
    }

    /// The paths of the devices of `circuit`, sorted.
    fn devices(circuit: &CircuitInstance) -> Vec<String> {
        let mut paths = circuit.bound().names.instances.clone();
        paths.sort();
        paths
    }

    /// The paths of the instances of `design` whose body runs, sorted: what is placed with no fusion.
    fn every_member(design: &FusionSource) -> Vec<String> {
        let mut paths: Vec<String> = design.ir.instances().filter(|i| design.plans[i.body().id().index()].is_some()).map(|i| i.path().to_string()).collect();
        paths.sort();
        paths
    }
}

impl Modules for ShapeOnlyUnits {
    fn module(&self, body: BodyId) -> Option<&'static RawDeviceType> {
        self.bodies.get(body.index()).copied().flatten()
    }

    fn fused(&self, domain: usize, mode: FusionMode) -> Option<&'static RawDeviceType> {
        self.asked.borrow_mut().push((domain, mode));
        self.modules.get(domain).copied().flatten()
    }

    fn fusion_plan(&self) -> Option<&FusionPlan> {
        Some(&self.plan)
    }

    fn fused_unit(&self, domain: usize) -> Option<&FusedUnitPlan> {
        self.units.get(domain)
    }
}

#[test]
fn with_fusion_off_every_device_is_a_member() {
    let design = FusionSource::of(&DpwmSource::design(), "Top");
    let supplier = ShapeOnlyUnits::of(&design, &[]);
    assert_eq!(supplier.plan.domains.len(), 1, "{}", supplier.plan.report(&design.ir).text());
    // the default and `Members` place every instance, though the supplier has the unit
    for netlist in [PlanNetlist::new(&design.ir), PlanNetlist::new(&design.ir).with_fusion(FusionChoice::Members)] {
        assert_eq!(ShapeOnlyUnits::devices(&supplier.circuit(netlist)), ShapeOnlyUnits::every_member(&design));
    }
}

#[test]
fn a_unit_is_one_device_and_a_foreign_device_is_never_fused() {
    let design = FusionSource::of(&DpwmSource::design(), "Top");
    let supplier = ShapeOnlyUnits::of(&design, &[]);
    let circuit = supplier.circuit(PlanNetlist::new(&design.ir).with_fusion(FusionChoice::Units(FusionModeRequest::Chosen)));
    let members: Vec<String> = supplier.plan.domains[0].domain.members.iter().map(|m| design.path(*m)).collect();
    assert!(!members.is_empty());
    // the members are one device, `fused:0`; every instance the plan leaves out is a device of its own
    let mut expected: Vec<String> = ShapeOnlyUnits::every_member(&design).into_iter().filter(|path| !members.contains(path)).collect();
    assert!(!expected.is_empty(), "the oscillator stays out of fusion");
    expected.push("fused:0".to_string());
    expected.sort();
    assert_eq!(ShapeOnlyUnits::devices(&circuit), expected);
    // that device is the unit's shape, which the ABI's validator accepts
    assert_eq!(Validator::check(supplier.units[0].shape.raw()), Ok(()));
    // each internal net of the domain is still a net of the plan, by its own name
    let nets = &circuit.bound().digital.plan().nets;
    for slot in supplier.plan.domains[0].state.registers.iter().chain(&supplier.plan.domains[0].state.derived) {
        assert!(nets.iter().any(|net| net.name == slot.name), "member net {}", slot.name);
    }
}

#[test]
fn a_domain_with_no_module_is_placed_as_its_members() {
    let design = FusionSource::of(&DpwmSource::design(), "Top");
    let supplier = ShapeOnlyUnits::of(&design, &[0]);
    let circuit = supplier.circuit(PlanNetlist::new(&design.ir).with_fusion(FusionChoice::Units(FusionModeRequest::Chosen)));
    assert_eq!(ShapeOnlyUnits::devices(&circuit), ShapeOnlyUnits::every_member(&design));
}

#[test]
fn the_pass_limit_is_the_microstep_bound() {
    let design = FusionSource::of(&DpwmSource::design(), "Top");
    let supplier = ShapeOnlyUnits::of(&design, &[]);
    for bound in [37usize, 1000] {
        let circuit = supplier.circuit(PlanNetlist::new(&design.ir).with_fusion(FusionChoice::Units(FusionModeRequest::Chosen)).with_microsteps(bound));
        // `pass_limit` is a param of the unit, so it lies in the unit's param net and is named as every param is
        let limit = circuit.bound().names.param("fused:0", FusedUnitPlan::PASS_LIMIT).expect("the unit's pass_limit");
        assert_eq!(circuit.bound().digital.plan().initial_value(limit), (bound as u32).to_le_bytes().to_vec());
    }
}

#[test]
fn each_domain_is_asked_of_the_supplier_in_the_mode_the_request_gives_it() {
    let design = FusionSource::of(&DpwmSource::design(), "Top");
    let supplier = ShapeOnlyUnits::of(&design, &[]);
    let chosen: Vec<FusionMode> = supplier.plan.domains.iter().map(|domain| domain.mode.mode).collect();
    for (request, expected) in [
        (FusionModeRequest::Chosen, chosen.clone()),
        (FusionModeRequest::Full, vec![FusionMode::Full; chosen.len()]),
        (FusionModeRequest::Tracked, vec![FusionMode::Tracked; chosen.len()]),
    ] {
        supplier.asked.borrow_mut().clear();
        supplier.circuit(PlanNetlist::new(&design.ir).with_fusion(FusionChoice::Units(request)));
        let asked: Vec<(usize, FusionMode)> = supplier.asked.borrow().clone();
        assert_eq!(asked, expected.iter().copied().enumerate().collect::<Vec<_>>(), "{request:?}");
        assert_eq!(supplier.plan.modes(request), expected, "{request:?}");
    }
}
