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
    /// Every stage, from the earliest to the latest.
    const ALL: [DeclaredStage; 7] = [
        DeclaredStage::Const,
        DeclaredStage::Param,
        DeclaredStage::Analysis,
        DeclaredStage::Discrete,
        DeclaredStage::Solve,
        DeclaredStage::Continuous,
        DeclaredStage::Linearized,
    ];

    /// The name of the attribute that declares a stage.
    const ATTRIBUTE: &'static str = "stage";

    /// The stage a name spells (a variant's name in lower case), `None` for a name that is no stage.
    pub fn named(name: &str) -> Option<DeclaredStage> {
        Self::ALL.into_iter().find(|stage| format!("{stage:?}").eq_ignore_ascii_case(name))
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
            (segment.name.text == DeclaredStage::ATTRIBUTE).then(|| DeclaredStage::named(&stage.name.text)).flatten()
        })
    }
}
