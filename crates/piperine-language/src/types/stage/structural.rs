//! Structural params by the position table (Part III §8.1.2): a param is structural when it is read at a position of
//! Appendix B.2.1 marked †, and no other read makes one. The checker reads each expression recorded at such a row (the sites
//! of the judge and the template at the head of a placement), follows the names it reads through the `let`s that hold a value,
//! and keeps the params it meets. A param that alone selects the kind of a branch (§11 rule 3) is the one reader that is not a
//! position of this table, and elaboration marks it (`elaboration/structure/structural.rs`). Whether an optional input of a
//! core module is given (row 15 †) is read by the evaluator: the params its tag depends on (`evaluation/presence.rs`).

use std::collections::{BTreeMap, BTreeSet};

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, DeclarationId, DeclarationKind, Design, PomResolution};

use super::inference::StageTable;
use crate::elaboration::GivenInput;
use super::structural_sites::OptionalInputs;
use crate::elaboration::ConstFault;
use crate::evaluation::InputTags;

/// The params the † rows of T1 make structural.
pub(in crate::types) struct StructuralParams<'a, 'd> {
    /// The design the expressions are read in.
    design: &'d Design,
    /// The stage table, which knows the value a `let` stands for.
    table: &'a StageTable,
}

impl<'a, 'd> StructuralParams<'a, 'd> {
    /// How many callers up a value input is followed to the argument that settles its tag.
    const CALLER_CHAIN: usize = 16;

    /// A reader over `table`.
    pub(in crate::types) fn new(design: &'d Design, table: &'a StageTable) -> Self {
        StructuralParams { design, table }
    }

    /// The params read by `roots`, each an expression standing at a † row.
    pub(in crate::types) fn of_every(&self, roots: &[BodyExpressionId]) -> BTreeSet<DeclarationId> {
        let mut found = BTreeSet::new();
        let mut visited = BTreeSet::new();
        let mut pending: Vec<BodyExpressionId> = roots.to_vec();
        while let Some(at) = pending.pop() {
            if !visited.insert(at) {
                continue;
            }
            let kind = &self.design.expression_node(at).kind;
            if let Some(declaration) = self.read_declaration(kind) {
                self.take(declaration, &mut found, &mut pending);
            }
            // the block of a template literal (`M { g: gain }`) is row 8, which carries no †: a param it reads is not structural
            if !matches!(kind, BodyExpressionKind::Struct { class: crate::pom::StructClass::Template(_), .. }) {
                pending.extend(BodyWalk::new(self.design).expression_children(kind));
            }
        }
        found
    }

    /// The declaration a path expression names.
    fn read_declaration(&self, kind: &BodyExpressionKind) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = kind else { return None };
        match self.design.path_node(*path).segments.last()?.resolution {
            PomResolution::Declaration(declaration) => Some(declaration),
            _ => None,
        }
    }

    /// Record `declaration` when it is a param, or follow the value it stands for when it is a `let`.
    fn take(&self, declaration: DeclarationId, found: &mut BTreeSet<DeclarationId>, pending: &mut Vec<BodyExpressionId>) {
        if matches!(self.design.declaration_data(declaration).kind, DeclarationKind::Param(_)) {
            found.insert(declaration);
        } else if let Some(value) = self.table.value_root(declaration) {
            pending.push(value);
        }
    }

    /// The params that decide whether each of `inputs`, an optional input of a core module, is given (row 15 †, §8.1.2): the
    /// params its variant tag reads as values on some path, evaluated over `types` with every param unknown and every branch
    /// past an unknown explored, each value input it reads standing for the tag its callers' arguments give. An input whose
    /// probe meets a form the evaluator does not apply is decided by every param it reads.
    pub(in crate::types) fn deciding_presence(&self, types: &crate::types::Types<'d>, inputs: &OptionalInputs) -> BTreeSet<DeclarationId> {
        let mut found = BTreeSet::new();
        if inputs.expressions.is_empty() {
            return found;
        }
        let mut engine = crate::elaboration::ConstEval::new(self.design, types);
        // the tag of each value input, settled once however many callers reach it
        let mut settled = InputTags::new();
        for input in &inputs.expressions {
            let tags = self.input_tags(&mut engine, *input, &inputs.arguments, &mut settled, 0);
            let deciding = crate::evaluation::Presence::over(&mut engine).deciding(*input, &tags);
            found.extend(deciding.params);
            if deciding.refused {
                found.extend(self.of_every(&[*input]));
            }
        }
        found
    }

    /// The tag each value input `expression` reads has, as its callers' arguments give it: one tag when every caller gives the
    /// same (one left out gives `None`), else the fault that leaves it unknown. `depth` bounds a chain of callers.
    fn input_tags(&self, engine: &mut crate::elaboration::ConstEval<'d, '_>, expression: BodyExpressionId, arguments: &BTreeMap<DeclarationId, Vec<Option<BodyExpressionId>>>, settled: &mut InputTags, depth: usize) -> InputTags {
        let mut tags = InputTags::new();
        if depth > Self::CALLER_CHAIN {
            return tags;
        }
        for input in self.design.inputs_read_in(expression) {
            if let Some(known) = settled.get(&input) {
                tags.insert(input, known.clone());
                continue;
            }
            let mut given: Vec<GivenInput> = Vec::new();
            for argument in arguments.get(&input).into_iter().flatten() {
                given.push(match argument {
                    None => GivenInput::left_out(),
                    Some(argument) => {
                        let callers = self.input_tags(engine, *argument, arguments, settled, depth + 1);
                        crate::evaluation::Presence::over(engine).settled(*argument, &crate::elaboration::Bindings::new(), &callers).as_given()
                    }
                });
            }
            let Some(first) = given.first().cloned() else { continue };
            let agreed = match given.iter().all(|other| other.tag == first.tag) {
                // the payload its callers give, when they all give one
                true => GivenInput { payload: first.payload.filter(|payload| given.iter().all(|other| other.payload.as_ref() == Some(payload))), tag: first.tag },
                false => GivenInput::unsettled(ConstFault::Dynamic { expression, what: "a value input its callers give different tags".to_string() }),
            };
            settled.insert(input, agreed.clone());
            tags.insert(input, agreed);
        }
        tags
    }
}
