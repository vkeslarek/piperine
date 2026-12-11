//! The stage an `extern "intrinsic"` item declares for its result with `#[stage(S)]` (Appendix A.1): a derived reading of
//! the attribute as written, never stored in the design.

use super::{AttributeArgumentNode, AttributeInputNode, DeclarationId, Design};

/// One of the seven stages `#[stage(S)]` names, from the earliest to the latest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeclaredStage {
    /// Known at elaboration.
    Const,
    /// Fixed once per run.
    Param,
    /// Fixed by the analysis in progress.
    Analysis,
    /// Changes at discrete events only.
    Discrete,
    /// Read from the solve.
    Solve,
    /// A continuous quantity.
    Continuous,
    /// A continuous quantity with a small-signal linearization.
    Linearized,
}

impl DeclaredStage {
    /// The stage a name spells, `None` for a name that is no stage.
    pub fn named(name: &str) -> Option<DeclaredStage> {
        Some(match name {
            "const" => DeclaredStage::Const,
            "param" => DeclaredStage::Param,
            "analysis" => DeclaredStage::Analysis,
            "discrete" => DeclaredStage::Discrete,
            "solve" => DeclaredStage::Solve,
            "continuous" => DeclaredStage::Continuous,
            "linearized" => DeclaredStage::Linearized,
            _ => return None,
        })
    }

    /// Whether a value of this stage reads the solve: `solve`, `continuous` and `linearized` (§8.2).
    pub fn reads_the_solve(self) -> bool {
        self >= DeclaredStage::Solve
    }
}

impl Design {
    /// The stage `#[stage(S)]` on the declaration gives to its result, `None` when it has no such attribute or its
    /// argument is no one of the seven stages (the catalogue reports the form).
    pub fn declared_stage(&self, declaration: DeclarationId) -> Option<DeclaredStage> {
        self.declaration_data(declaration).meta.attributes.iter().find_map(|attribute| {
            let segments = &self.path_node(attribute.path).segments;
            let [segment] = segments.as_slice() else { return None };
            let AttributeInputNode::List(arguments) = &attribute.input else { return None };
            let [AttributeArgumentNode::Path(argument)] = arguments.as_slice() else { return None };
            let named = &self.path_node(*argument).segments;
            let [stage] = named.as_slice() else { return None };
            (segment.name.text == "stage").then(|| DeclaredStage::named(&stage.name.text)).flatten()
        })
    }
}
