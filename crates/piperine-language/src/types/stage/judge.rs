//! The judge of a position (Part I §3 rule 0, P4.3, Appendix B.2.1): one code per position. Each check site that types an
//! expression standing at a position of T1 records it (`PositionSites::note`); once every declaration is typed the judge asks
//! the stage inference the stage of each, and an expression later than its row admits is reported with the code of that row,
//! the message naming the chain of `let`s, functions and results it is read through. The same pass asks the one effect of
//! every row whose "Emits" is no (`effect.rs`).
//!
//! What a row adds to its data is a rule of its own under `rows/` (`RowRule`): the code of a clause of the row, or that the
//! row judges an excess written in place. Until a row's rule says so, an excess written in place is still judged by that
//! row's own check where it is typed, and the judge reports only the one it alone sees, an excess reached through a call. The
//! "Places" column needs no rule: each instance placed in a position whose cell is no is reported with the code of the cell,
//! else the code of the site.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::msl::Span;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, CallClass, DeclarationId, DeclarationKind, DesignDiagnostic, FileId, PomResolution};
use crate::types::check::Checker;
use crate::types::Callee;

use super::effect::EmissionJudge;
use super::content::ContentStage;
use super::inference::{StageCause, StageInference, StageTable};
use super::purity::{PureFunction, PurityRule};
use super::input_positions::InputPositions;
use super::rows::{DelayPresence, RowRules};
use super::structural_arguments::StructuralArguments;
use super::structural_sites::StructuralSites;
use super::{Admits, Emits, InstancePlacement, PositionRow, Stage, StageLink, POSITIONS};

/// One expression standing at a position of T1: its row, the code of the clause of the row it is, and the words that name the
/// position in a message.
#[derive(Debug, Clone, Copy)]
pub(in crate::types) struct PositionSite {
    /// The expression at the position, the root of what the position holds.
    pub(in crate::types) expression: BodyExpressionId,
    /// The row of T1 it stands at.
    pub(in crate::types) row: &'static PositionRow,
    /// The code of its clause of the row: the row's own, or another its cell names (`E0304` for the `where` of a module);
    /// `None` at a row that admits every stage and so reports no excess (a body `let`, the body of a `fn`), whose
    /// sites the judge still keeps for what they emit, place and pass on to the arguments of a call.
    pub(in crate::types) code: Option<&'static str>,
    /// The position in the words of a message (`the default of a param`); for the argument of a value input, the words of
    /// the callee's position that reads the input.
    pub(in crate::types) words: &'static str,
    /// The parameter declared `#[stage(S)]` the expression is the argument of (row 5): the words name it.
    pub(in crate::types) parameter: Option<DeclarationId>,
    /// The value input whose argument this is, when the position is one the callee reads through it (`input_positions.rs`).
    pub(in crate::types) input: Option<DeclarationId>,
    /// The value input of the module that holds the position which must be `None` at a call for this to be a position there:
    /// the `td` of a `delay` whose `max` is that input stands at row 15 only where the caller gives it `None`. Such a site is
    /// never judged where it is written, only through the arguments of a call (`input_positions.rs`).
    pub(in crate::types) when_none: Option<DeclarationId>,
    /// The `td` of the `delay` the expression is the `max` of: where a `max` whose presence only the run decides is said (§8.1.2).
    pub(in crate::types) sized_with: Option<BodyExpressionId>,
    /// The expression is itself a placement the check found where its row places none (a reaction body, a function body): the
    /// judge reports it with the code of the row's "Places" cell, whatever a rule of the row says.
    pub(in crate::types) placed: bool,
}

/// The positions a check records, each expression once, at the first position it is typed at.
#[derive(Debug, Default)]
pub(in crate::types) struct PositionSites {
    /// The site of each expression recorded.
    sites: BTreeMap<BodyExpressionId, PositionSite>,
    /// The expressions whose params are structural (§8.1.2): those at a † row, and the reads a row of T1 names that are no site
    /// of the judge (`structural.rs`). Kept after the judge has taken the sites.
    structural_roots: Vec<BodyExpressionId>,
    /// The const expressions a fold refused, with the code it gave: what the judge finds in one is the reason, said in its place.
    unfolded: BTreeMap<BodyExpressionId, &'static str>,
    /// The heads of the placements through a template, each a † row too: elaboration folds the template with what its block binds.
    template_heads: Vec<BodyExpressionId>,
    /// The values bound to params (row 8), which elaboration folds. Kept after the judge has taken the sites.
    bound_values: Vec<BodyExpressionId>,
    /// The argument each placement or call gave a value input, with the input: what a limited position of the callee reads
    /// through the input is judged at the argument (`input_positions.rs`), once every declaration is typed.
    given_inputs: Vec<JudgedInput>,
    /// The positions that hold only where a call gives some value input `None` (`PositionSite::when_none`), the callee's own and
    /// those a caller's argument took on: never judged themselves, they make an argument a position once a call is matched.
    conditional_sites: Vec<PositionSite>,
    /// The functions that MUST be pure (a `resolve`, §4 rule 8; a `count`, §8.5.6), judged once every declaration is typed (`purity.rs`).
    pure_functions: Vec<PureFunction>,
    /// The param whose default each row 7 expression is: a param read there is structural only when it is declared before that
    /// param (§8.1.2, "the default of a later param"), so the default of a param does not make the param itself structural.
    default_owners: BTreeMap<BodyExpressionId, DeclarationId>,
    /// The value inputs whose written default was refused (`E0311`): what a position of the callee reads through them is
    /// derived from that fault and not said again at a caller's argument.
    refused_inputs: BTreeSet<DeclarationId>,
    /// The events a guard or a reaction body reads, each the whole expression read: a call in one that places a `cross` or an `at` is
    /// judged once every call has its callee (§13 rule 10).
    reaction_events: BTreeSet<BodyExpressionId>,
}

