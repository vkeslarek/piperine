//! The element coverage of a carrier the checker could not judge (§3.3.4, §5.2.6, §8.2.20): a generic length
//! (`[Bit; N]`) or a param length (`[Bit; n]`) is known once the instance is, and a drive written inside generation exists
//! in the iterations and arms elaboration takes only (§8.2.23, §8.2.24), so the elements no driver names are judged here,
//! per instance, where lengths, generation indices and generation arms are folded; a scalar carrier is one element. The
//! checker judged the rest itself and handed these over (`Types::defers_missing_initial_value`,
//! `Types::defers_handed_initial_value`, `Types::defers_defined_initial_value`).

use std::collections::BTreeMap;

use super::DigitalLowering;
use piperine_ir::{CarrierRole, CarrierWindow, Drive};

use super::carrier_arrays::ArrayShape;
use crate::msl::Diagnostic;
use crate::pom::DeclarationId;
use crate::types::{ElementCoverage, CheckedType};

impl DigitalLowering<'_, '_, '_> {
    /// `E0187` and `E0223` for the arrays of carriers of `module`, as the instance `instance` of the body has them: an
    /// element no undelayed definition and no `out` port of a child names, with no initial value, is `E0187` naming
    /// it; an initial value over elements every `out` port holds is `E0223`.
    pub(in crate::elaboration) fn judge_element_coverage(&mut self, module: DeclarationId, instance: &str) {
        // the carriers declared inside generation are the body's too, one array each (§8.2.23)
        let mut children = self.state.design.declaration_data(module).children.clone();
        children.extend(self.state.structure.generated.elaborated());
        // each field of a bundle port or signal is a carrier of its own (`pom/bundles.rs`)
        let children = self.state.design.module_items(&children);
        for decl in children {
            let missing = self.state.types.defers_missing_initial_value(decl);
            let handed = self.state.types.defers_handed_initial_value(decl);
            let defined = self.state.types.defers_defined_initial_value(decl);
            if !missing && !handed && !defined {
                continue;
            }
            // the drives of a resolved carrier are judged by its drive type (§5.2.12): only the initial value under them is left
            if let Some((base, shape)) = self.separate_array(0, decl) {
                if defined {
                    self.judge_defined_resolved_array(decl, base.carrier..base.carrier + shape.count() as u32, instance);
                }
                continue;
            }
            // a scalar carrier is one element: a drive written inside generation is judged here as well
            let (Some(carrier), Some(array)) = (self.state.structure.frames[0].carriers.get(&decl).copied(), self.state.constants.typed_carrier(decl)) else { continue };
            let Some(shape) = self.shape_in(&array, 0, decl) else { continue };
            let total = shape.count();
            if missing {
                self.judge_missing_initial_value(decl, carrier, (&array, &shape), instance);
            }
            // an operator's elements are defined as what its port holds (`hoist.rs`): the drive is the instance's, so one code tells it
            let held_by_instances = handed && self.judge_handed_initial_value(decl, carrier, total, instance);
            if defined && !held_by_instances {
                self.judge_defined_initial_value(decl, carrier, total, instance);
            }
        }
    }

    /// `E0187` naming the elements of the array `decl` (carrier `carrier` of the body, of the type `array` and the shape `shape`)
    /// that no driver names.
    fn judge_missing_initial_value(&mut self, decl: DeclarationId, carrier: u32, (array, shape): (&CheckedType, &ArrayShape), instance: &str) {
        let mut coverage = self.handed_coverage(carrier, shape.count());
        self.cover_definitions(&mut coverage, carrier);
        let data = self.state.design.declaration_data(decl).clone();
        let name = data.name.as_ref().map_or("", |n| n.text.as_str()).to_string();
        let naming = self.state.design.element_naming(decl);
        // an element of an array with a gap is named by its iteration, not by where it is stored (§8.2.7)
        let unnamed = match shape.has_gap() {
            true => coverage.unnamed_elements(&naming, |stored| shape.subscripts(stored)),
            false => coverage.unnamed(&naming),
        };
        let Some(unnamed) = unnamed else { return };
        let CheckedType::Carrier { value, .. } = array.innermost() else { return };
        let found = value.name(self.state.design);
        let message = format!("`{unnamed}` in `{instance}` has no initial value and its type `{found}` does not implement `Default`: a carrier has a value from (0, 0) on (§3.3.4)");
        let help = format!("write `= value` after the type of `{name}`, or drive every element");
        self.report(data.file, Diagnostic::new("E0187", message, data.span, "no initial value").with_help(help));
    }

    /// `E0223` for the array `decl` when `out` ports of children hold every one of its `total` elements. Whether it reported.
    fn judge_handed_initial_value(&mut self, decl: DeclarationId, carrier: u32, total: u64, instance: &str) -> bool {
        if !self.handed_coverage(carrier, total).is_complete() {
            return false;
        }
        let data = self.state.design.declaration_data(decl).clone();
        let name = data.name.as_ref().map_or("", |n| n.text.as_str()).to_string();
        let message = format!("`{name}` has an initial value and every element is handed to an `out` port in `{instance}`: the instance holds the drive, so the declaring module may give none (§5.2.6)");
        self.report(data.file, Diagnostic::new("E0223", message, data.span, "initial value without the drive"));
        true
    }

    /// `E0338` for the array `decl` when undelayed definitions name every one of its `total` elements: the initial value
    /// would apply to none (§8.2.21). With an element left, the initial value is that element's.
    fn judge_defined_initial_value(&mut self, decl: DeclarationId, carrier: u32, total: u64, instance: &str) {
        let mut coverage = ElementCoverage::counted(total);
        // a definition of a field leaves the others to the initial value (`field_definitions.rs`)
        for drive in self.state.digital.structure.drives.iter().filter(|drive| drive.carrier == carrier && drive.after.is_none() && drive.path.is_empty()) {
            Self::cover_drive(&mut coverage, drive);
        }
        if coverage.is_complete() {
            self.initial_value_under_definitions(decl, instance);
        }
    }

    /// `E0338` for the array `decl` of resolved carriers, the carriers `carriers`, when an undelayed definition names each.
    fn judge_defined_resolved_array(&mut self, decl: DeclarationId, carriers: std::ops::Range<u32>, instance: &str) {
        let defined: std::collections::BTreeSet<u32> = self.state.digital.structure.drives.iter().filter(|drive| drive.after.is_none() && drive.path.is_empty()).map(|drive| drive.carrier).collect();
        if carriers.clone().all(|carrier| defined.contains(&carrier)) {
            self.initial_value_under_definitions(decl, instance);
        }
    }

    /// The report of an initial value of `decl` that no element of it takes.
    pub(super) fn initial_value_under_definitions(&mut self, decl: DeclarationId, instance: &str) {
        let data = self.state.design.declaration_data(decl).clone();
        let name = data.name.as_ref().map_or("", |n| n.text.as_str()).to_string();
        let message = format!("`{name}` has an initial value and an undelayed definition of every element in `{instance}`: the definitions would replace it in the microstep that commits them (§8.2.21)");
        self.report(data.file, Diagnostic::new("E0338", message, data.span, "initial value under an undelayed definition"));
    }

    /// The elements of carrier `carrier` that an undelayed definition names.
    fn cover_definitions(&self, coverage: &mut ElementCoverage, carrier: u32) {
        for drive in self.state.digital.structure.drives.iter().filter(|drive| drive.carrier == carrier && drive.after.is_none()) {
            Self::cover_drive(coverage, drive);
        }
    }

    /// The elements of carrier `carrier` (`total` of them) that children hold at an `out` port.
    fn handed_coverage(&self, carrier: u32, total: u64) -> ElementCoverage {
        let mut coverage = ElementCoverage::counted(total);
        for (_, window) in self.state.digital.structure.handed.iter().filter(|(handed, _)| *handed == carrier) {
            Self::cover_window(&mut coverage, *window);
        }
        coverage
    }

    /// An `out` port holds the elements of the window it is given, or the whole carrier when it is given none.
    fn cover_window(coverage: &mut ElementCoverage, window: Option<CarrierWindow>) {
        match window {
            None => coverage.cover_all(),
            Some(CarrierWindow { first, length: None }) => coverage.cover_run(first, first + 1),
            Some(CarrierWindow { first, length: Some(length) }) => coverage.cover_run(first, first + length),
        }
    }

    /// Takes the `Default` of its type from each carrier whose every element children hold at `out` ports: the holder of the
    /// drive gives the first commit (§5.2.3, §5.2.6). A written value stays: one of the declaration is `E0223`, judged
    /// before, and one of a bundle's field is the signal's whoever drives it (§7 rule 10).
    pub(in crate::elaboration) fn release_handed_defaults(&mut self) {
        let structure = &mut self.state.digital.structure;
        let mut held: BTreeMap<u32, ElementCoverage> = BTreeMap::new();
        for (carrier, window) in &structure.handed {
            let Some(handed) = structure.carriers.get(*carrier as usize) else { continue };
            // a resolved carrier has a drive per module, each with a first commit of its own (§5.2.12)
            if !structure.defaulted.contains(carrier) || matches!(handed.role, CarrierRole::Resolved { .. }) {
                continue;
            }
            let coverage = held.entry(*carrier).or_insert_with(|| ElementCoverage::counted(handed.count.unwrap_or(1)));
            Self::cover_window(coverage, *window);
        }
        for (carrier, _) in held.iter().filter(|(_, coverage)| coverage.is_complete()) {
            structure.carriers[*carrier as usize].initial_value = None;
        }
    }

    /// An undelayed definition names its element, or the whole carrier when it names none.
    fn cover_drive(coverage: &mut ElementCoverage, drive: &Drive) {
        match drive.element {
            Some(element) => coverage.cover_run(element, element + 1),
            None => coverage.cover_all(),
        }
    }
}
