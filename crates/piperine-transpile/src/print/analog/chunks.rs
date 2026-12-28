//! [`BlockChunks`]: a function of more statements than the bound, printed as runs of at most the bound, each a
//! function of its own (design §12.1 of `front-end-scaling`). `rustc` grows faster than the function it builds; runs
//! of a bounded size keep each function the size of today's small devices. The statements keep their text and their
//! order: a run holds the statements of today in sequence, so no expression is reordered and the records are equal bit
//! for bit. The cut serves `rustc`'s front end alone: the runs of a written block are inlined back while they are few
//! ([`RunInline`]).
//!
//! Two functions of a body are split so. `terms_block` keeps its signature, its prelude (the states of the `ddt` and
//! delay sites, the sums and flags of the structured form) and its tail (the `E0418` checks and the terms array), and
//! calls the runs of its statements between them, counted in statements. `prepared_block`, which computes the values the
//! params alone give, is split between its steps, counted in lines (one step may print a long chain).
//!
//! A run takes the reads it names and the variables an earlier run or the prelude defined that it names, and returns,
//! as a tuple, the variables it defines that a later run or the tail names; the caller binds them again under their
//! own names, so the next run reads the newest value of each. A mutable variable a run names is taken and returned
//! whole. A top-level `if` with an arm over the bound stays in the caller, and each arm is split the same way inside
//! it: there a returned variable declared outside the arm is assigned, not bound, so the value leaves the arm. The
//! names a run uses are found by the identifiers of its text: a name another form happens to spell is passed although
//! unread, which costs an argument and changes no value. So a run gives only what is bound where it ends: its own
//! top-level `let`s and the mutable variables bound before it.

use piperine_ir::ValueType;
use std::collections::{BTreeMap, BTreeSet};

use piperine_plan::PlanSource;

use crate::TranspileError;
use crate::print::analog::written::WrittenBlock;
use crate::print::{ExpressionPrinter, Text};

use super::AnalogPrinter;

/// One statement of a function that may be split: its lines, or a top-level `if` whose arms are split inside it.
pub enum BlockUnit {
    /// A statement as its lines.
    Lines(Vec<String>),
    /// An `if` printed in the caller, its arms in order (`if c {`, `} else if c {`, `} else {`), closed by `}`.
    Branches(Vec<BlockArm>),
}

/// One arm of a [`BlockUnit::Branches`].
pub struct BlockArm {
    /// The line that opens it: `if c {`, `} else if c {` or `} else {`.
    pub opening: String,
    /// Its statements.
    pub units: Vec<BlockUnit>,
}

/// What `terms_block` prints, in the parts a split keeps apart.
pub struct BlockParts<'p> {
    /// The parameters of `terms_block`: each name with its Rust type.
    pub params: &'p [(String, String)],
    /// The mutable variables the prelude declares (the sums and flags of the structured form): each name with its Rust
    /// type.
    pub declared: &'p [(String, String)],
    /// The lines before the statements: the states of the derivative and delay sites, the declarations.
    pub prelude: &'p [String],
    /// The statements.
    pub units: &'p [BlockUnit],
    /// The lines after the statements: the `E0418` checks and the terms array.
    pub tail: &'p [String],
}

/// The functions one split prints its runs as: their name and how a run is measured.
struct RunFamily {
    /// The name of each run before its index: `terms_block`, `prepared_block` or a written block's.
    prefix: &'static str,
    /// The inlining each run is printed with.
    inline: RunInline,
}

/// Whether `rustc` puts a run back into the function that calls it. A block is cut into runs for `rustc`'s front end,
/// which grows faster than one function; at run time the cut costs a call that takes and gives back every value alive
/// across it.
#[derive(Clone, Copy)]
pub(crate) enum RunInline {
    /// Each run stays a function at run time: the blocks the dual numbers call too (`terms_block`, `prepared_block`),
    /// whose dual instances as one function were not measured.
    Never,
    /// The runs of a block of at most [`RunInline::MOST_RUNS`] are one function at run time: a written block (its values
    /// and partials), only ever called in `f64`. Those of a larger one stay functions.
    Always,
}

impl RunInline {
    /// The most runs put back into one function: `rustc`'s optimizer grows far faster than a function, and past this size
    /// the one function also runs slower than its runs called (measured: 448 runs of the scale spike took 67 s of `rustc`
    /// put back and 14 s called, and ran 1.6 times longer; the largest device of the library has 117).
    const MOST_RUNS: usize = 128;