/// What a placement gave one value input of its module: an argument, or nothing when it was left out.
#[derive(Debug, Clone, Copy)]
pub(in crate::types) struct JudgedInput {
    /// The placement, which tells the arguments of one call from those of another.
    pub(in crate::types) call: BodyExpressionId,
    /// The value input of the module.
    pub(in crate::types) input: DeclarationId,
    /// The argument given, `None` when the input was left out.
    pub(in crate::types) argument: Option<BodyExpressionId>,
}

impl PositionSites {
    /// Record that `expression` stands at the row `row` of T1, named `words`, with the row's own code, if it has one.
    pub(in crate::types) fn note(&mut self, expression: BodyExpressionId, row: u8, words: &'static str) {
        let position = Self::row(row);
        self.sites.entry(expression).or_insert(PositionSite { expression, row: position, code: position.code(), words, parameter: None, placed: false, input: None, when_none: None, sized_with: None });
    }

    /// Record that `expression` is the `max` of a `delay` whose `td` is `time`, at the row `row` of T1, named `words`: one whose
    /// presence the run decides is said at the `td` (§8.1.2).
    pub(in crate::types) fn note_sized_with(&mut self, expression: BodyExpressionId, row: u8, words: &'static str, time: Option<BodyExpressionId>) {
        self.note(expression, row, words);
        self.sites.entry(expression).and_modify(|site| site.sized_with = time);
    }

    /// Record that `expression` stands at the row `row` of T1, named `words`, as the clause of the row whose code is `code`.
    pub(in crate::types) fn note_clause(&mut self, expression: BodyExpressionId, row: u8, code: &'static str, words: &'static str) {
        let position = Self::row(row);
        debug_assert!(position.codes.contains(&code), "row {row} of T1 names no `{code}`");
        self.sites.entry(expression).or_insert(PositionSite { expression, row: position, code: Some(code), words, parameter: None, placed: false, input: None, when_none: None, sized_with: None });
    }

    /// Record that `expression` is the argument of `parameter`, declared `#[stage(S)]`, at `row`, the clause of row 5 for it.
    pub(in crate::types) fn note_staged(&mut self, expression: BodyExpressionId, row: &'static PositionRow, parameter: DeclarationId) {
        self.sites.entry(expression).or_insert(PositionSite { expression, row, code: row.code(), words: "the argument of a parameter", parameter: Some(parameter), placed: false, input: None, when_none: None, sized_with: None });
    }

    /// Record that `expression` stands at a † row of T1 without being a site of the judge (the count of an array repeat, row 1): a
    /// param it reads is structural.
    pub(in crate::types) fn note_structural_read(&mut self, expression: BodyExpressionId) {
        self.structural_roots.push(expression);
    }

    /// Record that a fold refused the const expression `expression` with `code`.
    pub(in crate::types) fn note_unfolded(&mut self, expression: BodyExpressionId, code: &'static str) {
        self.unfolded.insert(expression, code);
    }

    /// Record that `head` is the template at the head of a placement (row 4): a structural read.
    pub(in crate::types) fn note_template_head(&mut self, head: BodyExpressionId) {
        self.note_clause(head, 4, "E0362", "the template at the head of a placement");
        // an expression already at another position keeps it, and is a structural read all the same
        self.note_structural_read(head);
        self.template_heads.push(head);
    }

    /// Record that `index` names a node or an element of an array of carriers where one is named at elaboration, `words` (row 4).
    pub(in crate::types) fn note_chosen_index(&mut self, index: BodyExpressionId, words: &'static str) {
        self.note_clause(index, 4, "E0188", words);
        self.note_structural_read(index);
    }

    /// Record that `function`, the `resolve` of the `impl` written `head`, MUST be pure (§4 rule 8): the judge reports `E0203` when
    /// it reads the solve or emits.
    pub(in crate::types) fn note_pure_function(&mut self, function: DeclarationId, head: &str) {
        self.pure_functions.push(PureFunction { function, head: head.to_string(), rule: PurityRule::DrivesCombine });
    }

    /// Record that `function` is the `count` of the `impl InstanceMultiplicity` written `head` (§8.5.6): the judge reports `E0321` when
    /// it reads the solve or emits.
    pub(in crate::types) fn note_count(&mut self, function: DeclarationId, head: &str) {
        self.pure_functions.push(PureFunction { function, head: head.to_string(), rule: PurityRule::CopiesCounted });
    }

    /// Record that `default` is the default of the param `owner`.
    pub(in crate::types) fn note_default_owner(&mut self, default: BodyExpressionId, owner: DeclarationId) {
        self.default_owners.insert(default, owner);
    }

    /// The param whose default `expression` is, if it is one.
    pub(in crate::types) fn default_owner(&self, expression: BodyExpressionId) -> Option<DeclarationId> {
        self.default_owners.get(&expression).copied()
    }

