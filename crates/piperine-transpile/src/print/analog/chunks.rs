//! [`BlockChunks`]: a `terms_block` of more statements than the bound, printed as runs of at most the bound, each a
//! function of its own (design §12.1 of `front-end-scaling`). `rustc` grows faster than the function it builds; runs
//! of a bounded size keep each function the size of today's small devices. The statements of the block keep their
//! text and their order: a run holds the statements of today in sequence, so no expression is reordered and the
//! records are equal bit for bit.
//!
//! `terms_block` keeps its signature and its prelude (the states of the `ddt` and delay sites) and its tail (the
//! terms array). Between them it calls the runs in order. A run takes the block's reads it names and the variables
//! an earlier run or the prelude defined that it names, and returns, as a tuple, the variables it defines that a
//! later run or the tail names; `terms_block` binds them again under their own names, so the next run reads the
//! newest value of each. A mutable local a run names is taken and returned whole. The names a run uses are found by
//! the identifiers of its text: a name another form happens to spell is passed although unread, which costs an
//! argument and changes no value.

use std::collections::{BTreeMap, BTreeSet};

use crate::TranspileError;
use crate::print::Text;

use super::AnalogPrinter;

/// What `terms_block` prints, in the parts a split keeps apart.
pub struct BlockParts<'p> {
    /// The parameters of `terms_block`: each name with its Rust type.
    pub params: &'p [(String, String)],
    /// The mutable variables the prelude declares (the sums and flags of the structured form): each name with its Rust
    /// type.
    pub declared: &'p [(String, String)],
    /// The lines before the statements: the states of the derivative and delay sites, the declarations.
    pub prelude: &'p [String],
    /// The statements, each as its lines.
    pub units: &'p [Vec<String>],
    /// The lines after the statements: the `E0418` checks and the terms array.
    pub tail: &'p [String],
}

/// The runs of a `terms_block` over the bound, and what each takes and gives.
pub struct BlockChunks {
    /// The lines before the runs: the states of the derivative and delay sites.
    prelude: Vec<String>,
    /// The runs, in order.
    runs: Vec<BlockRun>,
    /// The lines after the runs: the terms array.
    tail: Vec<String>,
}

/// One run of statements, printed as `terms_block_<k>`.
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
}

/// What the block knows of a name: its Rust type and whether it is mutable.
#[derive(Clone)]
struct KnownName {
    /// Its Rust type.
    rust_type: String,
    /// Whether it is a mutable local.
    mutable: bool,
}

impl BlockChunks {
    /// The most statements of one function of a `terms` block: a block of more is printed in runs of this many
    /// (measured on the compact model of the scale spike: 50, 200 and 800 statements, the cheapest that moves no small device).
    pub const BOUND: usize = 200;

    /// The runs of the block of `printer` printed as `parts`, at `printer`'s bound.
    pub fn new(printer: &AnalogPrinter<'_>, parts: &BlockParts<'_>) -> Result<BlockChunks, TranspileError> {
        let BlockParts { params, declared, prelude, units, tail } = *parts;
        let mut known = Self::known_names(printer, params, prelude)?;
        for (name, rust_type) in declared {
            known.insert(name.clone(), KnownName { rust_type: rust_type.clone(), mutable: true });
        }
        let bound = printer.block_bound.max(1);
        let groups: Vec<Vec<String>> = units.chunks(bound).map(|run| run.iter().flatten().cloned().collect()).collect();
        let named: Vec<BTreeSet<String>> = groups.iter().map(|lines| Self::names_in(lines, &known)).collect();
        let defined: Vec<BTreeSet<String>> = groups.iter().zip(&named).map(|(lines, names)| Self::defined_in(lines, names, &known)).collect();
        let after_tail = Self::names_in(tail, &known);
        let parameters: BTreeSet<&str> = params.iter().map(|(name, _)| name.as_str()).collect();
        let mut available: BTreeSet<String> = Self::let_names(prelude).into_iter().collect();
        let mut runs = Vec::with_capacity(groups.len());
        for (k, lines) in groups.into_iter().enumerate() {
            let takes = named[k].iter().filter(|name| parameters.contains(name.as_str()) || available.contains(*name)).map(|name| Self::variable(name, &known)).collect();
            let later: BTreeSet<&String> = named[k + 1..].iter().flatten().chain(&after_tail).collect();
            let gives = defined[k].iter().filter(|name| later.contains(name) && !parameters.contains(name.as_str())).map(|name| Self::variable(name, &known)).collect();
            available.extend(defined[k].iter().cloned());
            runs.push(BlockRun { lines, takes, gives });
        }
        Ok(BlockChunks { prelude: prelude.to_vec(), runs, tail: tail.to_vec() })
    }