    /// The attribute each run of a split into `runs` is printed with.
    fn attribute(self, runs: usize) -> &'static str {
        match self {
            RunInline::Always if runs <= Self::MOST_RUNS => "#[inline(always)]",
            RunInline::Always | RunInline::Never => "#[inline(never)]",
        }
    }
}

/// A split function: the lines its caller prints and the runs it calls.
pub struct BlockChunks {
    /// The family of the runs.
    family: RunFamily,
    /// The lines of the caller: the prelude, the calls of the runs and the `if`s that hold some, the tail.
    caller: Vec<String>,
    /// The runs, in order of their index.
    runs: Vec<BlockRun>,
}

/// One run of statements, printed as `<prefix>_<k>`.
struct BlockRun {
    /// The lines of its statements, in order.
    lines: Vec<String>,
    /// What it takes: each name with its Rust type, `mut` for a mutable local.
    takes: Vec<RunVariable>,
    /// What it gives back: each name with its Rust type, in tuple order.
    gives: Vec<RunVariable>,
}

impl BlockRun {
    /// The return type of the run's function, ` -> (…,)`, or nothing when it gives nothing back.
    fn returns(&self) -> String {
        match self.gives.is_empty() {
            true => String::new(),
            false => format!(" -> ({},)", self.gives.iter().map(|variable| variable.rust_type.as_str()).collect::<Vec<_>>().join(", ")),
        }
    }
}

/// A variable a run takes or gives.
#[derive(Clone)]
struct RunVariable {
    /// Its name in the block.
    name: String,
    /// Its Rust type.
    rust_type: String,
    /// Whether the block declares it `let mut`.
    mutable: bool,
    /// Whether a run takes a clone of it: its Rust type is not `Copy`, and a later run may read it too.
    shared: bool,
}

/// The variables the steps of `prepared_block` bind outside their attempts, which its split may pass between runs.
#[derive(Default)]
pub struct StepNames(BTreeMap<String, KnownName>);

impl StepNames {
    /// Adds the variable `name` of type `rust_type`, bound `let mut` when `mutable`.
    pub fn add(&mut self, name: String, rust_type: String, mutable: bool) {
        self.0.insert(name, KnownName { rust_type, mutable, shared: false });
    }

    /// Adds the variable `name` of type `rust_type`, which no step writes and a run takes a clone of.
    pub fn add_shared(&mut self, name: String, rust_type: String) {
        self.0.insert(name, KnownName { rust_type, mutable: false, shared: true });
    }
}

/// What the split knows of a name: its Rust type, whether it is mutable and whether a run takes a clone of it.
#[derive(Clone)]
struct KnownName {
    /// Its Rust type.
    rust_type: String,
    /// Whether it is a mutable variable.
    mutable: bool,
    /// Whether a run takes a clone of it.
    shared: bool,
}

/// One item of a sequence the splitter prints: a run of statements, or an `if` over the bound kept in the caller.
enum SequenceItem<'u> {
    /// The lines of a run.
    Run(Vec<String>),
    /// The arms of an `if` split inside it.
    Inline(&'u [BlockArm]),
}

/// The scope a sequence is printed in.
struct SequenceScope<'s> {
    /// The variables defined before the sequence, in the caller.
    outer: &'s BTreeSet<String>,
    /// The names read after the sequence ends.
    later: &'s BTreeSet<String>,
    /// Whether the sequence is the arm of an `if` (a returned outer variable is assigned there).
    in_arm: bool,
}

/// The state of one split: what it knows and the runs it has made.
struct RunPartition {
    /// The names the split may pass between runs.
    known: BTreeMap<String, KnownName>,
    /// The parameters of the caller, which every run may take.
    parameters: BTreeSet<String>,
    /// The most a run holds.
    bound: usize,
    /// Whether a run is measured in lines.
    by_lines: bool,
    /// The runs made so far.
    runs: Vec<BlockRun>,
}

impl BlockUnit {
    /// Its lines, an `if` written whole.
    fn text(&self) -> Vec<String> {
        match self {
            BlockUnit::Lines(lines) => lines.clone(),
            BlockUnit::Branches(arms) => {
                let mut lines = Vec::new();
                for arm in arms {
                    lines.push(arm.opening.clone());
                    lines.extend(arm.units.iter().flat_map(BlockUnit::text).map(|line| ExpressionPrinter::indent(&line)));
                }
                lines.push("}".to_string());
                lines
            }
        }
    }