    /// Record that the value input `input` was refused a default.
    pub(in crate::types) fn note_refused_input(&mut self, input: DeclarationId) {
        self.refused_inputs.insert(input);
    }

    /// Whether the value input `input` was refused a default.
    pub(super) fn is_refused_input(&self, input: DeclarationId) -> bool {
        self.refused_inputs.contains(&input)
    }

    /// Record that `argument` was given to the value input `input`.
    pub(in crate::types) fn note_given_input(&mut self, call: BodyExpressionId, input: DeclarationId, argument: Option<BodyExpressionId>) {
        self.given_inputs.push(JudgedInput { call, input, argument });
    }

    /// Record that `expression` stands at the row `row` of T1, named `words`, only where a caller gives the value input
    /// `condition` of its module `None`: the `td` of a `delay` whose `max` is that input (§14.6.2).
    pub(in crate::types) fn note_conditional(&mut self, expression: BodyExpressionId, row: u8, words: &'static str, condition: DeclarationId) {
        let position = Self::row(row);
        self.conditional_sites.push(PositionSite { expression, row: position, code: position.code(), words, parameter: None, placed: false, input: None, when_none: Some(condition), sized_with: None });
    }

    /// Every position recorded so far that a call can make of an argument: the unconditional sites and the conditional ones.
    pub(super) fn readable_sites(&self) -> impl Iterator<Item = &PositionSite> {
        self.sites.values().chain(self.conditional_sites.iter())
    }

    /// Make `argument`, given to the value input `input`, a conditional position like `read`, held where the caller's own value
    /// input `condition` is `None`; whether it is new.
    pub(super) fn note_conditional_argument(&mut self, argument: BodyExpressionId, input: DeclarationId, read: &PositionSite, condition: DeclarationId) -> bool {
        let known = self.conditional_sites.iter().any(|site| site.expression == argument && site.row.number == read.row.number && site.when_none == Some(condition));
        if !known {
            self.conditional_sites.push(PositionSite { expression: argument, row: read.row, code: read.code, words: read.words, parameter: read.parameter, placed: false, input: Some(input), when_none: Some(condition), sized_with: None });
        }
        !known
    }

    /// Make `argument`, given to the value input `input`, a position of the row of `read`, the limited position of the callee
    /// that reads the input, unless it already stands at a position that admits no more; whether it took the position. A
    /// position the argument took in its own place gives way: the callee's admits less.
    pub(super) fn note_input_argument(&mut self, argument: BodyExpressionId, input: DeclarationId, read: &PositionSite) -> bool {
        let limit = PositionJudge::limit(read.row);
        let existing = self.sites.get(&argument);
        if existing.is_some_and(|site| PositionJudge::limit(site.row).is_none_or(|known| limit.is_none_or(|limit| known <= limit))) {
            return false;
        }
        let placed = existing.is_some_and(|site| site.placed);
        self.sites.insert(argument, PositionSite { expression: argument, row: read.row, code: read.code, words: read.words, parameter: read.parameter, placed, input: Some(input), when_none: None, sized_with: None });
        true
    }

    /// What each placement or call gave each value input of its module, kept once the judge has matched the positions.
    pub(in crate::types) fn given_inputs(&self) -> &[JudgedInput] {
        &self.given_inputs
    }

    /// The expressions whose params are structural, in order of recording; the sites the judge took included.
    pub(in crate::types) fn structural_roots(&self) -> &[BodyExpressionId] {
        &self.structural_roots
    }

    /// The heads of the placements through a template, in order of recording.
    pub(in crate::types) fn template_heads(&self) -> &[BodyExpressionId] {
        &self.template_heads
    }

    /// The values bound to params, in order of expression.
    pub(in crate::types) fn bound_values(&self) -> &[BodyExpressionId] {
        &self.bound_values
    }

    /// Record that `expression`, a placement, stands at the row `row` of T1, named `words`, where the row places none; also when
    /// it is already a position of that row (a statement of the body that is the placement).
    pub(in crate::types) fn note_placement(&mut self, expression: BodyExpressionId, row: u8, words: &'static str) {
        let position = Self::row(row);
        self.sites.entry(expression).and_modify(|site| site.placed = true).or_insert(PositionSite { expression, row: position, code: position.code(), words, parameter: None, placed: true, input: None, when_none: None, sized_with: None });
    }

    /// Record that a guard or a reaction body reads the event `expression`.
    pub(in crate::types) fn note_reaction_event(&mut self, expression: BodyExpressionId) {
        self.reaction_events.insert(expression);
    }

    /// Whether `expression` is already recorded as a placement where none may be (a reaction body, row 22, or a function body,
    /// row 24): the judge reports it, wherever it is typed again.
    pub(in crate::types) fn holds_misplaced(&self, expression: BodyExpressionId) -> bool {
        self.sites.get(&expression).is_some_and(|site| matches!(site.row.number, 22 | 24))
    }

    /// The row numbered `number` of T1 (rows are numbered from 1, in order).
    fn row(number: u8) -> &'static PositionRow {
        let row = PositionRow::numbered(number);
        debug_assert_eq!(row.number, number, "the rows of T1 are numbered in order");
        row
    }
}

