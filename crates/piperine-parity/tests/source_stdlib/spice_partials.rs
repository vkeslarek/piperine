//! Scope: the written partials (derivatives design 6.4, step 4) over the `std::spice` devices the twins of `tests/spice`
//! place: `IrBuilder::with_partials` keeps them on every body with an `analog` block, `Ir::check` holds them, the blocks refused are listed,
//! and the tables of `Mos2` and `Vbic` have the entries counted here.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use piperine_ir::{Body, BodyPartials, Differentiation, ExpressionId, Ir, IrBuilder, Operator, PartialCode, ReadColumn, Statement, StatementId};
use piperine_language::elaboration::Elaborator;
use piperine_language::pom::Design;

/// The partials met over the twins, by body name.
#[derive(Default)]
struct Tables {
    /// The entries of each body: the most one twin gives it.
    entries: BTreeMap<String, usize>,
    /// The bodies whose block was refused, with the form.
    refused: BTreeSet<(String, String)>,
    /// The modules whose table holds its noise responses at 0, with how many.
    quiet: BTreeSet<(String, usize)>,
    /// The modules with a history site over the locals of its block, which keeps dual numbers.
    history: BTreeSet<String>,
    /// The entries of the `Mos2` and `Vbic` bodies, by what reads them.
    rows: BTreeMap<String, String>,
    /// How many twins were elaborated.
    elaborated: usize,
}

impl Tables {
    /// Adds the tables of `other`.
    fn join(&mut self, other: Tables) {
        self.entries.extend(other.entries);
        self.refused.extend(other.refused);
        self.quiet.extend(other.quiet);
        self.history.extend(other.history);
        self.rows.extend(other.rows);
        self.elaborated += other.elaborated;
    }