    /// Its statements: one, or those of every arm.
    fn statements(&self) -> usize {
        match self {
            BlockUnit::Lines(_) => 1,
            BlockUnit::Branches(arms) => arms.iter().flat_map(|arm| &arm.units).map(BlockUnit::statements).sum(),
        }
    }

    /// Its size in the measure of a split: statements, or lines.
    fn size(&self, by_lines: bool) -> usize {
        match by_lines {
            true => self.text().iter().map(|line| line.lines().count().max(1)).sum(),
            false => self.statements(),
        }
    }

    /// Whether it is an `if` with an arm over `bound` statements, kept in the caller.
    fn is_split_if(&self, bound: usize) -> bool {
        matches!(self, BlockUnit::Branches(arms) if arms.iter().any(|arm| arm.units.iter().map(BlockUnit::statements).sum::<usize>() > bound))
    }
}

impl BlockChunks {
    /// The most statements of one function of a `terms` block: a block of more is printed in runs of this many
    /// (measured on the compact model of the scale spike: 50, 200 and 800 statements, the cheapest that moves no small device).
    /// The steps of `prepared_block` are printed in runs of this many lines.
    pub const BOUND: usize = 200;

    /// The runs of the block of `printer` printed as `parts`, at `printer`'s bound.
    pub(crate) fn new(printer: &AnalogPrinter<'_>, prefix: &'static str, inline: RunInline, parts: &BlockParts<'_>) -> Result<BlockChunks, TranspileError> {
        let BlockParts { params, declared, prelude, units, tail } = *parts;
        let mut known = Self::known_names(printer, params, prelude)?;
        for (name, rust_type) in declared {
            known.insert(name.clone(), KnownName { rust_type: rust_type.clone(), mutable: true, shared: false });
        }
        let family = RunFamily { prefix, inline };
        let parameters = params.iter().map(|(name, _)| name.clone()).collect();
        Ok(Self::split(family, RunPartition { known, parameters, bound: printer.block_bound.max(1), by_lines: false, runs: Vec::new() }, prelude, units, tail))
    }

    /// The runs of `prepared_block` over its reads `reads`: its steps `units`, which bind `names`, then `tail`; `None` when their
    /// lines are within `printer`'s bound, and one function holds them.
    pub fn of_steps(printer: &AnalogPrinter<'_>, reads: &[(usize, PlanSource)], names: &StepNames, units: &[BlockUnit], tail: &[String]) -> Result<Option<BlockChunks>, TranspileError> {
        let bound = printer.block_bound.max(1);
        if units.iter().map(|unit| unit.size(true)).sum::<usize>() <= bound {
            return Ok(None);
        }
        let mut known = names.0.clone();
        for (_, source) in reads {
            known.insert(printer.read_name(*source), KnownName { rust_type: printer.block_type(*source)?, mutable: false, shared: false });
        }
        let parameters = reads.iter().map(|(_, source)| printer.read_name(*source)).collect();
        Ok(Some(Self::split(RunFamily { prefix: "prepared_block", inline: RunInline::Never }, RunPartition { known, parameters, bound, by_lines: true, runs: Vec::new() }, &[], units, tail)))
    }

    /// Whether a block of `units` is split at `bound`: more statements than the bound, or an `if` with an arm over it.
    pub fn splits(units: &[BlockUnit], bound: usize) -> bool {
        units.len() > bound || units.iter().any(|unit| unit.is_split_if(bound))
    }

    /// Every line of `units`, each `if` written whole: the block as one function prints it.
    pub fn whole(units: Vec<BlockUnit>) -> Vec<String> {
        units.iter().flat_map(BlockUnit::text).collect()
    }

    /// Prints the body of the split function (its first line is printed), its closing brace and the runs after it.
    pub fn print(&self, t: &mut Text) -> Result<(), TranspileError> {
        t.indented(|t| {
            for line in &self.caller {
                t.line(line);
            }
        });
        t.line("}");
        self.print_runs(t);
        Ok(())
    }

