//! Scope: the charges, the fluxes and the limited voltages of `std::spice` as explicit nodes (Part II §6 rule 19): every module of
//! the library that declares a signal of a signal-flow nature is placed, and its body holds no node for it.

use piperine_language::pom::{Declaration, Namespace, NatureKind, Reflect, ReflectedModule};
use piperine_language_fixtures::elaboration::SourceElaboration;

use crate::spice::SpiceLibrary;

/// A module of `std::spice` that names values over time.
struct ValuedModule {
    /// The path of the module from the crate's root.
    path: String,
    /// The number of its ports, all nodes of the nature `Electrical`.
    ports: usize,
    /// The names of its signals of a signal-flow nature.
    signals: Vec<String>,
}

impl ValuedModule {
    /// The params a module has no default for, with a value each: every other module takes its defaults.
    const REQUIRED: [(&'static str, &'static str); 3] = [("Capacitor", "c: 1p"), ("Inductor", "l: 1n"), ("LosslessTransmissionLine", "z0: 50.0, td: 1n")];

    /// The modules of `namespace`, whose path is `path`, and of the namespaces inside it.
    fn of(namespace: Namespace<'_>, path: &str) -> Vec<ValuedModule> {
        let own = namespace.items().into_iter().filter_map(Declaration::as_module).filter(|module| module.is_pub());
        let mut found: Vec<ValuedModule> = own.filter_map(|module| Self::valued(module, path)).collect();
        for inner in namespace.submodules() {
            found.extend(Self::of(inner, &format!("{path}::{}", inner.name().expect("a namespace has a name"))));
        }
        found
    }

    /// `module` when it declares a signal of a signal-flow nature.
    fn valued(module: ReflectedModule<'_>, path: &str) -> Option<ValuedModule> {
        let is_signal_flow = |signal: &piperine_language::pom::Signal<'_>| signal.nature().is_some_and(|nature| nature.kind() == NatureKind::SignalFlow);
        let signals: Vec<String> = module.signals().into_iter().filter(is_signal_flow).filter_map(|signal| signal.name().map(str::to_string)).collect();
        (!signals.is_empty()).then(|| ValuedModule { path: format!("{path}::{}", module.name().expect("a module has a name")), ports: module.ports().len(), signals })
    }

    /// The module's own name.
    fn name(&self) -> &str {
        self.path.rsplit("::").next().unwrap_or(&self.path)
    }

    /// The design that places the module once, over one node of the top for each port.
    fn placed(&self) -> String {
        let nodes: Vec<String> = (0..self.ports).map(|port| format!("n{port}")).collect();
        let signals: String = nodes.iter().map(|node| format!("signal {node}: Electrical; ")).collect();
        let given = Self::REQUIRED.iter().find(|(name, _)| *name == self.name()).map_or("", |(_, params)| *params);
        format!("module Top() {{ {signals}let device = {} {{ {given} }}({}); }}\n", self.path, nodes.join(", "))
    }
}

#[test]
fn the_devices_of_std_spice_gain_no_unknown() {
    let design = SpiceLibrary::design();
    let modules = ValuedModule::of(SpiceLibrary::root(&design), "std::spice");
    let names: Vec<&str> = modules.iter().map(ValuedModule::name).collect();
    for name in ["Capacitor", "SemiconductorCapacitor", "Inductor", "GeometricInductor", "LosslessTransmissionLine", "Bjt"] {
        assert!(names.contains(&name), "`{name}` names its charge, its flux or its limited voltages: {names:?}");
    }
    for module in &modules {
        let ir = SourceElaboration::ir(&module.placed(), "Top");
        let body = ir.bodies().find(|body| body.name().split_once('~').map_or(body.name(), |(name, _)| name) == module.name()).unwrap_or_else(|| panic!("the body of {}", module.path));
        let nodes: Vec<&str> = body.nodes().iter().map(|node| node.name.as_str()).collect();
        let held: Vec<&String> = module.signals.iter().filter(|signal| nodes.contains(&signal.as_str())).collect();
        assert!(held.is_empty(), "{}: the solver holds an unknown for {held:?}; its nodes are {nodes:?}", module.path);
    }
}