/// How what exceeds a position reaches it: the parts of its expression later than the row admits, followed down to what
/// sets their stage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct StageReach {
    /// The expression that reads an excess through a call: of a function's body, a closure, a module's result, an `impl`
    /// function of a module type included; `None` when no excess is read through one.
    call: Option<BodyExpressionId>,
    /// Some excess is written in the position, or read through a `let` whose value is: the row's own check sees it where it is
    /// typed. One read through a `const` is neither, since the `const` is judged where it is written (row 1).
    written: bool,
}

/// The judge of every position a check recorded: the stage against what the row admits, and the effect against its
/// "Emits" column.
pub(in crate::types) struct PositionJudge<'c, 'd> {
    /// The check whose positions are judged and whose diagnostics take the findings.
    checker: &'c mut Checker<'d>,
    /// The expressions already reported at their position: a value read through a `let` whose value is one of these is the
    /// same fault, said once where the value is bound and not again where it is read.
    reported_values: BTreeSet<BodyExpressionId>,
    /// The placements already reported: one stands in every position written around it, and is one fault.
    reported_placements: BTreeSet<BodyExpressionId>,
    /// The const expressions a fold refused, with the code it gave.
    unfolded: BTreeMap<BodyExpressionId, &'static str>,
}

impl<'c, 'd> PositionJudge<'c, 'd> {
    /// A judge over `checker`, after every declaration is typed.
    pub(in crate::types) fn new(checker: &'c mut Checker<'d>) -> Self {
        PositionJudge { checker, reported_values: BTreeSet::new(), reported_placements: BTreeSet::new(), unfolded: BTreeMap::new() }
    }

    /// Judge every recorded position: the code of its row for an expression later than the row admits, `E0601` for one
    /// that emits where the row does not.
    pub(in crate::types) fn judge(&mut self) {
        let given = std::mem::take(&mut self.checker.state.positions.given_inputs);
        let state = &mut self.checker.state;
        InputPositions::new(state.design, state.analog.bindings(), &state.result.expressions, &state.result.callees).note_arguments(&mut state.positions, &given);
        for count in StructuralSites::new(state.design, &state.result, &given).trip_counts() {
            state.positions.note(count, 18, "the trip count of a loop whose body places or contributes");
        }
        let mut taken = std::mem::take(&mut self.checker.state.positions);
        let pure_functions = std::mem::take(&mut taken.pure_functions);
        let mut roots = std::mem::take(&mut taken.structural_roots);
        roots.extend(taken.sites.values().filter(|site| site.row.structural).map(|site| site.expression));
        // an argument stands where the parameter it is given to is read (rows 4 and 18)
        let choosing = taken.sites.values().filter(|site| matches!(site.row.number, 4 | 18)).map(|site| site.expression).collect();
        let state = &mut self.checker.state;
        let through = StructuralArguments::read_by(state.design, &state.result, state.analog.bindings(), choosing);
        roots.extend(through.arguments);
        state.result.structural_arguments = through.parameters;
        self.checker.state.positions.structural_roots = roots;
        self.checker.state.positions.template_heads = std::mem::take(&mut taken.template_heads);
        self.checker.state.positions.bound_values = taken.sites.values().filter(|site| site.row.number == 8).map(|site| site.expression).collect();
        self.checker.state.positions.default_owners = std::mem::take(&mut taken.default_owners);
        // kept for the reads of whether a `max` is given, which follow a value input to the arguments (`structural_sites.rs`)
        self.checker.state.positions.given_inputs = given;
        let reaction_events = std::mem::take(&mut taken.reaction_events);
        self.unfolded = std::mem::take(&mut taken.unfolded);
        let mut sites: Vec<PositionSite> = taken.sites.into_values().collect();
        sites.sort_by_key(|site| {
            let span = self.checker.state.design.expression_node(site.expression).span;
            (span.start, std::cmp::Reverse(span.end))
        });
        if sites.is_empty() && pure_functions.is_empty() {
            return;
        }
        let state = &self.checker.state;
        let judged: Vec<BodyExpressionId> = sites.iter().map(|site| site.expression).chain(pure_functions.iter().flat_map(|pure| pure.roots(state.design))).collect();
        let table = StageInference::new(state.design, &state.result, state.analog.bindings()).of_every(judged);
        self.judge_purity(&table, &pure_functions);
        // the outer position first: an excess inside a position of the same row that already reported it is the same fault, said once
        // (a closure literal is a position of its own, row 24: what it holds is never covered by the statement around it)
        let mut reported: Vec<(FileId, (u8, Admits), Span, BodyExpressionId)> = Vec::new();
        for site in &sites {
            let span = self.checker.state.design.expression_node(site.expression).span;
            let file = self.checker.file_of_expression(site.expression);
            let covered = reported.iter().any(|(reported_file, row, outer, root)| {
                *reported_file == file && *row == (site.row.number, site.row.admits) && outer.start <= span.start && span.end <= outer.end && self.reaches_outside_closures(*root, site.expression)
            });
            if !self.in_place_of_the_fold(site, |judge| judge.judge_placements(site)) && !covered && self.judge_stage(&table, site, &sites) {
                reported.push((file, (site.row.number, site.row.admits), span, site.expression));
                self.reported_values.insert(site.expression);
            }
            if site.row.emits == Emits::No {
                self.judge_effect(&table, site);
            }
        }
        self.judge_reaction_events(&reaction_events);
    }