    /// Prints the function of each run, in order.
    fn print_runs(&self, t: &mut Text) {
        let family = &self.family;
        for (k, run) in self.runs.iter().enumerate() {
            let takes: Vec<String> = run.takes.iter().map(|variable| format!("{}{}: {}", if variable.mutable { "mut " } else { "" }, variable.name, variable.rust_type)).collect();
            t.line("");
            t.line(&format!("// run {k} of the {} runs `{}_<k>`", self.runs.len(), family.prefix));
            t.line(family.inline.attribute(self.runs.len()));
            t.line("#[allow(unused_variables, unused_mut)]");
            t.line(&format!("fn {}_{k}<R: RuntimeReal>({}){} {{", family.prefix, takes.join(", "), run.returns()));
            t.indented(|t| {
                for line in &run.lines {
                    t.line(line);
                }
                if !run.gives.is_empty() {
                    t.line(&format!("({},)", run.gives.iter().map(|variable| variable.name.as_str()).collect::<Vec<_>>().join(", ")));
                }
            });
            t.line("}");
        }
    }

    /// The split of `units` between `prelude` and `tail` by `splitter`.
    fn split(family: RunFamily, mut splitter: RunPartition, prelude: &[String], units: &[BlockUnit], tail: &[String]) -> BlockChunks {
        let outer: BTreeSet<String> = Self::let_names(prelude).into_iter().collect();
        let later = Self::names_in(tail, &splitter.known);
        let mut caller = prelude.to_vec();
        caller.extend(splitter.sequence(&family, units, &SequenceScope { outer: &outer, later: &later, in_arm: false }));
        caller.extend(tail.iter().cloned());
        BlockChunks { family, caller, runs: splitter.runs }
    }

    /// The names the block may pass between runs: its parameters, the prelude's `let`s (reals), the body's locals,
    /// and the sums of its contributions (reals).
    fn known_names(printer: &AnalogPrinter<'_>, params: &[(String, String)], prelude: &[String]) -> Result<BTreeMap<String, KnownName>, TranspileError> {
        let mut known: BTreeMap<String, KnownName> = BTreeMap::new();
        for (name, rust_type) in params {
            known.insert(name.clone(), KnownName { rust_type: rust_type.clone(), mutable: false, shared: false });
        }
        for name in Self::let_names(prelude) {
            known.insert(name, KnownName { rust_type: "R".to_string(), mutable: false, shared: false });
        }
        let path = format!("body {}", printer.body.name());
        for (index, local) in printer.locals.iter().enumerate() {
            if let Some(name) = printer.values.local(index as u32) {
                // a local printed without some parts holds `()` in their place
                let rust_type = match (&local.value_type, printer.values.left_out_of_local(index as u32)) {
                    (ValueType::Tuple(parts), Some(out)) => {
                        let parts = (0..).zip(parts).map(|(at, part)| if out.contains(&at) { Ok("()".to_string()) } else { printer.values.rust_type(part, &path) }).collect::<Result<Vec<_>, _>>()?;
                        format!("({})", parts.join(", "))
                    }
                    (value_type, _) => printer.values.rust_type(value_type, &path)?,
                };
                known.insert(name.to_string(), KnownName { rust_type, mutable: local.mutable, shared: false });
            }
        }
        for branch in 0..printer.body.branches().len() as u32 {
            for sum in [printer.direct_sum(branch), AnalogPrinter::charge_sum(branch)] {
                let tangents = printer.written.iter().flat_map(|written| written.columns_of_sum(&sum)).map(|column| WrittenBlock::variable(&sum, column)).collect::<Vec<_>>();
                for name in std::iter::once(sum).chain(tangents) {
                    known.entry(name).or_insert(KnownName { rust_type: "R".to_string(), mutable: false, shared: false });
                }
            }
        }
        Ok(known)
    }