    /// Prints the body of `terms_block` (its first line is printed) and the runs after it.
    pub fn print(&self, t: &mut Text) -> Result<(), TranspileError> {
        t.indented(|t| {
            for line in &self.prelude {
                t.line(line);
            }
            for (k, run) in self.runs.iter().enumerate() {
                let arguments: Vec<&str> = run.takes.iter().map(|variable| variable.name.as_str()).collect();
                let call = format!("Self::terms_block_{k}::<R>({})", arguments.join(", "));
                t.line(&match run.gives.len() {
                    0 => format!("{call};"),
                    _ => format!("let ({},) = {call};", run.gives.iter().map(|variable| if variable.mutable { format!("mut {}", variable.name) } else { variable.name.clone() }).collect::<Vec<_>>().join(", ")),
                });
            }
            for line in &self.tail {
                t.line(line);
            }
        });
        t.line("}");
        for (k, run) in self.runs.iter().enumerate() {
            let takes: Vec<String> = run.takes.iter().map(|variable| format!("{}{}: {}", if variable.mutable { "mut " } else { "" }, variable.name, variable.rust_type)).collect();
            t.line("");
            t.line(&format!("// run {k} of the {} runs of `terms_block`", self.runs.len()));
            t.line("#[inline(never)]");
            t.line("#[allow(unused_variables, unused_mut)]");
            t.line(&format!("fn terms_block_{k}<R: RuntimeReal>({}){} {{", takes.join(", "), run.returns()));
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
        Ok(())
    }

    /// The names the block may pass between runs: its parameters, the prelude's `let`s (reals), the body's locals,
    /// and the sums of its contributions (reals).
    fn known_names(printer: &AnalogPrinter<'_>, params: &[(String, String)], prelude: &[String]) -> Result<BTreeMap<String, KnownName>, TranspileError> {
        let mut known: BTreeMap<String, KnownName> = BTreeMap::new();
        for (name, rust_type) in params {
            known.insert(name.clone(), KnownName { rust_type: rust_type.clone(), mutable: false });
        }
        for name in Self::let_names(prelude) {
            known.insert(name, KnownName { rust_type: "R".to_string(), mutable: false });
        }
        let path = format!("body {}", printer.body.name());
        for (index, local) in printer.body.locals().iter().enumerate() {
            if let Some(name) = printer.values.local(index as u32) {
                known.insert(name.to_string(), KnownName { rust_type: printer.values.rust_type(&local.value_type, &path)?, mutable: local.mutable });
            }
        }
        for branch in 0..printer.body.branches().len() as u32 {
            for sum in [printer.direct_sum(branch), AnalogPrinter::charge_sum(branch)] {
                known.entry(sum).or_insert(KnownName { rust_type: "R".to_string(), mutable: false });
            }
        }
        Ok(known)
    }

    /// The variable `name` as a run takes or gives it.
    fn variable(name: &str, known: &BTreeMap<String, KnownName>) -> RunVariable {
        let entry = known.get(name).cloned().unwrap_or(KnownName { rust_type: "R".to_string(), mutable: false });
        RunVariable { name: name.to_string(), rust_type: entry.rust_type, mutable: entry.mutable }
    }

    /// The known names `lines` spell as identifiers: not a field or a method after `.`, not a path segment around `::`,
    /// nothing inside a string literal.
    fn names_in(lines: &[String], known: &BTreeMap<String, KnownName>) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        for line in lines {
            let characters: Vec<char> = line.chars().collect();
            let mut at = 0;
            let mut quoted = false;
            while at < characters.len() {
                let c = characters[at];
                if quoted {
                    if c == '\\' {
                        at += 1;
                    } else if c == '"' {
                        quoted = false;
                    }
                    at += 1;
                    continue;
                }
                if c == '"' {
                    quoted = true;
                    at += 1;
                    continue;
                }
                if c == '/' && characters.get(at + 1) == Some(&'/') {
                    while at < characters.len() && characters[at] != '\n' {
                        at += 1;
                    }
                    continue;
                }
                if c.is_alphabetic() || c == '_' {
                    let start = at;
                    while at < characters.len() && (characters[at].is_alphanumeric() || characters[at] == '_') {
                        at += 1;
                    }
                    let word: String = characters[start..at].iter().collect();
                    let after_dot = start > 0 && characters[start - 1] == '.';
                    let after_path = start > 1 && characters[start - 1] == ':' && characters[start - 2] == ':';
                    let before_path = characters.get(at) == Some(&':') && characters.get(at + 1) == Some(&':');
                    if !after_dot && !after_path && !before_path && known.contains_key(&word) {
                        names.insert(word);
                    }
                    continue;
                }
                at += 1;
            }
        }
        names
    }

    /// The names a run defines: each top-level `let` of its lines, and each mutable local it names.
    fn defined_in(lines: &[String], named: &BTreeSet<String>, known: &BTreeMap<String, KnownName>) -> BTreeSet<String> {
        let mut defined: BTreeSet<String> = Self::let_names(lines).into_iter().filter(|name| known.contains_key(name)).collect();
        defined.extend(named.iter().filter(|name| known.get(*name).is_some_and(|entry| entry.mutable)).cloned());
        defined
    }

    /// The names the top-level `let`s of `lines` bind: a line that starts with `let`, `let mut` or an attribute
    /// then `let`.
    fn let_names(lines: &[String]) -> Vec<String> {
        lines
            .iter()
            .filter_map(|line| {
                let line = line.trim_start();
                let line = if line.starts_with("#[") { line.split_once("] ").map_or(line, |(_, rest)| rest) } else { line };
                let rest = line.strip_prefix("let ")?;
                let rest = rest.strip_prefix("mut ").unwrap_or(rest);
                let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                (!name.is_empty()).then_some(name)
            })
            .collect()
    }
}