    /// Every `.msl` under `directory`, in name order.
    fn files(directory: &Path, found: &mut Vec<PathBuf>) {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(directory).expect("a directory of twins").map(|entry| entry.expect("an entry").path()).collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                Self::files(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "msl") {
                found.push(path);
            }
        }
    }

    /// The names `text` takes from `std::spice`.
    fn spice_names(text: &str) -> BTreeSet<String> {
        text.lines()
            .filter_map(|line| line.trim().strip_prefix("use std::spice::"))
            .flat_map(|path| path.trim_end_matches(';').split(|letter: char| !(letter.is_alphanumeric() || letter == '_')))
            .filter(|word| word.starts_with(char::is_uppercase))
            .map(str::to_string)
            .collect()
    }

    /// The module of `text` without params or ports, the last one written.
    fn top(text: &str) -> Option<&str> {
        text.lines().rev().find_map(|line| line.strip_prefix("module ").and_then(|rest| rest.split_once("()")).map(|(name, _)| name))
    }

    /// The twins to elaborate: each places a name of `std::spice` that no twin before it, by path, places.
    fn twins(files: &[PathBuf]) -> Vec<(PathBuf, String)> {
        let mut placed = BTreeSet::new();
        let mut twins = Vec::new();
        for path in files {
            let text = std::fs::read_to_string(path).expect("a twin");
            let names = Self::spice_names(&text);
            let Some(top) = Self::top(&text) else { continue };
            if !names.is_subset(&placed) {
                placed.extend(names);
                twins.push((path.clone(), top.to_string()));
            }
        }
        twins
    }

    /// Elaborates the module `top` of the twin at `path` and notes its tables. A twin refused by name is passed over; one
    /// whose IR `Ir::check` does not hold fails.
    fn read(&mut self, path: &Path, top: &str) {
        let design = Design::builder().root_file(path).build();
        if !design.diagnostics().is_empty() {
            return;
        }
        let ir = match Elaborator::new(&design).run(top).map(IrBuilder::with_partials) {
            Ok(ir) => ir,
            Err(diagnostics) => {
                let broken: Vec<_> = diagnostics.iter().filter(|d| d.diagnostic.code.to_string() == "P0004").map(|d| d.diagnostic.message.clone()).collect();
                assert!(broken.is_empty(), "{}: {broken:#?}", path.display());
                return;
            }
        };
        self.elaborated += 1;
        for body in ir.bodies() {
            let module = body.name().split('~').next().unwrap_or_default().to_string();
            if body.history_sites().iter().any(|(_, site)| !site.locals.is_empty()) {
                self.history.insert(module.clone());
            }
            match body.partials() {
                Some(BodyPartials::Refused(form)) => {
                    self.refused.insert((body.name().to_string(), form.clone()));
                }
                Some(BodyPartials::Written { terms, explicit_node_values }) => {
                    let entries = Self::entries_of(std::iter::once(terms).chain(explicit_node_values));
                    self.entries.insert(body.name().to_string(), entries.len());
                    if !terms.quiet.is_empty() {
                        self.quiet.insert((module.clone(), terms.quiet.len()));
                    }
                    if body.name().starts_with("Mos2~") || body.name().starts_with("Vbic~") {
                        self.rows.insert(body.name().to_string(), Self::by_row(&ir, body, &entries));
                    }
                }
                None => assert!(body.analog().is_none(), "{}: {} has a block and no partials", path.display(), body.name()),
            }
        }
    }

    /// Each root and column a code of a body has a partial of: a root two of its codes hold counts once.
    fn entries_of<'a>(codes: impl Iterator<Item = &'a PartialCode>) -> BTreeSet<(ExpressionId, ReadColumn)> {
        codes.flat_map(|code| code.partials.iter().flat_map(|(root, tangents)| tangents.iter().map(|(column, _)| (*root, *column)))).collect()
    }

    /// The entries of a table by what reads them: the pairs of a contributed branch, by `ddt` or not, and a column; those
    /// of the other roots; and the rows that have an entry by the node `substrate`.
    fn by_row(ir: &Ir, body: Body<'_>, entries: &BTreeSet<(ExpressionId, ReadColumn)>) -> String {
        let mut contributed: BTreeMap<ExpressionId, (u32, bool)> = BTreeMap::new();
        let mut statements: Vec<StatementId> = body.analog().unwrap_or_default().to_vec();
        let mut expressions = Vec::new();
        loop {
            if let Some(id) = statements.pop() {
                let statement = ir.statement(id);
                if let Statement::Contribute { branch, addends, .. } = statement {
                    contributed.extend(addends.iter().map(|addend| (addend.value, (*branch, addend.operator == Operator::Ddt))));
                }
                expressions.extend(statement.operands());
            } else if let Some(id) = expressions.pop() {
                statements.extend_from_slice(ir.expression(id).statements());
                expressions.extend(ir.expression(id).operands());
            } else {
                break;
            }
        }
        let mut pairs = BTreeSet::new();
        let mut others = 0;
        let mut by_substrate = BTreeSet::new();
        for (root, column) in entries {
            match contributed.get(root) {
                Some(row) => {
                    pairs.insert((*row, *column));
                }
                None => others += 1,
            }
            if matches!(column, ReadColumn::Node(node) if body.nodes().get(*node as usize).is_some_and(|node| node.name == "substrate")) {
                let branch = contributed.get(root).map(|(branch, _)| &body.branches()[*branch as usize]);
                by_substrate.insert(branch.map(|branch| format!("{:?}->{:?}", branch.plus, branch.minus)));
            }
        }
        format!("{} branch by column, {others} of other roots, substrate in {by_substrate:?}", pairs.len())
    }
}