    /// The known names `lines` spell as identifiers: not a field or a method after `.`, not a path segment around `::`,
    /// nothing inside a string literal or a comment.
    fn names_in(lines: &[String], known: &BTreeMap<String, KnownName>) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        for line in lines {
            let characters: Vec<char> = line.chars().collect();
            let mut at = 0;
            while at < characters.len() {
                at = Self::next_name(&characters, at, known, &mut names);
            }
        }
        names
    }

    /// Reads the token of `characters` at `at`, adds it to `names` when it is a known name read as a variable, and
    /// returns where the next token starts.
    fn next_name(characters: &[char], at: usize, known: &BTreeMap<String, KnownName>, names: &mut BTreeSet<String>) -> usize {
        let c = characters[at];
        if c == '"' {
            let mut end = at + 1;
            while end < characters.len() && characters[end] != '"' {
                end += if characters[end] == '\\' { 2 } else { 1 };
            }
            return end + 1;
        }
        if c == '/' && characters.get(at + 1) == Some(&'/') {
            return characters[at..].iter().position(|c| *c == '\n').map_or(characters.len(), |offset| at + offset);
        }
        if !(c.is_alphabetic() || c == '_') {
            return at + 1;
        }
        let end = characters[at..].iter().position(|c| !(c.is_alphanumeric() || *c == '_')).map_or(characters.len(), |offset| at + offset);
        let word: String = characters[at..end].iter().collect();
        let after_dot = at > 0 && characters[at - 1] == '.';
        let after_path = at > 1 && characters[at - 1] == ':' && characters[at - 2] == ':';
        let before_path = characters.get(end) == Some(&':') && characters.get(end + 1) == Some(&':');
        if !after_dot && !after_path && !before_path && known.contains_key(&word) {
            names.insert(word);
        }
        end
    }

    /// The names the top-level `let`s of `lines` bind: a line that starts with `let`, `let mut` or an attribute
    /// then `let`. An indented line is inside an `if` written whole, and what it binds stays there.
    fn let_names(lines: &[String]) -> Vec<String> {
        lines
            .iter()
            .filter_map(|line| {
                let line = line.as_str();
                let line = if line.starts_with("#[") { line.split_once("] ").map_or(line, |(_, rest)| rest) } else { line };
                let rest = line.strip_prefix("let ")?;
                let rest = rest.strip_prefix("mut ").unwrap_or(rest);
                let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                (!name.is_empty()).then_some(name)
            })
            .collect()
    }
}

impl RunPartition {
    /// The lines the caller prints for `units` in `scope`: a call per run, an `if` over the bound with its arms split
    /// inside it. The runs are added to this splitter.
    fn sequence(&mut self, family: &RunFamily, units: &[BlockUnit], scope: &SequenceScope<'_>) -> Vec<String> {
        let items = self.items(units);
        let named: Vec<BTreeSet<String>> = items.iter().map(|item| BlockChunks::names_in(&Self::item_text(item), &self.known)).collect();
        let mut available = scope.outer.clone();
        let mut lines = Vec::new();
        // the names read after the item at hand: how many of the items still to come read each, those of `scope` kept, so
        // that the set follows the items in one pass whatever their number
        let mut pending: BTreeMap<&str, usize> = BTreeMap::new();
        for name in named.iter().flatten().chain(scope.later) {
            *pending.entry(name.as_str()).or_insert(0) += 1;
        }
        let mut later: BTreeSet<String> = pending.keys().map(|name| name.to_string()).collect();
        for (index, item) in items.iter().enumerate() {
            for name in &named[index] {
                if let Some(count) = pending.get_mut(name.as_str()) {
                    *count -= 1;
                    if *count == 0 {
                        later.remove(name);
                    }
                }
            }
            match item {
                SequenceItem::Run(run) => lines.extend(self.run(family, run.clone(), &named[index], &later, &available, scope)),
                SequenceItem::Inline(arms) => lines.extend(self.inline(family, arms, &later, &available)),
            }
            available.extend(self.bound_in(item));
        }
        lines
    }