    /// Judges the effect of what stands at `site`. An `emit` in an expression no later than its row admits is why it does not fold;
    /// one that is later too has both faults.
    fn judge_effect(&mut self, table: &StageTable, site: &PositionSite) {
        let stage = ContentStage::new(table).of(site.expression);
        if Self::limit(site.row).zip(stage).is_some_and(|(limit, stage)| stage > limit) {
            return self.judge_emission(table, site);
        }
        self.in_place_of_the_fold(site, |judge| {
            judge.judge_emission(table, site);
            judge.emission_said_inside(site)
        });
    }

    /// Runs `judge` on `site` with what a fold said of its expression taken back, and says it again unless `judge` found the reason,
    /// which it returns: one fault is said once.
    fn in_place_of_the_fold(&mut self, site: &PositionSite, judge: impl FnOnce(&mut Self) -> bool) -> bool {
        let withdrawn = self.withdraw_fold(site);
        let found = judge(self);
        if !found {
            for fault in withdrawn {
                self.checker.report(fault.file, fault.diagnostic);
            }
        }
        found
    }

    /// Takes back what a fold said of the expression of `site`, or of the part of it that it folds.
    fn withdraw_fold(&mut self, site: &PositionSite) -> Vec<DesignDiagnostic> {
        if self.unfolded.is_empty() {
            return Vec::new();
        }
        let file = self.checker.file_of_expression(site.expression);
        let outer = self.checker.state.design.expression_node(site.expression).span;
        let mut withdrawn = Vec::new();
        for (expression, code) in &self.unfolded {
            let span = self.checker.state.design.expression_node(*expression).span;
            if self.checker.file_of_expression(*expression) == file && outer.start <= span.start && span.end <= outer.end {
                withdrawn.extend(self.checker.state.diagnostics.withdraw(file, code, span));
            }
        }
        withdrawn
    }

    /// Whether an `E0601` stands inside the expression of `site`.
    fn emission_said_inside(&self, site: &PositionSite) -> bool {
        let file = self.checker.file_of_expression(site.expression);
        let span = self.checker.state.design.expression_node(site.expression).span;
        self.checker.state.diagnostics.list.iter().any(|found| {
            let primary = found.diagnostic.span();
            found.file == file && found.diagnostic.code == EmissionJudge::OUT_OF_PLACE && span.start <= primary.start && primary.end <= span.end
        })
    }

    /// `E0601` for an `emit` the expression of `site` reaches, and, at a row whose reader calls what stands there, for one a function
    /// value it holds reaches, unless the position around it said so.
    fn judge_emission(&mut self, table: &StageTable, site: &PositionSite) {
        let called = RowRules::of(site.row.number).any(|rule| rule.calls_content()) && !self.emission_said_around(site);
        let mut judge = EmissionJudge::new(self.checker, table);
        judge.judge_site(site.expression);
        if called {
            judge.judge_called_content(site.expression);
        }
    }

    /// Whether an `E0601` already stands at an expression written around the one of `site`.
    fn emission_said_around(&self, site: &PositionSite) -> bool {
        let file = self.checker.file_of_expression(site.expression);
        let span = self.checker.state.design.expression_node(site.expression).span;
        self.checker.state.diagnostics.list.iter().any(|found| found.file == file && found.diagnostic.code == EmissionJudge::OUT_OF_PLACE && found.diagnostic.primary.0.start <= span.start && span.end <= found.diagnostic.primary.0.end)
    }

    /// Whether `inner` is written in `outer` without a closure literal between them: a closure's body is a position of its own
    /// (row 24), so a fault there is not the fault `outer` said.
    fn reaches_outside_closures(&self, outer: BodyExpressionId, inner: BodyExpressionId) -> bool {
        let design = self.checker.state.design;
        let walk = BodyWalk::new(design);
        let mut pending = vec![outer];
        let mut visited = BTreeSet::new();
        while let Some(at) = pending.pop() {
            if at == inner {
                return true;
            }
            if !visited.insert(at) {
                continue;
            }
            let kind = &design.expression_node(at).kind;
            if at == outer || !matches!(kind, BodyExpressionKind::Closure { .. }) {
                pending.extend(walk.expression_children(kind));
            }
        }
        false
    }

    /// The code of its rule (`PurityRule`) for each of `pure_functions` that reads the solve or emits.
    fn judge_purity(&mut self, table: &StageTable, pure_functions: &[PureFunction]) {
        for pure in pure_functions {
            let design = self.checker.state.design;
            let Some(reason) = pure.reason_to_refuse(design, table) else { continue };
            let data = design.declaration_data(pure.function);
            self.checker.coded(data.file, pure.rule.code(), data.span, pure.rule.message(&pure.head, &reason), pure.rule.label());
        }
    }

