//! What the resolution stages compute before it is applied.

use std::collections::BTreeMap;

use super::super::ids::{DeclarationId, FileId, PatternId, PathId};
use super::super::resolution::PomResolution;
use crate::msl::Diagnostic;

/// What the stages computed, not yet written into the design.
#[derive(Default)]
pub(super) struct Output {
    /// `(path, segment index, what the segment names)`.
    pub segments: Vec<(PathId, usize, PomResolution)>,
    pub diagnostics: Vec<(FileId, Diagnostic)>,
    /// `(behavior block, module)`.
    pub links: BTreeMap<DeclarationId, DeclarationId>,
    /// Identifier patterns that name a constant, a unit variant or a unit struct.
    pub patterns: Vec<(PatternId, PomResolution)>,
}
