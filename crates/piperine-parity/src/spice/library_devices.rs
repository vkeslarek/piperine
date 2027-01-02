//! The devices of `std::spice` the twins of a matrix place, as the library declares them: their params, and which of those
//! are selectors. A selector is a param of an integer, a truth or an enumerated type: a choice, not a quantity.

use std::collections::{BTreeMap, BTreeSet};

use piperine_language::pom::{Declaration, Design, Reflect};

use crate::spice::twin_facts::TwinFacts;

/// The modules of the library, each with its params and whether each is a selector.
#[derive(Debug, Default)]
pub struct LibraryDevices {
    modules: BTreeMap<String, BTreeMap<String, bool>>,
}

impl LibraryDevices {
    /// The type names of a quantity, not of a choice.
    const QUANTITIES: [&'static str; 6] = ["f16", "f32", "f64", "f128", "complex", "Real"];

    /// The modules of the namespaces the `use std::spice::..` lines of `twins` reach.
    pub fn of(twins: &[TwinFacts]) -> LibraryDevices {
        let uses: BTreeSet<&str> = twins.iter().flat_map(|twin| twin.uses()).map(String::as_str).collect();
        let text: String = uses.into_iter().map(|line| format!("{line}\n")).collect();
        let design = Design::builder().source("top.msl", text).build();
        let mut devices = LibraryDevices::default();
        let Some(spice) = design.std_crate().find("spice").and_then(|found| found.as_namespace()) else { return devices };
        let mut places = vec![spice];
        let mut at = 0;
        while at < places.len() {
            let inner = places[at].submodules();
            places.extend(inner);
            at += 1;
        }
        for module in places.into_iter().flat_map(|place| place.items()).filter_map(Declaration::as_module) {
            let Some(name) = module.name() else { continue };
            let params = module.params().into_iter().filter_map(|param| Some((param.name()?.to_string(), Self::is_selector(param.value_type().text())))).collect();
            devices.modules.insert(name.to_string(), params);
        }
        devices
    }

    /// Whether a param of the type written `value_type` is a selector.
    pub fn is_selector(value_type: &str) -> bool {
        let text = value_type.trim().trim_end_matches('?');
        let inner = text.strip_prefix("Option<").and_then(|rest| rest.strip_suffix('>')).unwrap_or(text);
        !Self::QUANTITIES.contains(&inner.trim()) && !inner.starts_with('[')
    }

    /// The params of the library module `name`, each with whether it is a selector; none when the library has no module of
    /// that name.
    pub fn params(&self, name: &str) -> Option<&BTreeMap<String, bool>> {
        self.modules.get(name)
    }
}