    /// Report each instance placed in the expression of `site`, written there, when the "Places" cell of the row is no: the code
    /// the cell names, else the site's. A placement in a closure literal is a position of its own (row 24). Whether any was found:
    /// such an expression is not judged again for its stage, the placement being the fault. A row that admits what the call
    /// site admits holds an `at` its call places (§13 rule 10), so there the placements are those the check recorded.
    fn judge_placements(&mut self, site: &PositionSite) -> bool {
        let code = match site.row.places {
            InstancePlacement::Refused(code, _) => Some(code),
            InstancePlacement::No => site.code,
            InstancePlacement::Allowed | InstancePlacement::NotApplicable => None,
        };
        let Some(code) = code.filter(|_| site.placed || site.row.admits != Admits::CallSite) else { return false };
        let placed = if site.placed { self.placed_here(site.expression) } else { self.placements_in(site.expression) };
        for (expression, name) in &placed {
            if self.reported_placements.insert(*expression) {
                let message = format!("`{name}` is placed in {}, which admits no instance (Appendix B.2.1, row {})", self.site_words(site), site.row.number);
                self.report_placement(*expression, code, message);
            }
        }
        !placed.is_empty()
    }

    /// `E0350` for each call, in an event a guard or a reaction body reads, that places an `at` there: one a `fn` with an `Event`
    /// result places where it is called (§13 rule 10), and one written as an operand, unless its position reported it.
    fn judge_reaction_events(&mut self, reaction_events: &BTreeSet<BodyExpressionId>) {
        let sources = self.checker.state.result.event_sources();
        let placed: BTreeSet<BodyExpressionId> = reaction_events.iter().flat_map(|read| sources.placed_in(*read)).collect();
        for call in placed {
            if self.reported_placements.insert(call) {
                let message = "this call places an `at` in the guard or the body of a reaction, which admits no instance (§13 rule 10, Appendix B.2.1, row 22)".to_string();
                self.report_placement(call, "E0350", message);
            }
        }
    }

    /// Reports the placement `placement` with `code`.
    fn report_placement(&mut self, placement: BodyExpressionId, code: &'static str, message: String) {
        let file = self.checker.file_of_expression(placement);
        let span = self.checker.state.design.expression_node(placement).span;
        self.checker.coded(file, code, span, message, "an instance where none may be placed");
    }

    /// The placement `expression` is itself, with the name of the module it places.
    fn placed_here(&self, expression: BodyExpressionId) -> Vec<(BodyExpressionId, String)> {
        let kind = &self.checker.state.design.expression_node(expression).kind;
        self.placed_module(expression, kind).map(|module| (expression, self.declaration_name(module))).into_iter().collect()
    }

    /// The placements written in `root`, each with the name of the module it places, not entering a closure literal.
    fn placements_in(&self, root: BodyExpressionId) -> Vec<(BodyExpressionId, String)> {
        let design = self.checker.state.design;
        let mut found = Vec::new();
        let mut pending = vec![root];
        while let Some(at) = pending.pop() {
            let kind = &design.expression_node(at).kind;
            if matches!(kind, BodyExpressionKind::Closure { .. }) {
                continue;
            }
            if let Some(module) = self.placed_module(at, kind) {
                found.push((at, self.declaration_name(module)));
            }
            pending.extend(BodyWalk::new(design).expression_children(kind));
        }
        found.sort();
        found
    }

    /// The module a call places: the one the check recorded for it (a placement refused where it stands, through a template
    /// value too), the one the POM classifies it as, or the intrinsic module its callee names.
    fn placed_module(&self, at: BodyExpressionId, kind: &BodyExpressionKind) -> Option<DeclarationId> {
        let design = self.checker.state.design;
        if let Some(Callee::Module(module)) = self.checker.state.result.callees.get(&at) {
            return Some(*module);
        }
        let BodyExpressionKind::Call { callee, class, .. } = kind else { return None };
        if let CallClass::Instance { module: Some(module), .. } = class {
            return Some(*module);
        }
        let BodyExpressionKind::Path(path) = &design.expression_node(*callee).kind else { return None };
        match design.path_node(*path).segments.last()?.resolution {
            PomResolution::Declaration(module) if matches!(design.declaration_data(module).kind, DeclarationKind::Module(_)) => Some(module),
            _ => None,
        }
    }

    /// The code of the row of `site` when its expression is later than the row admits and the judge is the one to say so;
    /// whether it reported. What stands at a position is judged by its content stage (`content.rs`): the stage of an
    /// expression, and for a function value what its call reads; `sites` are every position recorded, for an excess that
    /// a position nested in this one says.
    fn judge_stage(&mut self, table: &StageTable, site: &PositionSite, sites: &[PositionSite]) -> bool {
        let content = ContentStage::new(table);
        let (Some(limit), Some(stage)) = (Self::limit(site.row), content.of(site.expression)) else { return false };
        if stage <= limit || RowRules::of(site.row.number).any(|rule| !rule.judges_stage()) {
            return false;
        }
        let judges_written = RowRules::of(site.row.number).any(|rule| rule.judges_written());
        let chain = if table.stage(site.expression).is_some_and(|own| own <= limit) {
            let chain = content.chain(site.expression);
            if !self.held_reaches(&chain, judges_written, site, sites, table) {
                return false;
            }
            chain
        } else {
            let reach = self.reach(table, site.expression, limit);
            if reach.call.is_none() && !(reach.written && judges_written) {
                return false;
            }
            self.chain_left(table, site.expression, limit)
        };
        if self.already_said(site) {
            return false;
        }
        if self.judge_presence(table, site, limit) {
            return true;
        }
        // a row with no code admits `linearized`, the last stage, so no expression exceeds it
        let Some(code) = RowRules::of(site.row.number).find_map(|rule| rule.code(site, stage)).or(site.code) else { return false };
        let structural = if site.row.structural { " (a param read there is structural)" } else { "" };
        let message = format!(
            "{} admits at most `{}`{structural}, and this expression is `{}`: {} (Appendix B.2.1, row {})",
            self.position_words(site),
            Self::admitted(site.row).spelling(),
            stage.spelling(),
            self.chain_text(&chain),
            site.row.number
        );
        let file = self.checker.file_of_expression(site.expression);
        let span = self.checker.state.design.expression_node(site.expression).span;
        self.checker.coded(file, code, span, message, "later than its position admits");
        true
    }

