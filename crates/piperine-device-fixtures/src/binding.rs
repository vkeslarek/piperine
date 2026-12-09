//! Binding hand-written devices by net name: a list of live instances with `(pin name, net name)` wires
//! becomes a `DigitalPlan`, the way the digital engine's tests place them.

use std::collections::HashMap;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::layout::NONE;
use piperine_abi::raw::ShapeLayout;
use piperine_abi::shape::specification::{DiscretePinFlag, Linkage, LinkageKind};
use piperine_abi::shape::view::ShapeView;
use piperine_digital_solver::error::DigitalError;
use piperine_digital_solver::fused::FusedUnit;
use piperine_digital_solver::net::{DigitalNetId, DigitalNetKind, DigitalNetSpec};
use piperine_digital_solver::pin_tables::PinTables;
use piperine_digital_solver::plan::{DigitalBinding, DigitalPlan, DigitalInstancePlan};
use piperine_digital_solver::tick::TickResolution;

/// One device to place: its path, the live instance and `(pin name, net name)` wires.
pub type Placed<'a> = (&'a str, DeviceHandle, Vec<(&'a str, &'a str)>);

/// Binds placed devices into a digital plan by net name.
pub struct PlanBinding;

impl PlanBinding {
    /// Binds `devices` by net name. A wired pin goes to the named net, created on first use from the
    /// pin's layout and flags (`QUIET`, `RECORD`, `RELAX`, `STRUCTURAL` of any pin on it, and the
    /// the `init` of any pin that has one). A pin with no wire gets a net of its own, named `<path>.<pin>`; an unwired
    /// global pin goes to the design-wide net `global:<linkage kind constant>`; an unwired `OPTIONAL` pin goes to
    /// nothing. A continuous pin binds to the sample slot of its wire's name, slots numbered in the
    /// order the names first appear.
    pub fn bind_by_name(devices: Vec<Placed<'_>>, resolution: TickResolution) -> Result<DigitalPlan, DigitalError> {
        PlanBinding::bind_by_name_with(devices, resolution, |_| {})
    }

    /// `bind_by_name`, letting the test adjust the nets (`analog_reads`, say) before bind.
    pub fn bind_by_name_with(
        devices: Vec<Placed<'_>>,
        resolution: TickResolution,
        adjust: impl FnOnce(&mut Vec<DigitalNetSpec>),
    ) -> Result<DigitalPlan, DigitalError> {
        let (mut nets, instances) = PlanBinding::placed(devices);
        adjust(&mut nets);
        DigitalPlan::bind(nets, instances, resolution)
    }

    /// `bind_by_name`, with the member nets `members` added after the placed devices' nets, and the table of each fused
    /// unit among `devices` that `units` makes from the nets (the instance's position and its table).
    pub fn bind_units(
        devices: Vec<Placed<'_>>,
        members: Vec<DigitalNetSpec>,
        units: impl FnOnce(&[DigitalNetSpec]) -> Vec<(usize, FusedUnit)>,
        resolution: TickResolution,
    ) -> Result<DigitalPlan, DigitalError> {
        let (mut nets, instances) = PlanBinding::placed(devices);
        nets.extend(members);
        let tables = units(&nets);
        DigitalPlan::bind_fused(nets, instances, resolution, tables)
    }