#[test]
fn every_std_spice_block_has_its_partials() {
    let mut files = Vec::new();
    Tables::files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice"), &mut files);
    let twins = Tables::twins(&files);
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(1, |count| count.get().min(4));
    let tables = Mutex::new(Tables::default());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some((path, top)) = twins.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let mut own = Tables::default();
                    own.read(path, top);
                    tables.lock().expect("no worker failed holding it").join(own);
                }
            });
        }
    });
    let tables = tables.into_inner().expect("every worker ended");
    let rows: Vec<String> = tables.rows.iter().map(|(name, row)| format!("{}: {row}", name.split('~').next().unwrap_or_default())).collect();
    // `substrate` is read by the substrate resistor alone among the contributions (rows of `None` are other roots)
    // the branch entries are those of the contributions; the other roots are what a site, a limit or a crossing reads: an
    // operating-point `let` has no entry, since no function takes its partials
    assert_eq!(
        rows,
        [
            "Mos2: 42 branch by column, 209 of other roots, substrate in {}",
            "Vbic: 52 branch by column, 50 of other roots, substrate in {None, Some(\"Node(3)->Node(7)\")}",
            "Vbic: 60 branch by column, 50 of other roots, substrate in {None, Some(\"Node(3)->Node(7)\")}",
        ]
    );
    assert!(tables.elaborated > 80, "{} twins elaborated", tables.elaborated);
    // the blocks that keep the dual numbers: those over a limit of the writer, and those with a history site over their
    // own locals, whose input the table does not hold
    let refused: BTreeSet<(&str, &str)> = tables.refused.iter().map(|(name, form)| (name.split('~').next().unwrap_or_default(), form.as_str())).collect();
    // HiSIM2 whole has more statements than a block with noise responses is written whole with: it is written without
    // those of its two tracked noise signals
    assert_eq!(tables.quiet, BTreeSet::from([("Hisim2".to_string(), 2)]));
    assert_eq!(
        refused,
        BTreeSet::from([
            ("CoupledTransmissionLines::<2>", Differentiation::TOO_MANY_SUM_TANGENTS),
        ])
    );
    assert_eq!(tables.history, BTreeSet::new());
}

/// A conductance and a charge between two pins.
const LEAKY: &str = "pub module Leaky(p: Electrical, n: Electrical) {}
analog for Leaky { i(p, n) +> 2.0 * v(p, n) + 3.0 * ddt(p, n); }
module Top() {
    signal a: Electrical;
    let l = Leaky {}(a, gnd);
}";

#[test]
fn the_table_is_printed_and_checked() {
    let design = Design::builder().source("top.msl", LEAKY).build();
    let ir = IrBuilder::with_partials(Elaborator::new(&design).run("Top").expect("elaborates"));
    assert!(ir.check().is_empty(), "{:?}", ir.check());
    let text = ir.to_string();
    let entries: Vec<&str> = text.lines().map(str::trim).filter(|line| line.starts_with("partial ")).collect();
    for entry in &entries {
        println!("{entry}");
    }
    // the conductance and the input of the `ddt`, each by both pins, and the charge current by the rate of its site
    assert_eq!(entries.iter().filter(|entry| entry.contains(" by node 0 = ")).count(), 2);
    assert_eq!(entries.iter().filter(|entry| entry.contains(" by node 1 = ")).count(), 2);
    assert_eq!(entries.iter().filter(|entry| entry.contains(" by history ")).count(), 1);

    // an entry of an expression that is no root of the block does not pass `Ir::check`
    let mut data = serde_json::to_value(&ir).expect("serializes");
    let bodies = data["bodies"].as_array_mut().expect("bodies");
    let table = bodies.iter_mut().find_map(|body| body.get_mut("partials")?.get_mut("Written")?.get_mut("terms")?.get_mut("partials")?.as_object_mut()).expect("a table");
    let root = table.keys().next().cloned().expect("an entry");
    let tangents = table.remove(&root).expect("its tangents");
    table.insert("0".into(), tangents);
    let broken: piperine_ir::Ir = serde_json::from_value(data).expect("deserializes");
    assert!(broken.check().iter().any(|found| found.what.contains("which is no root")), "{:?}", broken.check());
}