    /// Whether the judge says an excess of the content of `site` that only a call of a function value it holds reads, whose
    /// `chain` is given: always when it is read through a function or a module, never through a `const` (judged where it is
    /// written, row 1), and when it is written in the value or a `let` it reads only once the row judges what is written, and
    /// unless a position nested in this one (the body of a closure, row 24) already says the leaf.
    fn held_reaches(&self, chain: &[StageLink], judges_written: bool, site: &PositionSite, sites: &[PositionSite], table: &StageTable) -> bool {
        let design = self.checker.state.design;
        for link in chain {
            match link {
                StageLink::Through(declaration) => match design.declaration_data(*declaration).kind {
                    DeclarationKind::Fn(_) | DeclarationKind::Module(_) => return true,
                    DeclarationKind::Const(_) => return false,
                    _ => {}
                },
                StageLink::Leaf { expression, .. } => return judges_written && !self.said_inside(*expression, site, sites, table),
            }
        }
        false
    }

    /// Whether a position recorded inside `site`'s expression, and around `leaf`, is itself later than its row admits: the
    /// excess is that position's fault, said there once.
    fn said_inside(&self, leaf: BodyExpressionId, site: &PositionSite, sites: &[PositionSite], table: &StageTable) -> bool {
        let content = ContentStage::new(table);
        let encloses = |outer: BodyExpressionId, inner: BodyExpressionId| {
            let (outer_span, inner_span) = (self.checker.state.design.expression_node(outer).span, self.checker.state.design.expression_node(inner).span);
            self.checker.file_of_expression(outer) == self.checker.file_of_expression(inner) && outer_span.start <= inner_span.start && inner_span.end <= outer_span.end
        };
        sites.iter().any(|nested| {
            nested.expression != site.expression
                && encloses(site.expression, nested.expression)
                && encloses(nested.expression, leaf)
                && Self::limit(nested.row).zip(content.of(nested.expression)).is_some_and(|(limit, stage)| stage > limit)
        })
    }

    /// Whether a check where the expression of `site` is typed already reported a fault inside it with the code of a fold
    /// (`E0188` for a const generic argument, the site's own code for a width the checker could not fold): the same fault, said once.
    fn already_said(&self, site: &PositionSite) -> bool {
        let file = self.checker.file_of_expression(site.expression);
        let span = self.checker.state.design.expression_node(site.expression).span;
        // the code of row 1 or of the site's own row, which a fold that finds a constant not constant says
        let fold = POSITIONS[0].code();
        self.checker.state.diagnostics.list.iter().any(|found| found.file == file && (Some(found.diagnostic.code.as_ref()) == fold || Some(found.diagnostic.code.as_ref()) == site.code) && span.start <= found.diagnostic.primary.0.start && found.diagnostic.primary.0.end <= span.end)
    }

    /// The position of `site` in words: its own, or for the argument of a value input the callee reads at a position, that
    /// position named through the input (`` the argument of the value input `tt`, read as the argument of the parameter `ttol` ``).
    fn position_words(&self, site: &PositionSite) -> String {
        match site.input {
            Some(input) => format!("the argument of the value input `{}`, read as {} in the callee,", self.declaration_name(input), self.site_words(site)),
            None => self.site_words(site),
        }
    }

    /// The words of the position of `site` itself: the parameter's declared name at row 5, else the site's own.
    fn site_words(&self, site: &PositionSite) -> String {
        match site.parameter {
            Some(parameter) => format!("the argument of the parameter `{}`", self.declaration_name(parameter)),
            None => site.words.to_string(),
        }
    }

    /// Reports `E0452` at the `td` of the `delay` whose `max` stands at `site`, when what decides whether the `max` is given is later
    /// than `limit`: a choice of structure that is not settled before the run (§8.1.2), whatever the `max` holds. Whether it reported.
    fn judge_presence(&mut self, table: &StageTable, site: &PositionSite, limit: Stage) -> bool {
        let Some(time) = site.sized_with else { return false };
        let state = &self.checker.state;
        let Some(decider) = DelayPresence::new(state.design, state.analog.bindings(), (&state.result.expressions, &state.result.callees), (table, limit)).later_decider(site.expression) else { return false };
        let chain = self.chain_text(&self.chain_left(table, decider, limit));
        let message = format!("whether the `max` of this `delay` is given is not settled before the run: {chain}; whether a `max` is given is decided at elaboration (§8.1.2, §14.6.2; Appendix B.2.1, row 15)");
        let file = self.checker.file_of_expression(time);
        let span = self.checker.state.design.expression_node(time).span;
        self.checker.coded(file, "E0452", span, message, "whether the `max` is given is not settled before the run");
        true
    }

