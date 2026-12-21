//! The judge of a position (Part I §3 rule 0, P4.3, Appendix B.2.1): one code per position. Each check site that types an
//! expression standing at a position of T1 records it (`PositionSites::note`); once every declaration is typed the judge asks
//! the stage inference the stage of each, and an expression later than its row admits is reported with the code of that row,
//! the message naming the chain of `let`s, functions and results it is read through. The same pass asks the one effect of
//! every row whose "Emits" is no (`effect.rs`).
//!
//! What a row adds to its data is a rule of its own under `rows/` (`RowRule`): the code of a clause of the row, or that the
//! row judges an excess written in place. Until a row's rule says so, an excess written in place is still judged by that
//! row's own check where it is typed, and the judge reports only the one it alone sees, an excess reached through a call. The
//! "Places" column is read the same way: a row whose rule says `judges_placements` has each instance placed in its position
//! reported with the code of its cell.

use std::collections::{BTreeMap, BTreeSet};

use crate::msl::Span;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, CallClass, DeclarationId, DeclarationKind, FileId, PomResolution};
use crate::types::check::Checker;
use crate::types::Callee;

use super::effect::EmissionJudge;
use super::content::ContentStage;
use super::inference::{StageCause, StageInference, StageTable};
use super::rows::RowRules;
use super::{Admits, Emits, InstancePlacement, PositionRow, Stage, StageLink, POSITIONS};

/// One expression standing at a position of T1: its row, the code of the clause of the row it is, and the words that name the
/// position in a message.
#[derive(Debug, Clone, Copy)]
pub(in crate::types) struct PositionSite {
    /// The expression at the position, the root of what the position holds.
    pub(in crate::types) expression: BodyExpressionId,
    /// The row of T1 it stands at.
    pub(in crate::types) row: &'static PositionRow,
    /// The code of its clause of the row: the row's own, or another its cell names (`E0304` for the `where` of a module).
    pub(in crate::types) code: &'static str,
    /// The position in the words of a message (`the default of a param`).
    pub(in crate::types) words: &'static str,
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
    /// The value inputs of a module that the argument of an `at` in its body reads: the argument a caller gives one is a
    /// position of row 14 as well (§13 rule 11).
    time_inputs: BTreeSet<DeclarationId>,
    /// The argument each placement or call gave a value input, with the input: the callee may be typed after its caller, so
    /// which of them an `at` reads is known only once every declaration is typed.
    given_inputs: Vec<(DeclarationId, BodyExpressionId)>,
}

impl PositionSites {
    /// Record that `expression` stands at the row `row` of T1, named `words`, with the row's own code.
    pub(in crate::types) fn note(&mut self, expression: BodyExpressionId, row: u8, words: &'static str) {
        let position = Self::row(row);
        if let Some(code) = position.code() {
            self.note_clause(expression, row, code, words);
        }
    }

    /// Record that `expression` stands at the row `row` of T1, named `words`, as the clause of the row whose code is `code`.
    pub(in crate::types) fn note_clause(&mut self, expression: BodyExpressionId, row: u8, code: &'static str, words: &'static str) {
        let position = Self::row(row);
        debug_assert!(position.codes.contains(&code), "row {row} of T1 names no `{code}`");
        self.sites.entry(expression).or_insert(PositionSite { expression, row: position, code, words, placed: false });
    }

    /// Record that `expression` stands at a † row of T1 without being a site of the judge (the template at the head of a
    /// placement, row 4): a param it reads is structural.
    pub(in crate::types) fn note_structural_read(&mut self, expression: BodyExpressionId) {
        self.structural_roots.push(expression);
    }

    /// Record that the argument of an `at` reads the port `input`.
    pub(in crate::types) fn note_time_input(&mut self, input: DeclarationId) {
        self.time_inputs.insert(input);
    }

    /// Record that `argument` was given to the value input `input`.
    pub(in crate::types) fn note_given_input(&mut self, input: DeclarationId, argument: BodyExpressionId) {
        self.given_inputs.push((input, argument));
    }

    /// Make a position of row 14 of each argument given to a value input that an `at` of its module reads.
    fn note_time_arguments(&mut self) {
        for (input, argument) in std::mem::take(&mut self.given_inputs) {
            if self.time_inputs.contains(&input) {
                // row 14 admits less than the row 20 the argument of a value input already stands at, so it takes the place
                self.sites.remove(&argument);
                self.note(argument, 14, "the argument of a value input an `at` of the callee reads");
            }
        }
    }

    /// The expressions whose params are structural, in order of recording; the sites the judge took included.
    pub(in crate::types) fn structural_roots(&self) -> &[BodyExpressionId] {
        &self.structural_roots
    }

    /// Record that `expression`, a placement, stands at the row `row` of T1, named `words`, where the row places none; also when
    /// it is already a position of that row (a statement of the body that is the placement).
    pub(in crate::types) fn note_placement(&mut self, expression: BodyExpressionId, row: u8, words: &'static str) {
        let position = Self::row(row);
        if let Some(code) = position.code() {
            self.sites.entry(expression).and_modify(|site| site.placed = true).or_insert(PositionSite { expression, row: position, code, words, placed: true });
        }
    }

    /// Whether `expression` is already recorded as a placement where none may be (a reaction body, row 22, or a function body,
    /// row 24): the judge reports it, wherever it is typed again.
    pub(in crate::types) fn holds_misplaced(&self, expression: BodyExpressionId) -> bool {
        self.sites.get(&expression).is_some_and(|site| matches!(site.row.number, 22 | 24))
    }

    /// The row numbered `number` of T1 (rows are numbered from 1, in order).
    fn row(number: u8) -> &'static PositionRow {
        let row = &POSITIONS[usize::from(number) - 1];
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
}

