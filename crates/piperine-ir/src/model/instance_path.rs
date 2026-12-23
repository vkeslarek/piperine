//! The component an instance adds to a path (§21 rules 1 to 3): the name of the `let` that places it, or, for a placement with no `let`,
//! its position as written.

use std::fmt::{self, Display};

/// The component one instance adds to the path of the instance that places it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstancePathComponent {
    /// The instance a `let` places: `cells[3]`.
    Named {
        /// The name of the `let`.
        name: String,
        /// The index in each loop unrolled around the placement, outermost first.
        loops: Vec<u64>,
    },
    /// The instance of a placement with no `let`: `idt#[0][1]`.
    Anonymous {
        /// The name at the head of the placement, its last segment.
        module: String,
        /// The position of the placement as written among the anonymous placements of that name in the module.
        ordinal: u32,
        /// The index in each loop unrolled around the placement, outermost first.
        loops: Vec<u64>,
    },
}

impl InstancePathComponent {
    /// What marks an anonymous component: no source writes it, since `#` cannot occur in an identifier.
    const MARK: &'static str = "#[";

    /// The component of the instance the loops unrolled around the placement make at the indexes `loops`, outermost first.
    pub fn within(self, loops: Vec<u64>) -> InstancePathComponent {
        match self {
            InstancePathComponent::Named { name, .. } => InstancePathComponent::Named { name, loops },
            InstancePathComponent::Anonymous { module, ordinal, .. } => InstancePathComponent::Anonymous { module, ordinal, loops },
        }
    }

    /// Whether `path` goes through an anonymous instance: whether a component of it is one.
    pub fn is_anonymous_in(path: &str) -> bool {
        path.contains(Self::MARK)
    }

    /// The module name and the position an anonymous component of a path states, its loop indexes aside; `None` for a component that
    /// states none.
    pub fn written_position(component: &str) -> Option<(&str, u32)> {
        let (module, rest) = component.split_once(Self::MARK)?;
        let (ordinal, _) = rest.split_once(']')?;
        Some((module, ordinal.parse().ok()?))
    }
}

impl Display for InstancePathComponent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let loops = match self {
            InstancePathComponent::Named { name, loops } => {
                f.write_str(name)?;
                loops
            }
            InstancePathComponent::Anonymous { module, ordinal, loops } => {
                write!(f, "{module}{}{ordinal}]", Self::MARK)?;
                loops
            }
        };
        loops.iter().try_for_each(|index| write!(f, "[{index}]"))
    }
}