    /// The latest stage the "Admits" cell of `row` writes; `const` for a row that admits a reference.
    fn admitted(row: &PositionRow) -> Stage {
        match row.admits {
            Admits::Stage(stage) => stage,
            Admits::CallSite => Stage::Linearized,
            Admits::Reference => Stage::Const,
            // no site stands at it: its clauses admit one stage each
            Admits::Declared => Stage::Const,
        }
    }

    /// The latest stage the judge lets stand at `row`; `None` for a row that admits a reference, whose value is never read. A
    /// param read at a row marked † is structural (§8.1.2), so such a row lets a param stand.
    pub(super) fn limit(row: &PositionRow) -> Option<Stage> {
        if row.admits == Admits::Reference {
            return None;
        }
        let admitted = Self::admitted(row);
        Some(if row.structural { admitted.latest(Stage::Param) } else { admitted })
    }

    /// How what is later than `limit` in `root` reaches it: every part later than `limit` is followed to what sets its stage
    /// (a `let` read through leads to its value), and the walk ends at the first one read through a call: of a function, of
    /// a module, or of a function value called or given to a call.
    fn reach(&self, table: &StageTable, root: BodyExpressionId, limit: Stage) -> StageReach {
        let design = self.checker.state.design;
        let mut reach = StageReach::default();
        let mut pending = vec![root];
        let mut visited = BTreeSet::new();
        while let Some(at) = pending.pop() {
            if !visited.insert(at) || table.stage(at).is_none_or(|stage| stage <= limit) {
                continue;
            }
            match table.cause(at) {
                // a function value a `const` holds, called or given to a call: the `const` is judged where it is written (row 1), so
                // the call that reads it is the same fault, said there
                Some(StageCause::Calls(..)) if self.through_const(&table.chain(at)) => {}
                Some(StageCause::Calls(..)) => return StageReach { call: Some(at), ..reach },
                Some(StageCause::Through(declaration, _)) if matches!(design.declaration_data(declaration).kind, DeclarationKind::Fn(_) | DeclarationKind::Module(_)) => return StageReach { call: Some(at), ..reach },
                Some(StageCause::Through(declaration, _)) if matches!(design.declaration_data(declaration).kind, DeclarationKind::Const(_)) => {}
                Some(StageCause::Through(declaration, _)) => match table.value_root(declaration) {
                    Some(value) if self.reported_values.contains(&value) => {}
                    Some(value) => pending.push(value),
                    None => reach.written = true,
                },
                Some(StageCause::Declared(_)) => reach.written = true,
                Some(StageCause::Part(_) | StageCause::Body(_) | StageCause::Holds(..) | StageCause::Held(..) | StageCause::Nothing) | None => {}
            }
            pending.extend(BodyWalk::new(design).expression_children(&design.expression_node(at).kind));
        }
        reach
    }

    /// The chain from `root` to what is later than `limit` in it and not said yet: the table's own, unless that reads through
    /// a `let` already reported, when it is the chain of the first later part that does not.
    fn chain_left(&self, table: &StageTable, root: BodyExpressionId, limit: Stage) -> Vec<StageLink> {
        let chain = table.chain(root);
        if !self.through_reported(table, &chain) {
            return chain;
        }
        let design = self.checker.state.design;
        let walk = BodyWalk::new(design);
        let mut pending = VecDeque::from(walk.expression_children(&design.expression_node(root).kind));
        while let Some(at) = pending.pop_front() {
            if table.stage(at).is_none_or(|stage| stage <= limit) {
                continue;
            }
            let left = table.chain(at);
            if !left.is_empty() && !self.through_reported(table, &left) {
                return left;
            }
            pending.extend(walk.expression_children(&design.expression_node(at).kind));
        }
        chain
    }

    /// Whether `chain` is read through a `let` whose value was reported at its own position.
    fn through_reported(&self, table: &StageTable, chain: &[StageLink]) -> bool {
        chain.iter().any(|link| matches!(link, StageLink::Through(declaration) if table.value_root(*declaration).is_some_and(|value| self.reported_values.contains(&value))))
    }

    /// Whether `chain` is read through a `const`.
    fn through_const(&self, chain: &[StageLink]) -> bool {
        let design = self.checker.state.design;
        chain.iter().any(|link| matches!(link, StageLink::Through(declaration) if matches!(design.declaration_data(*declaration).kind, DeclarationKind::Const(_))))
    }

    /// The chain in words: what sets the stage and what it is read through, as `` it reads `now` through `later` then `clock` ``.
    fn chain_text(&self, chain: &[StageLink]) -> String {
        let mut through = Vec::new();
        let mut leaf = None;
        for link in chain {
            match link {
                StageLink::Through(declaration) => through.push(format!("`{}`", self.declaration_name(*declaration))),
                StageLink::Leaf { declaration, .. } => leaf = Some(self.declaration_name(*declaration)),
            }
        }
        let read = leaf.map_or_else(|| "it reads a later value".to_string(), |name| format!("it reads `{name}`"));
        if through.is_empty() { read } else { format!("{read} through {}", through.join(" then ")) }
    }

    /// The name `declaration` is written with, empty for an anonymous one.
    fn declaration_name(&self, declaration: DeclarationId) -> String {
        self.checker.state.design.declaration_data(declaration).name.as_ref().map_or_else(String::new, |name| name.text.clone())
    }
}
