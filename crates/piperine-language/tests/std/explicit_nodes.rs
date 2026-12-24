//! Scope: the charges, the fluxes and the limited voltages of `std::spice` as explicit nodes (Part II §6 rule 19): every module of
//! the library that declares a signal of a signal-flow nature is placed, and its body holds no node for it.

use piperine_language::pom::{Declaration, Namespace, NatureKind, Reflect, ReflectedModule};
use piperine_language_fixtures::elaboration::SourceElaboration;

use crate::spice::SpiceLibrary;

/// A module of `std::spice` that names values over time.
struct ValuedModule {
    /// The path of the module from the crate's root.
    path: String,
    /// The type of each of its ports, as written, two conductors for a line of `N`.
    ports: Vec<String>,
    /// The names of its signals of a signal-flow nature.
    signals: Vec<String>,
}

impl ValuedModule {
    /// The params a module has no default for, with a value each: every other module takes its defaults.
    const REQUIRED: [(&'static str, &'static str); 15] = [
        ("Capacitor", "c: 1p"),
        ("Inductor", "l: 1n"),
        ("LosslessTransmissionLine", "z0: 50.0, td: 1n"),
        ("LossyTransmissionLine", "len: 1.0, r: 1.0, l: 250n, c: 100p"),
        ("SingleLossyTransmissionLine", "r: 1.0, l: 250n, g: 0.0, c: 100p, length: 1.0"),
        ("CoupledTransmissionLines", "r: [[1.0, 0.0], [0.0, 1.0]], l: [[250n, 50n], [50n, 250n]], g: [[0.0, 0.0], [0.0, 0.0]], c: [[100p, -10p], [-10p, 100p]], length: 1.0"),
        ("Bsim1", "tox: 0.03"),
        ("pulse", "v1: 0.0, v2: 1.0, tr: 1n, tf: 1n"),
        ("sine", "vo: 0.0, va: 1.0"),
        ("exponential", "v1: 0.0, v2: 1.0, tau1: 1n, tau2: 1n"),
        ("piecewise_linear", "points: [(0.0, 0.0), (1n, 1.0)]"),
        ("frequency_modulated", "vo: 0.0, va: 1.0, fc: 1k"),
        ("amplitude_modulated", "vo: 0.0, vmo: 1.0, fm: 1k, fc: 1M"),
        ("transient_random", "kind: std::spice::source::waveform::RandomKind::Uniform, ts: 1n"),
        ("transient_noise", "na: 1.0, nt: 1n"),
    ];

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
        (!signals.is_empty()).then(|| ValuedModule { path: format!("{path}::{}", module.name().expect("a module has a name")), ports: module.ports().into_iter().map(|port| port.value_type().text().replace("; N]", "; 2]")).collect(), signals })
    }

    /// The module's own name.
    fn name(&self) -> &str {
        self.path.rsplit("::").next().unwrap_or(&self.path)
    }

    /// What is wrong with the body of the module placed once: it is refused, or the solver holds an unknown for a named value.
    fn held(&self) -> Option<String> {
        let ir = match SourceElaboration::run(&self.placed(), "Top") {
            Ok(ir) => ir,
            Err(refused) => return Some(format!("{}: refused: {:?}", self.path, refused.iter().map(|entry| &entry.diagnostic.message).collect::<Vec<_>>())),
        };
        let base = |name: &str| name.split(['~', '<']).next() == Some(self.name());
        let Some(body) = ir.bodies().find(|body| base(body.name())) else {
            return Some(format!("{}: no body of its own among {:?}", self.path, ir.bodies().map(|body| body.name().to_string()).collect::<Vec<_>>()));
        };
        let nodes: Vec<&str> = body.nodes().iter().map(|node| node.name.as_str()).collect();
        let held: Vec<&String> = self.signals.iter().filter(|signal| nodes.iter().any(|node| node.split('[').next() == Some(signal.as_str()))).collect();
        (!held.is_empty()).then(|| format!("{}: the solver holds an unknown for {held:?}; its nodes are {nodes:?}", self.path))
    }

    /// The design that places the module once, over one signal of the top for each port.
    fn placed(&self) -> String {
        let nodes: Vec<String> = (0..self.ports.len()).map(|port| format!("n{port}")).collect();
        let signals: String = nodes.iter().zip(&self.ports).map(|(node, value_type)| format!("signal {node}: {value_type}; ")).collect();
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
    let held: Vec<String> = modules.iter().filter_map(ValuedModule::held).collect();
    assert!(held.is_empty(), "{held:#?}");
}
