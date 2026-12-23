//! A path through an anonymous instance that the design does not have (§21 rule 3). The position of a placement is counted as written, so
//! one that elaboration pruned leaves its number as a gap: the host that names it is told so (`E0801`).

use piperine_ir::{InstancePathComponent, Ir};

use crate::failure::Failure;

/// A placement with no `let` that made no instance.
pub(crate) struct PrunedPlacement;

impl PrunedPlacement {
    /// The refusal of `entry`, a path in full or relative to `top`, or `i(..)` of one, when a component of it is the position of a
    /// placement that elaboration pruned; `None` when no component is.
    pub(crate) fn refusal(ir: &Ir, top: &str, entry: &str) -> Option<Failure> {
        let path = entry.strip_prefix("i(").and_then(|rest| rest.strip_suffix(')')).map_or(entry, str::trim);
        let (component, placer) = Self::gap_of(ir, path).or_else(|| Self::gap_of(ir, &format!("{top}.{path}")))?;
        let why = format!("`{component}` is a placement of `{placer}` that made no instance: it is in an arm a `const` choice does not take, or in a loop that runs no iteration (§21 rule 3)");
        Some(Failure::Host { code: "E0801", message: format!("`{entry}` names nothing in the design: {why}") })
    }

    /// The first component of `path` that is the position of a placement with no instance, and the path of the instance that writes it:
    /// a position below one an instance of the same name has.
    fn gap_of(ir: &Ir, path: &str) -> Option<(String, String)> {
        let mut start = 0;
        for component in path.split('.') {
            if let Some((module, ordinal)) = InstancePathComponent::written_position(component) {
                let positions = Self::positions(ir, &path[..start], module);
                if !positions.contains(&ordinal) {
                    let placer = path[..start].trim_end_matches('.');
                    return positions.iter().any(|position| *position > ordinal).then(|| (component.to_string(), placer.to_string()));
                }
            }
            start += component.len() + 1;
        }
        None
    }

    /// The positions of the anonymous instances named after `module` whose path starts with `above`, a path and its dot.
    fn positions(ir: &Ir, above: &str, module: &str) -> Vec<u32> {
        let position = |path: &str| {
            let (name, ordinal) = InstancePathComponent::written_position(path.strip_prefix(above)?.split('.').next()?)?;
            (name == module).then_some(ordinal)
        };
        let operators = ir.instances().flat_map(|placer| ir.operators_of(placer)).filter_map(|operator| position(&operator.path()));
        ir.instances().filter_map(|instance| position(instance.path())).chain(operators).collect()
    }
}