    /// The nets and the instance plans of `devices`, bound by net name as `bind_by_name` says.
    fn placed(devices: Vec<Placed<'_>>) -> (Vec<DigitalNetSpec>, Vec<DigitalInstancePlan>) {
        let mut nets: Vec<DigitalNetSpec> = Vec::new();
        let mut by_name: HashMap<String, DigitalNetId> = HashMap::new();
        let mut samples: HashMap<String, u32> = HashMap::new();
        let mut instances = Vec::new();
        for (path, handle, wires) in devices {
            let view = ShapeView::of(handle.shape()).unwrap_or_else(|refused| panic!("{path}: {refused}"));
            let wired = |name: &str| wires.iter().find(|(pin, _)| *pin == name).map(|(_, net)| net.to_string());
            let mut pins = PinTables::default();
            for (_, pin) in view.continuous_pins() {
                let key = wired(pin.name).unwrap_or_else(|| format!("{path}.{}", pin.name));
                let next = samples.len() as u32;
                pins.continuous.push(DigitalBinding::Sample(*samples.entry(key).or_insert(next)));
            }
            let mut place = PlacedNets { nets: &mut nets, by_name: &mut by_name, path };
            for (_, pin) in view.discrete_pins() {
                let carrier = NetCarrier { kind: DigitalNetKind::Discrete, layout: pin.layout, flags: pin.flags, initial_value: pin.initial_value };
                pins.discrete.push(place.bind(pin.name, pin.linkage, wired(pin.name), carrier));
            }
            for (_, pin) in view.event_pins() {
                let carrier = NetCarrier { kind: DigitalNetKind::Event, layout: &NONE, flags: 0, initial_value: None };
                pins.event.push(place.bind(pin.name, pin.linkage, wired(pin.name), carrier));
            }
            instances.push(DigitalInstancePlan { path: path.to_string(), handle, pins });
        }
        (nets, instances)
    }

    /// The id of the net called `name` in a bound plan.
    pub fn net_named(plan: &DigitalPlan, name: &str) -> DigitalNetId {
        PlanBinding::net_in(&plan.nets, name)
    }

    /// The id of the net called `name` among `nets`.
    pub fn net_in(nets: &[DigitalNetSpec], name: &str) -> DigitalNetId {
        let i = nets.iter().position(|n| n.name == name).unwrap_or_else(|| panic!("no net called {name}"));
        DigitalNetId(i as u32)
    }
}

/// What a discrete or event pin says of the net it creates: its kind, its layout, its flags and its `init`.
struct NetCarrier<'a> {
    /// The kind of net.
    kind: DigitalNetKind,
    /// The layout of the pin's value.
    layout: &'a ShapeLayout<'a>,
    /// The `discrete_pin_flag::*` bits of a discrete pin; 0 for an event pin.
    flags: u32,
    /// The value the net starts at, when the pin gives one.
    initial_value: Option<&'a [u8]>,
}

/// The nets one placement adds to: every net by name, and the path of the instance that is placed.
struct PlacedNets<'n> {
    /// The nets made so far.
    nets: &'n mut Vec<DigitalNetSpec>,
    /// Every net made so far, by name.
    by_name: &'n mut HashMap<String, DigitalNetId>,
    /// The path of the instance placed.
    path: &'n str,
}

impl PlacedNets<'_> {
    /// The binding of the pin `name` with `linkage`, wired to the net `wired` when the test names one: that net, a global's
    /// net, the pin's own net, or nothing for an unwired optional pin. The net is made on first use, from `carrier`, and
    /// takes the flags and the `init` of every pin on it.
    fn bind(&mut self, name: &str, linkage: Linkage, wired: Option<String>, carrier: NetCarrier<'_>) -> DigitalBinding {
        if wired.is_none() && linkage.is_optional() {
            return DigitalBinding::Absent;
        }
        let net = wired.unwrap_or_else(|| match linkage.kind() {
            LinkageKind::Private | LinkageKind::Port | LinkageKind::Parameter => format!("{}.{name}", self.path),
            global => format!("global:{}", global.value()),
        });
        let nets = &mut *self.nets;
        let id = *self.by_name.entry(net.clone()).or_insert_with(|| {
            let mut spec = DigitalNetSpec::discrete(&net, carrier.layout.size, carrier.layout.align);
            spec.kind = carrier.kind;
            nets.push(spec);
            DigitalNetId(nets.len() as u32 - 1)
        });
        let spec = &mut nets[id.0 as usize];
        let has = |flag: DiscretePinFlag| carrier.flags & flag.bit() != 0;
        spec.quiet |= has(DiscretePinFlag::Untracked);
        spec.record |= has(DiscretePinFlag::RecordStream);
        spec.relax |= has(DiscretePinFlag::RelaxedLoopAllowed);
        spec.structural |= has(DiscretePinFlag::Structural);
        if spec.initial_value.is_empty()
            && let Some(value) = carrier.initial_value
        {
            spec.initial_value = value.to_vec();
        }
        DigitalBinding::Net(id)
    }
}