    /// `units` as runs of at most the bound, an `if` over the bound an item of its own.
    fn items<'u>(&self, units: &'u [BlockUnit]) -> Vec<SequenceItem<'u>> {
        let mut items = Vec::new();
        let (mut run, mut size) = (Vec::new(), 0);
        for unit in units {
            if unit.is_split_if(self.bound) {
                if !run.is_empty() {
                    items.push(SequenceItem::Run(std::mem::take(&mut run)));
                }
                size = 0;
                if let BlockUnit::Branches(arms) = unit {
                    items.push(SequenceItem::Inline(arms));
                }
                continue;
            }
            let unit_size = unit.size(self.by_lines);
            if !run.is_empty() && size + unit_size > self.bound {
                items.push(SequenceItem::Run(std::mem::take(&mut run)));
                size = 0;
            }
            run.extend(unit.text());
            size += unit_size;
        }
        if !run.is_empty() {
            items.push(SequenceItem::Run(run));
        }
        items
    }

    /// The text of `item`, an `if` written whole.
    fn item_text(item: &SequenceItem<'_>) -> Vec<String> {
        match item {
            SequenceItem::Run(lines) => lines.clone(),
            SequenceItem::Inline(arms) => arms.iter().flat_map(|arm| std::iter::once(arm.opening.clone()).chain(arm.units.iter().flat_map(BlockUnit::text))).collect(),
        }
    }

    /// The names `item` binds for what follows it: the `let`s of a run, none for an `if`, whose arms keep theirs.
    fn bound_in(&self, item: &SequenceItem<'_>) -> BTreeSet<String> {
        match item {
            SequenceItem::Run(lines) => BlockChunks::let_names(lines).into_iter().filter(|name| self.known.contains_key(name)).collect(),
            SequenceItem::Inline(_) => BTreeSet::new(),
        }
    }

    /// Whether a run may write the variable `name` it names: a mutable one bound before the run. One bound later is only spelled
    /// there, as the field of a struct literal is, and one bound in an arm stays in the arm.
    fn written(&self, name: &str, available: &BTreeSet<String>) -> bool {
        available.contains(name) && self.known.get(name).is_some_and(|entry| entry.mutable)
    }

    /// The variable `name` as a run takes or gives it.
    fn variable(&self, name: &str) -> RunVariable {
        let entry = self.known.get(name).cloned().unwrap_or(KnownName { rust_type: "R".to_string(), mutable: false, shared: false });
        RunVariable { name: name.to_string(), rust_type: entry.rust_type, mutable: entry.mutable, shared: entry.shared }
    }

    /// Adds the run of `lines` and returns the caller's lines that call it and bind what it gives.
    fn run(&mut self, family: &RunFamily, lines: Vec<String>, named: &BTreeSet<String>, later: &BTreeSet<String>, available: &BTreeSet<String>, scope: &SequenceScope<'_>) -> Vec<String> {
        let mut defined = self.bound_in(&SequenceItem::Run(lines.clone()));
        defined.extend(named.iter().filter(|name| self.written(name, available)).cloned());
        let takes: Vec<RunVariable> = named.iter().filter(|name| self.parameters.contains(*name) || available.contains(*name)).map(|name| self.variable(name)).collect();
        let gives: Vec<RunVariable> = defined.iter().filter(|name| later.contains(*name) && !self.parameters.contains(*name)).map(|name| self.variable(name)).collect();
        let k = self.runs.len();
        let argument = |variable: &RunVariable| if variable.shared { format!("{}.clone()", variable.name) } else { variable.name.clone() };
        let call = format!("Self::{}_{k}::<R>({})", family.prefix, takes.iter().map(argument).collect::<Vec<_>>().join(", "));
        let bound = Self::bound_lines(k, &call, &gives, scope);
        self.runs.push(BlockRun { lines, takes, gives });
        bound
    }

    /// The lines that call run `k` by `call` and bind what it gives: one `let` of the tuple; in an arm, each variable
    /// declared outside the arm assigned and each other bound.
    fn bound_lines(k: usize, call: &str, gives: &[RunVariable], scope: &SequenceScope<'_>) -> Vec<String> {
        let binding = |variable: &RunVariable| if variable.mutable { format!("mut {}", variable.name) } else { variable.name.clone() };
        if gives.is_empty() {
            return vec![format!("{call};")];
        }
        if !scope.in_arm {
            return vec![format!("let ({},) = {call};", gives.iter().map(binding).collect::<Vec<_>>().join(", "))];
        }
        let given = Text::generated(&format!("given{k}"));
        let mut lines = vec![format!("let {given} = {call};")];
        for (index, variable) in gives.iter().enumerate() {
            lines.push(match scope.outer.contains(&variable.name) {
                true => format!("#[allow(unused_assignments)] {{ {} = {given}.{index}; }}", variable.name),
                false => format!("let {} = {given}.{index};", binding(variable)),
            });
        }
        lines
    }

    /// The caller's lines of an `if` kept in the caller: each arm's opening line, its statements split inside it, and
    /// the closing brace.
    fn inline(&mut self, family: &RunFamily, arms: &[BlockArm], later: &BTreeSet<String>, available: &BTreeSet<String>) -> Vec<String> {
        let mut lines = Vec::new();
        for arm in arms {
            lines.push(arm.opening.clone());
            let scope = SequenceScope { outer: available, later, in_arm: true };
            lines.extend(self.sequence(family, &arm.units, &scope).iter().map(|line| ExpressionPrinter::indent(line)));
        }
        lines.push("}".to_string());
        lines
    }
}