impl<'c, 'd> PositionJudge<'c, 'd> {
    /// A judge over `checker`, after every declaration is typed.
    pub(in crate::types) fn new(checker: &'c mut Checker<'d>) -> Self {
        PositionJudge { checker, reported_values: BTreeSet::new() }
    }

    /// Judge every recorded position: the code of its row for an expression later than the row admits, `E0601` for one
    /// that emits where the row does not.
    pub(in crate::types) fn judge(&mut self) {
        self.checker.state.positions.note_time_arguments();
        let mut taken = std::mem::take(&mut self.checker.state.positions);
        let mut roots = std::mem::take(&mut taken.structural_roots);
        roots.extend(taken.sites.values().filter(|site| site.row.structural).map(|site| site.expression));
        self.checker.state.positions.structural_roots = roots;
        self.checker.state.positions.time_inputs = std::mem::take(&mut taken.time_inputs);
        let mut sites: Vec<PositionSite> = taken.sites.into_values().collect();
        sites.sort_by_key(|site| {
            let span = self.checker.state.design.expression_node(site.expression).span;
            (span.start, std::cmp::Reverse(span.end))
        });
        if sites.is_empty() {
            return;
        }
        let state = &self.checker.state;
        let table = StageInference::new(state.design, &state.result, state.analog.bindings()).of_every(sites.iter().map(|site| site.expression));
        // the outer position first: an excess inside a position of the same row that already reported it is the same fault, said once
        let mut reported: Vec<(FileId, u8, Span)> = Vec::new();
        for site in &sites {
            let span = self.checker.state.design.expression_node(site.expression).span;
            let file = self.checker.file_of_expression(site.expression);
            let covered = reported.iter().any(|(reported_file, row, outer)| *reported_file == file && *row == site.row.number && outer.start <= span.start && span.end <= outer.end);
            if !self.judge_placements(site) && !covered && self.judge_stage(&table, site, &sites) {
                reported.push((file, site.row.number, span));
                self.reported_values.insert(site.expression);
            }
            if site.row.emits == Emits::No {
                EmissionJudge::new(self.checker, &table).judge_site(site.expression);
            }
        }
    }

    /// Report each instance placed in the expression of `site`, written there, when the row refuses placements and a rule
    /// of the row says the judge is the one to say so: the code the "Places" cell names, else the row's own. A placement in
    /// a closure literal is a position of its own (row 24). Whether any was found: such an expression is not judged again for its
    /// stage, the placement being the fault.
    fn judge_placements(&mut self, site: &PositionSite) -> bool {
        if !site.placed && !RowRules::of(site.row.number).any(|rule| rule.judges_placements()) {
            return false;
        }
        let code = match site.row.places {
            InstancePlacement::Refused(code, _) => code,
            InstancePlacement::No => site.code,
            InstancePlacement::Allowed | InstancePlacement::NotApplicable => return false,
        };
        let placed = if site.placed { self.placed_here(site.expression) } else { self.placements_in(site.expression) };
        for (expression, name) in &placed {
            let message = format!("`{name}` is placed in {}, which admits no instance (Appendix B.2.1, row {})", site.words, site.row.number);
            let file = self.checker.file_of_expression(*expression);
            let span = self.checker.state.design.expression_node(*expression).span;
            self.checker.coded(file, code, span, message, "an instance where none may be placed");
        }
        !placed.is_empty()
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
        if stage <= limit {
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
            table.chain(reach.call.unwrap_or(site.expression))
        };
        if self.already_said(site) {
            return false;
        }
        let code = RowRules::of(site.row.number).find_map(|rule| rule.code(site, stage)).unwrap_or(site.code);
        let structural = if site.row.structural { " (a param read there is structural)" } else { "" };
        let message = format!(
            "{} admits at most `{}`{structural}, and this expression is `{}`: {} (Appendix B.2.1, row {})",
            site.words,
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
        self.checker.state.diagnostics.list.iter().any(|found| found.file == file && (Some(found.diagnostic.code.as_ref()) == fold || found.diagnostic.code.as_ref() == site.code) && span.start <= found.diagnostic.primary.0.start && found.diagnostic.primary.0.end <= span.end)
    }

    /// The latest stage the "Admits" cell of `row` writes; `const` for a row that admits a reference.
    fn admitted(row: &PositionRow) -> Stage {
        match row.admits {
            Admits::Stage(stage) | Admits::CallSite(stage) => stage,
            Admits::Reference => Stage::Const,
        }
    }

    /// The latest stage the judge lets stand at `row`; `None` for a row that admits a reference, whose value is never read. A
    /// param read at a row marked † is structural (§8.1.2), so such a row lets a param stand.
    fn limit(row: &PositionRow) -> Option<Stage> {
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
                Some(StageCause::Calls(_)) => return StageReach { call: Some(at), ..reach },
                Some(StageCause::Through(declaration)) if matches!(design.declaration_data(declaration).kind, DeclarationKind::Fn(_) | DeclarationKind::Module(_)) => return StageReach { call: Some(at), ..reach },
                Some(StageCause::Through(declaration)) if matches!(design.declaration_data(declaration).kind, DeclarationKind::Const(_)) => {}
                Some(StageCause::Through(declaration)) => match table.value_root(declaration) {
                    Some(value) if self.reported_values.contains(&value) => {}
                    Some(value) => pending.push(value),
                    None => reach.written = true,
                },
                Some(StageCause::Declared(_)) => reach.written = true,
                Some(StageCause::Part(_) | StageCause::Body(_) | StageCause::Holds(_) | StageCause::Nothing) | None => {}
            }
            pending.extend(BodyWalk::new(design).expression_children(&design.expression_node(at).kind));
        }
        reach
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
