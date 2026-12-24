# CLI Packages and Outputs Design

**Spec**: `.specs/features/cli-packages/spec.md` (approved 2026-11-18; refined 2026-12-24, amendments A1 to A19, questions P1 to P10)
**Status**: Draft - written 2026-12-24 against `all-join` 7d89d69d7; waits for the user with the refinement

Every name below was read in the code of 7d89d69d7. A signature in a code block is the contract the lanes write against: phase 1 puts it in the tree, and no lane changes it. A lane that needs another shape stops and reports.

---

## Architecture Overview

Three crates change, in the order of the existing arrows (`piperine-cli` -> `piperine-api` -> `piperine-project`); no arrow is added. The CLI depends on `piperine-api` alone for everything here: the package types it prints are re-exported by the api.

```mermaid
flowchart TD
    subgraph cli [piperine-cli]
        tree[cli.rs: rows, Invocation, external, --list]
        pk[commands: add remove tree update]
        ex[commands: external, list]
        rp[commands: repl, repl_line]
        run[commands: run, batch]
        po[render: plot_output]
        png[render: png, raster, bitmap_font]
        tp[render: text_plot]
    end
    subgraph api [piperine-api]
        packages[packages.rs: Packages]
        project[project.rs: Resolution, Project::*_with]
        request[request: raw, raw_format, PlotTarget, RawFormat]
        raw[raw_file.rs: RawPlot, RawDate]
        plot[plot.rs: Plot - unchanged]
        session[session: set, run, continue_to, read - unchanged]
    end
    subgraph proj [piperine-project]
        edit[manifest_edit.rs: ManifestEdit]
        dt[dependency_tree.rs: DependencyTree]
        res[resolver.rs: LockUpdate, locked, offline]
        lock[lockfile.rs: LockChange]
        git[git.rs: GitCheckout::holds]
    end
    tree --> pk & ex & rp & run
    pk --> packages
    packages --> edit & dt & res
    res --> lock & git
    tree -->|--locked --offline| project --> res
    run --> request
    run --> raw
    run --> po --> png & tp
    po --> plot
    rp --> session
```

**Where the rules run.** Which analyses take `raw`, which values a raw file can hold, how a vector is named, what format a `plot` path asks for, what `--locked` and `--offline` refuse, what `add` and `remove` change, the order and the marks of the tree: all in `piperine-api` and `piperine-project`, reached by `cargo test -p piperine-api` and `-p piperine-project`. The CLI holds what is layout: the text of a tree line, the pixels of a PNG, the characters of a text plot, the grammar of a REPL line; each has unit tests in the CLI and a test through the binary.

**How the lanes stay disjoint.** Phase 1 (one lane) writes every line two lanes would both edit: `Cargo.toml` dependencies, `mod` and `pub use` lines, the clap rows and `Invocation`, the run-key tables, `Locate`, the calls in `run.rs` and `batch.rs`, the Python keyword table, and one **skeleton** per new file: the type, its doc comments and the signatures of this document, each body a refusal by name (`Failure::Host { code: "P0001", message: "<what> is not built yet (cli-packages T<n>)" }`, or the `io::Error` of the same text). The tree compiles at the end of phase 1. A lane then replaces bodies in its own files and adds private items there; it edits no other file.

---

## Code Reuse Analysis

### Existing Components to Leverage

| Component | Location | How to use |
| --------- | -------- | ---------- |
| `ArgumentRow`, `ArgumentKind`, `CommandRow`, `COMMANDS` | `crates/piperine-cli/src/cli.rs` | new commands and flags are rows; no clap derive |
| the `--project` loop of `Cli::command` | `cli.rs` | `--locked` and `--offline` are added beside `--project`, in the same `if row.name != "new"` |
| `Locate::package`, `Select::runs`, `Warnings` | `crates/piperine-cli/src/commands.rs` | `Locate::package` takes the `Resolution`; `Locate::root` is new |
| `CommandRunStop`, `DiagnosticReport::write` | `commands/run.rs`, `render/diagnostic.rs` | every new command reports a `Failure` through them; exit 1 or 2 as today |
| `RunCommand::replace`, `write_result`; `BatchCommand::plot` | `commands/run.rs`, `commands/batch.rs` | the raw file and the plot formats are written where the SVG is written today |
| `InfoCommand` table builders | `commands/info.rs` | extracted as `InfoCommand::write_tables` for the REPL's `info` |
| `RecordLine`, `TextTable`, `RenderNumber::text` | `render/record.rs`, `render/table.rs`, `piperine-api` | the REPL prints records, rows and a read value with them |
| `SvgPlot`, `PALETTE`, `SvgPlot::steps` | `render/svg.rs` | the PNG draws the same geometry in the same order with the same colours; `svg.rs` is not edited |
| `Plot`, `Panel`, `Axis::place`, `Rectangle`, `Plot::family` | `crates/piperine-api/src/plot.rs` | the one geometry of the SVG, the PNG and the text plot |
| `Table::plotted`, `Table::expanded(false)` | `crates/piperine-api/src/table.rs` | the raw writer reads cells as a plot reads them (A9) |
| `Probe` (`Node`, `Flow`, `Term`, others), `Probe::label` | `crates/piperine-api/src/probe.rs` | the type and the name of a raw variable |
| `Session::{spec, probes, table, state, set, run, continue_to, read, metadata, open_announced}` | `crates/piperine-api/src/session.rs`, `session/` | the raw writer and the REPL use the public surface only |
| `Keys`, `RequestGiven`, `RUN_KEYS`, `Rules`, `RequestSource` | `crates/piperine-api/src/request.rs`, `request/{rules,run_table,overrides}.rs` | `raw` and `raw_format` are registered as `csv` and `plot` are |
| `Batch::refuse_single_files` | `crates/piperine-api/src/batch/request.rs` | `raw` is refused there for every batch |
| `Resolver`, `ResolverWalk::checkout`, `Resolver::write_lockfile` | `crates/piperine-project/src/resolver.rs` | `--locked`, `--offline` and the update of one package are branches of these two methods |
| `Lockfile::{load, render}`, `LockedPackage` | `crates/piperine-project/src/lockfile.rs` | `LockChange` is the difference of two of them |
| `ProjectManifest::load`, `ManifestSource`, `GitRef`, `Dependency` | `crates/piperine-project/src/manifest.rs` | `add` validates through the reader after the edit; the tree reads the written source |
| `GitCheckout::sync_and_checkout` | `crates/piperine-project/src/git.rs` | unchanged; `GitCheckout::holds` is new beside it |
| `PiperineProcess`, `ProjectDirectory` | `crates/piperine-cli/tests/commands/{process,project_directories}.rs` | every test through the binary |
| the local bare repositories of the git tests | `crates/piperine-project/tests/project/{git,lock,support}.rs` | the git cases of `add`, `update`, `--locked`, `--offline`; no test touches the network |
| `Ngspice`, `ToleranceContract`, `Corpus` | `crates/piperine-parity/src/{ngspice,contract,corpus}.rs` | the raw round trip; no tolerance is written outside the contract |

### Integration Points

| System | Integration |
| ------ | ----------- |
| `Project::at`, `discover`, `file` | each gains a `_with(.., Resolution)` twin; the old one calls it with the default, so every other caller is untouched |
| `ResolverOptions` | `update: bool` becomes `update: LockUpdate`; two fields are added; it stops being `Copy`. The only literals outside the crate's source are in `crates/piperine-project/tests/project/lock.rs`, rewritten in phase 1 |
| `RequestOverrides`, `RunSpec`, `Keys` | two fields each; every struct literal that lists all fields (`cli.rs` tests) gains them |
| `crates/piperine-python/src/request.rs` | `raw` and `raw_format` join `"csv" \| "records" \| "plot" \| "all_checks"`, the command-line keys |
| `crates/piperine-python/tests/host_surface.tsv` | one row per new public item of the api, written after the merge (T41) |
| `Cargo.lock` | `toml_edit` is new; `toml_datetime`, `toml_parser`, `toml_writer` move within their minor; `flate2` and `crc32fast` become direct dependencies of `piperine-cli`. Resolved with `--offline` from `~/.cargo/registry` |

---

## Components

### 1. `piperine-project`

#### `ResolverOptions`, `LockUpdate` (`src/resolver.rs`)

```rust
/// Which recorded commits a resolution ignores.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum LockUpdate {
    /// None: every recorded commit is used (§3.6.13).
    #[default]
    Keep,
    /// Every one: each reference is resolved again.
    All,
    /// Those of the lockfile's packages of this name.
    Package(String),
}

/// What a resolution may do beyond reading.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResolverOptions {
    pub update: LockUpdate,
    /// The lockfile is never written: a resolution that would change or create it is `E0176`.
    pub locked: bool,
    /// No repository is fetched: a commit that is not cached is `E0172`.
    pub offline: bool,
}

pub struct PackageGraph {
    pub graph: CrateGraph,
    pub packages: Vec<ResolvedPackage>,
    /// What this resolution changed in the lockfile, sorted by name, then source; empty when nothing changed.
    pub lock_changes: Vec<LockChange>,
}
```

Rules of the resolver (lane `resolution`):

1. **Update of one package.** The map of recorded commits (`ResolverWalk::lock`) leaves out the entries `update` names: all, or those whose `name` is the given one. `LockUpdate::Package(n)` with no entry of that name is not the resolver's error: `Packages::update` checks it before resolving (it needs the list for its message).
2. **`locked`.** (a) A git dependency whose source has no recorded commit fails at once, `E0176` at the dependency's name span: "dependency `<name>` is not in the lockfile and `--locked` forbids adding it"; nothing is fetched for it. (b) After the walk, `--locked` compares the entries (name, source, commit, version), not the text; when they differ (an entry no dependency asks for any more), `E0176` at span 0 of the lockfile naming each such package; the file is not written. (c) `locked` with an `update` other than `Keep` is `E0176`: "`--locked` forbids an update". A project with no git dependency and no lockfile resolves.
3. **`offline`.** In `ResolverWalk::checkout`: a recorded commit whose directory exists is used (today's path, no repository opened). A recorded commit whose directory is missing is checked out from `<deps>/<url>/db` when `GitCheckout::holds(db, commit)`, by the local clone the method already makes from `db`; otherwise `E0172`: "dependency `<name>` is not cached at commit `<commit>` and `--offline` forbids fetching it". A source with no recorded commit is `E0172`: "dependency `<name>` is not in the lockfile and `--offline` forbids resolving it". No call reaches `sync_and_checkout` with a URL that is not the local `db`.
4. **`lock_changes`.** `Lockfile::changes(&before, &after)`, with `before` the file as read (empty when none) and `after` what the walk recorded; computed whether or not the file is written.
5. With every option at its default the resolver does what it does today: the same bytes, the same errors (CLP-05 AC 5; the existing tests of `tests/project/` are the proof and are not edited beyond the literals of phase 1).

#### `LockChange` (`src/lockfile.rs`)

```rust
/// One difference between two lockfiles: a package added, removed, or moved to another commit.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LockChange {
    pub name: String,
    pub source: String,
    /// The commit before; `None` for an entry that is new.
    pub before: Option<String>,
    /// The commit after; `None` for an entry that is gone.
    pub after: Option<String>,
}

impl Lockfile {
    /// The entries of `after` that `before` lacks or holds at another commit, and those of `before` that `after` lacks, keyed by name and source.
    pub fn changes(before: &Lockfile, after: &Lockfile) -> Vec<LockChange>;
}
```

#### `GitCheckout::holds` (`src/git.rs`)

```rust
/// Whether the repository at `repository` exists and holds the commit `commit`, read without any remote.
pub fn holds(repository: &Path, commit: &str) -> bool;
```

#### `ManifestEdit` (`src/manifest_edit.rs`, new)

```rust
/// Why an edit of `[dependencies]` was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestEditError {
    /// The manifest cannot be read or written, or is no manifest (`E0170`, `E0171`).
    Package(Vec<PackageError>),
    /// `add` of a name `[dependencies]` holds.
    Present { name: String },
    /// `remove` of a name `[dependencies]` lacks; `dependencies` are the names it holds, in order.
    Absent { name: String, dependencies: Vec<String> },
}

/// The manifest of a package as a document that keeps every byte an edit does not touch.
pub struct ManifestEdit { /* file, the text as read, the toml_edit document */ }

impl ManifestEdit {
    /// The manifest of the package at `directory`; `E0170` when there is none or it is not TOML.
    pub fn open(directory: &Path) -> Result<ManifestEdit, ManifestEditError>;
    /// The names of `[dependencies]`, in the order written.
    pub fn dependencies(&self) -> Vec<String>;
    /// Adds `name = { path = ".." }` or `name = { git = "..", branch|tag|rev = ".." }` as the last entry of `[dependencies]`, making the table after the last table of the file when there is none.
    pub fn add(&mut self, name: &str, source: &ManifestSource) -> Result<(), ManifestEditError>;
    /// Removes the entry `name` with the comment lines directly above it; the table's header stays (A16).
    pub fn remove(&mut self, name: &str) -> Result<(), ManifestEditError>;
    /// The document as text.
    pub fn text(&self) -> String;
    /// Writes the document over the manifest.
    pub fn write(&self) -> Result<(), ManifestEditError>;
    /// Writes back the bytes `open` read.
    pub fn restore(&self) -> Result<(), ManifestEditError>;
}
```

The entry `add` writes is one inline table on one line, keys in the order `path`, or `git` then the reference key. An absolute path is written as given. A relative `--path` is read from the directory the command runs in and written relative to the directory of the manifest it is written in, as cargo does (`Packages::written_source`; the orchestrator's decision of 2026-12-24, **PARA REVISÃO**: the first text wrote it as given, so that a path completed in the shell could name another directory). The document is `toml_edit::DocumentMut` (P1); nothing but `manifest_edit.rs` names `toml_edit`.

#### `DependencyTree` (`src/dependency_tree.rs`, new)

```rust
/// Where a line of the tree comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeSource {
    /// The root package.
    Root,
    /// A `path` dependency, as its manifest writes the path.
    Path(PathBuf),
    /// A git dependency: the URL as written and the commit it resolved to.
    Git { url: String, commit: String },
}

/// One line of the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeLine {
    /// 0 for the root package.
    pub depth: usize,
    /// The key of the dependency in its dependent's manifest; the package's name for the root.
    pub dependency: String,
    pub package: String,
    pub version: Version,
    pub source: TreeSource,
    /// Listed before: its dependencies are not listed again.
    pub repeated: bool,
}

/// The packages of a resolved project, depth first, each dependency in manifest order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyTree { pub lines: Vec<TreeLine> }

impl DependencyTree {
    pub fn of(graph: &PackageGraph) -> DependencyTree;
}
```

The child of a dependency is found through `graph.graph` (the crate the dependency name resolves to under its dependent's crate) and `graph.packages` (the package of that crate). The lane reads `CrateGraph`'s accessors in `crates/piperine-language/src/pom/`; if none gives a crate's dependency by name, it stops and reports (the fix is a field `dependencies: Vec<(String, CrateId)>` on `ResolvedPackage`, filled in `ResolverWalk::enter`, which the `resolution` lane owns).

### 2. `piperine-api`

#### `Resolution`, `Project::*_with` (`src/project.rs`, phase 1, complete)

```rust
/// How far a command may go to resolve the package's dependencies.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Resolution {
    /// `--locked`: the lockfile is not written.
    pub locked: bool,
    /// `--offline`: no repository is fetched.
    pub offline: bool,
}

impl Project {
    pub fn discover_with(start: &Path, resolution: Resolution) -> Result<Project, Failure>;
    pub fn at_with(dir: &Path, resolution: Resolution) -> Result<Project, Failure>;
    pub fn file_with(path: &Path, resolution: Resolution) -> Result<Project, Failure>;
}
```

`discover`, `at` and `file` call their twin with `Resolution::default()`.

#### `Packages` (`src/packages.rs`, new; lane `packages`)

```rust
pub use piperine_project::{DependencyTree, GitRef, LockChange, ManifestSource, TreeLine, TreeSource};

/// The dependency a package gained.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedDependency { pub name: String, pub source: ManifestSource }

/// The package operations of the command line.
pub struct Packages;

impl Packages {
    /// The package directory a command works in: `directory`, else the nearest `Piperine.toml` upward from the working directory (`E0170` when none). Nothing is resolved.
    pub fn root(directory: Option<&Path>) -> Result<PathBuf, Failure>;
    /// `source` as the manifest writes it, a relative path of it having been typed in `from`.
    pub fn written_source(root: &Path, from: &Path, source: &ManifestSource) -> Result<ManifestSource, Failure>;
    /// Adds a dependency, resolves, and on any failure restores the manifest.
    pub fn add(root: &Path, name: Option<&str>, source: &ManifestSource, resolution: Resolution) -> Result<AddedDependency, Failure>;
    /// Removes a dependency and resolves, which drops its lockfile entries; on a failure the manifest is restored.
    pub fn remove(root: &Path, name: &str, resolution: Resolution) -> Result<(), Failure>;
    /// Resolves again every recorded commit, or those of `package`; the changes of commit.
    pub fn update(root: &Path, package: Option<&str>, resolution: Resolution) -> Result<Vec<LockChange>, Failure>;
    /// The tree of the resolved project.
    pub fn tree(root: &Path, resolution: Resolution) -> Result<DependencyTree, Failure>;
}
```

Rules:

- `add`: the name is `name`, else for a path the `[package] name` of `ProjectManifest::load(<path>)` (its errors are the resolver's `E0172`/`E0170`, as CLP-01 AC 5 asks: a path with no manifest is `E0172` from the resolver, so `add` with an explicit name and a bad path writes, resolves, fails and restores; with no name it fails before writing, with the same `E0172` text built by `Packages`), else for git the last path segment of the URL less a trailing `.git` and `/` (A15). A name that is no identifier of §3.6.4 is `Failure::Host { code: "P0010" }` asking for `<name>`. `ManifestEditError::Present` is `P0010`: "`<name>` is already a dependency of `<package>`". Then `write`, `Resolver::resolve(root, options)`; an `Err` is followed by `restore` and returned as `Failure::Package`.
- `remove`: `ManifestEditError::Absent` is `P0010`: "`<name>` is not a dependency of `<package>`: its dependencies are `a`, `b`" ("it has no dependency" for none).
- `update`: reads the lockfile; `package` naming no entry is `P0010`: "`<name>` is not a package of the lockfile: it locks `a`, `b`" ("the lockfile is empty"). Resolves with `LockUpdate::All` or `Package`; returns `lock_changes` whose `before` and `after` are both `Some` and differ.
- `tree`: `Resolver::resolve` then `DependencyTree::of`.
- A `ManifestEditError::Package` and a resolver error are `Failure::Package`.

#### Run keys `raw`, `raw_format`; `PlotTarget`, `RawFormat` (`src/request.rs`, `src/request/`, phase 1, complete)

```rust
// request/raw_format.rs (new)
/// The form of a raw file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RawFormat { #[default] Binary, Ascii }
impl RawFormat {
    /// `binary` or `ascii`; any other text is the message of the `P0010`.
    pub fn read(text: &str) -> Result<RawFormat, String>;
}

// request/plot_target.rs (new)
/// What a `plot` key asks for, read from what the user wrote (Q3 (a)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlotTarget { Svg(PathBuf), Png(PathBuf), Terminal }
impl PlotTarget {
    /// `-` is the terminal; a path ending in `.svg` or `.png` (ASCII case ignored) is that file; any other is the message of the `P0010`, naming `plot` and the two extensions.
    pub fn read(path: &Path) -> Result<PlotTarget, String>;
}

// RunSpec gains
pub raw: Option<PathBuf>,
pub raw_format: RawFormat,
impl RunSpec { /// The format of `plot`; `None` without the key.
    pub fn plot_target(&self) -> Option<PlotTarget>; }

// RequestOverrides gains
pub raw: Option<PathBuf>,
pub raw_format: Option<String>,
```

Registration sites, all written in T3: the fields of `RunSpec`, `Keys` and `RequestOverrides`; `RUN_KEYS` (46 to 48, `raw` and `raw_format` after `plot`); the two `match`es by key name and the build of the `RunSpec` in `impl Keys` of `rules.rs`; the `match` of `run_table.rs` (`raw` a path, `raw_format` a string); the merge of the flags in `impl Keys` of `overrides.rs`. Rules, in `rules.rs`:

- `raw` is refused for `tf`, `pz`, `sens` and `sp`: "run `<name>`: `raw` is not read by a `<analysis>` run: its result is no vector over a scale" (`P0010` at the key). It is not one of `ANALYSIS_KEYS`: `op`, `dc`, `ac`, `transient`, `pss` and `noise` take it.
- `raw_format` is read by `RawFormat::read`; given without `raw` it is `P0010`: "`raw_format` needs `raw`".
- `plot` is read by `PlotTarget::read` when the analysis takes a plot; `RunSpec.plot` stays the path as written (`-` included), so its other readers do not change.
- `plot = "-"` with `records` unset is fine; nothing else changes for the existing keys.

#### `RawPlot`, `RawDate` (`src/raw_file.rs`, new; lane `raw`)

```rust
/// The type ngspice gives a vector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawKind { Time, Frequency, Voltage, Current, NoType }

/// One vector of a raw plot.
#[derive(Debug, Clone, PartialEq)]
pub struct RawVariable { pub name: String, pub kind: RawKind }

/// A run's table as one ngspice raw plot.
#[derive(Debug, Clone, PartialEq)]
pub struct RawPlot {
    pub title: String,
    pub plot_name: &'static str,
    pub complex: bool,
    /// The scale first.
    pub variables: Vec<RawVariable>,
    /// One row per point, one `[real, imaginary]` per variable; the imaginary part of a real plot is 0.
    pub points: Vec<Vec<[f64; 2]>>,
}

impl RawPlot {
    /// The plot of a session that ran: `P0010` for a text leaf (naming the signal), `P0012`-like refusal as `Session::plot` gives before the run.
    pub fn of(session: &Session) -> Result<RawPlot, Failure>;
    /// The plot of `table`, the result of `analysis` printed through `probes`, titled `title`.
    pub fn of_table(title: &str, analysis: &RequestAnalysis, probes: &[Probe], table: &Table) -> Result<RawPlot, Failure>;
    /// The file: the header, then `Values:` or `Binary:`.
    pub fn write(&self, format: RawFormat, date: &str, out: &mut dyn Write) -> io::Result<()>;
}

/// The date line of a raw file.
pub struct RawDate;
impl RawDate {
    /// `time` in UTC as `Thu Dec 24 03:15:02 2026`, computed from the seconds since the epoch.
    pub fn utc(time: std::time::SystemTime) -> String;
}
```

The model (`of_table`):

| Analysis | `plot_name` | Scale (name, kind) | Flags | Rows |
| -------- | ----------- | ------------------ | ----- | ---- |
| `op` | `Operating Point` | none: the first variable is the first row | real | one point; one variable per row of the table (`signal`, `value`) |
| `dc` | `DC transfer characteristic` | the first column's name, `NoType` | real | the table's |
| `transient` | `Transient Analysis` | `time`, `Time` | real | the table's |
| `pss` | `Periodic Steady State Analysis` | `time`, `Time` | real | the table's |
| `ac` | `AC Analysis` | `frequency`, `Frequency` | complex | the table's; the scale is `[freq, 0]` |
| `noise` | `Noise Spectral Density Curves` | `frequency`, `Frequency` | real | the table's (`onoise`, `inoise`) |

- The table is read as `table.plotted().expanded(false)`: one column per numeric leaf.
- A variable's kind and name come from the probe whose `label()` is the column's name or its prefix before `.` or `[`: `Probe::Node` is `Voltage`, named `v(<column>)`; `Probe::Flow` and `Probe::Term` are `Current`, named by the column (the label is already `i(..)`); any other probe is `NoType`, named by the column. In an `ac` table the pair `mag(<label>)`, `phase(<label>)` is one variable of `<label>`'s probe; a column with no such pair (an operating-point variable) is `[value, 0]`. In an `op` table the name and the kind are those of the row's signal.
- A cell: `Real(x)` is `x`; `Bool` is 0 or 1; `Integer` is the nearest `f64`; `Absent` is NaN; an unknown value, however the table holds it, is NaN (the lane reads how `Table` writes an unknown `Bit` and maps it; it reports the form in its findings); `Text` in a value position is the `P0010` of A9. `Float` and `Wide` do not survive `plotted()`.
- `title` is `run <name>: <analysis>, top <top>`, the header line of the run.

The file (tried on ngspice-47, see A12; lines end with `\n`, fields are separated by one tab):

```
Title: <title>
Date: <date>
Plotname: <plot_name>
Flags: real            (or: Flags: complex)
No. Variables: <n>
No. Points: <m>
Variables:
\t<index>\t<name>\t<kind>          kind is time, frequency, voltage, current or notype
Values:                            (ascii)
 <point>\t<value of variable 0>
\t<value of variable 1>
...
Binary:                            (binary: m * n doubles, or m * n * 2 for complex, little-endian, no separator)
```

An ascii value is `{:.15e}` with the exponent in C's form (sign and at least two digits: `1.250000000000000e-01`), or `re,im` of two such; NaN is `nan`. A name holds no tab or line break: a path cannot, and the writer refuses one that does (`io::Error`, never a file ngspice misreads).

`Batch::refuse_single_files` gains: `raw` is refused for every batch, a sweep included ("`raw` does not go with `sweeps`: a raw file is one plot").

### 3. `piperine-cli`

#### The command tree (`src/cli.rs`, phase 1, complete)

- Rows of `COMMANDS`, after `info`: `add` (`name` positional optional; `--path DIR`, `--git URL`, `--rev`, `--tag`, `--branch`), `remove` (`name` required), `tree`, `update` (`name` optional), `repl` (`target` optional: the run).
- `--locked`, `--offline`: two switches added to every command that gets `--project`, in the same loop. `Cli::resolution(m)` reads them.
- `run` gains `--raw FILE` (a path) and `--raw-format FORMAT` (a text); `--plot`'s help becomes "write the plot to this file (.svg or .png), or `-` for a text plot".
- The root gains `--list` and takes external subcommands: `allow_external_subcommands(true)` with `external_subcommand_value_parser` of `OsString`, `subcommand_required(false)` and the existing explicit "a command is required" error when there is neither a subcommand nor `--list`. The implementer reads `clap_builder-4.6.0/src/builder/command.rs` in `~/.cargo/registry/src` for the exact behaviour of an external subcommand's matches (its name is the subcommand name, its arguments are under the id `""`).
- The usage errors of `add` are `Cli::parse`'s, exit 2: both or neither of `--path` and `--git`; more than one of `--rev`, `--tag`, `--branch`; one of them with `--path` (clap's `conflicts_with` and `ArgGroup`, or checks in `parse` that return `Cli::command().error(ErrorKind::ArgumentConflict, ..)`).

```rust
pub enum Invocation {
    // every existing variant that has `project` gains `resolution: Resolution`
    Add { project: Option<PathBuf>, resolution: Resolution, name: Option<String>, source: ManifestSource },
    Remove { project: Option<PathBuf>, resolution: Resolution, name: String },
    Tree { project: Option<PathBuf>, resolution: Resolution },
    Update { project: Option<PathBuf>, resolution: Resolution, name: Option<String> },
    Repl { project: Option<PathBuf>, resolution: Resolution, run: Option<String> },
    /// `piperine <name> [args]` with `<name>` no built-in command.
    External { name: String, arguments: Vec<OsString> },
    /// `piperine --list`.
    List,
}
```

`Invocation::name` gives `add`, `remove`, `tree`, `update`, `repl`, `external` and `list`. `Locate::package(dir, resolution)` passes the resolution to `Project::at_with` and `discover_with`; `RunCommand::discover` and `InfoCommand` pass it to `Project::file_with`.

Each new command is a struct in its own file with `pub fn execute(&self, out: &Out, err: &mut dyn Write) -> CliExit`, fields as its `Invocation` variant.

#### `AddCommand`, `RemoveCommand`, `TreeCommand`, `UpdateCommand` (`src/commands/{add,remove,tree,update}.rs`; lane `packages`)

Each calls `Packages::root` then its operation, reports a `Failure` with `DiagnosticReport::write` (exit 1), and prints on standard output:

| Command | Output on success |
| ------- | ----------------- |
| `add` | `added <name> (path <path>)` or `added <name> (git <url>[ branch <b> \| tag <t> \| rev <r>])` |
| `remove` | `removed <name>` |
| `tree` | one line per `TreeLine`: `2 * depth` spaces, `<key>: ` when the key is not the package's name, `<package> v<version>`, then nothing for the root, ` (path <path>)` or ` (git <url> <commit>)`, then ` (*)` when repeated |
| `update` | `updated <package> <before> -> <after>` per change, full commits; nothing when nothing changed |

#### `ExternalCommand`, `ListCommand` (`src/commands/{external,list}.rs`; lane `external`)

```rust
pub struct ExternalCommand { pub name: String, pub arguments: Vec<OsString> }
pub struct ListCommand;
/// The `piperine-*` programs of `PATH`.
pub struct ExternalPrograms;
impl ExternalPrograms {
    /// The file `piperine-<name>` (with the platform's executable suffix) in the first directory of `path` that holds it as an executable file.
    pub fn find(name: &str, path: &OsStr) -> Option<PathBuf>;
    /// Every command name `piperine-*` gives in `path`, once, sorted.
    pub fn names(path: &OsStr) -> Vec<String>;
}
```

`ExternalCommand::execute`: `find` in the `PATH` of the environment; none is clap's own usage error, so that an unknown command reads as it does today (`Cli::command().error(ErrorKind::InvalidSubcommand, "no such command: `<name>`; the commands are <the built-in names>")`, printed on standard error, exit 2); found, it runs with the arguments, standard streams inherited, `PIPERINE_ROOT` set to the directory `Packages::root(None)` gives when it gives one, and the exit code is the child's (`CliExit` gains no variant: `execute` returns the code through a new `CliExit::Code(i32)`, added in phase 1). A child a signal ended is exit 1 with "error: `piperine-<name>` was ended by a signal". A program that cannot be started is exit 1 with the system's error. `ListCommand` prints the built-in commands in `--help` order, each with its about line, then the external names, each as `<name>  (piperine-<name>)`.

#### `ReplCommand`, `ReplLine`, `ReplShell` (`src/commands/{repl,repl_line}.rs`; lane `repl`)

```rust
/// One line of the shell, read.
#[derive(Debug, Clone, PartialEq)]
pub enum ReplLine {
    Open(String),
    Set { path: String, value: String },
    Run,
    Continue(f64),
    Print(String),
    Info,
    Quit,
    /// An empty line, or one that starts with `#`.
    Nothing,
}
impl ReplLine {
    /// The command of `line`; the `Err` is the message of a line that names no command or lacks its argument, listing the commands.
    pub fn read(line: &str) -> Result<ReplLine, String>;
}

pub struct ReplCommand { pub project: Option<PathBuf>, pub resolution: Resolution, pub run: Option<String> }
```

`ReplShell` (private to `repl.rs`) holds the `Project`, the `Settings`, the open `Session` and the count of rows printed. Its one method per command returns `Result<(), CommandRunStop>`; the loop prints a failure with `DiagnosticReport::write`, counts it and goes on. The loop reads `std::io::stdin().lock().lines()` (no crate), prints `piperine> ` and flushes before each read only when `std::io::IsTerminal::is_terminal(&stdin)`. To be tested without a process, the loop is `ReplShell::session(&mut self, input: &mut dyn BufRead, prompt: bool, out: &Out, err: &mut dyn Write) -> CliExit`.

- `open <run>`: `project.request(Some(run), &RequestOverrides::default())`, `Session::open_announced` with `RunCommand::announce`, warnings to standard error, the header line; the row count is reset. A request that is a batch (`Batch::of(&spec)` is `Some`) is `P0010`: "a batch has no session: run it with `piperine run`".
- `set <path>=<value>`: split at the last `=` as `--param` is. The value: `true`/`false` is `HostValue::Bool`; a text `f64::from_str` reads is `HostValue::Real`; anything else is `HostValue::Text`. The lane checks in `crates/piperine-api/src/session/host_write.rs` that a `Real` whole number reaches an integer param and a `Text` reaches a radix literal; if a `Real` does not reach an integer param it uses `HostValue::Integer` for a text `i128::from_str` reads, and reports it.
- `run`: `session.run(&mut sink)` with a sink that prints each record with `RecordLine::write` (passing checks hidden, as `run` hides them); then the column names and the rows from the count printed to the end, through `TextTable` over a table of those rows; the count moves. A transient suspended or finished follows the library's rule (`P0012` when it does not run).
- `continue <stop>`: `session.continue_to(stop)`, then as `run`.
- `print <path>`: `session.read(path)`, printed `<path> = <RenderNumber::text(cell)>`.
- `info`: `InfoCommand::write_tables(&session.metadata(), out)`.
- Any command but `open` and `quit` with no session open: "no session is open: `open <run>` first" (`P0012`).

#### `PlotOutput` (`src/render/plot_output.rs`, phase 1, complete)

```rust
/// A plot written where its target says.
pub struct PlotOutput;
impl PlotOutput {
    /// An SVG or a PNG replaces the file under `base` and the line `wrote <file>` follows; a text plot is written to `out`.
    pub fn write(plot: &Plot, target: &PlotTarget, base: &Path, out: &mut dyn Write) -> Result<(), CommandRunStop>;
}
```

`RunCommand::write_result` and `BatchCommand::plot` call it with `spec.plot_target()`; neither names `SvgPlot` any more. `write_result` also writes the raw file after the plot: `RawPlot::of(session)`, `write(spec.raw_format, &RawDate::utc(SystemTime::now()), ..)`, `RunCommand::replace`, `wrote <file>`. `attempt` streams the CSV only when neither `plot` nor `raw` is asked.

#### `PngPlot`, `Raster`, `BitmapFont` (`src/render/{png,raster,bitmap_font}.rs`; lane `png`)

```rust
pub struct PngPlot;
impl PngPlot { pub fn write(plot: &Plot, out: &mut dyn Write) -> io::Result<()>; }

/// A canvas of RGB pixels, white at first.
pub struct Raster { /* width, height, rgb bytes */ }
impl Raster {
    pub fn new(width: u32, height: u32) -> Raster;
    pub fn width(&self) -> u32;
    pub fn height(&self) -> u32;
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 3];
    /// A line between two points in the SVG's coordinates, `stroke` pixels wide; what falls outside is not drawn.
    pub fn line(&mut self, from: (f64, f64), to: (f64, f64), stroke: f64, color: [u8; 3]);
    pub fn rectangle(&mut self, area: Rectangle, color: [u8; 3]);
    /// `text` with its anchor at `at`: the start, the middle or the end, as the SVG's `text-anchor`; `vertical` turns it a quarter turn, as the y axis title.
    pub fn text(&mut self, at: (f64, f64), anchor: TextAnchor, vertical: bool, text: &str, color: [u8; 3]);
    /// The canvas as a PNG: 8-bit RGB, one zlib stream, filter 0.
    pub fn png(&self, out: &mut dyn Write) -> io::Result<()>;
}

/// The glyphs of the printable ASCII characters, 5 by 7 dots each, as a table of rows.
pub struct BitmapFont;
impl BitmapFont {
    /// The seven rows of `character`, five bits each; a character the table lacks is a hollow box.
    pub fn glyph(character: char) -> [u8; 7];
}
```

`PngPlot::write` walks the plot exactly as `SvgPlot::write` does (panel frame, ticks, tick labels, axis titles, series, lanes, lane labels, legend), with `Axis::place`, the palette of `svg.rs` read as RGB, and a glyph cell of 6 by 9 pixels (text 11 px high in the SVG). The image is `plot.width` by `plot.height` pixels. The PNG is written by hand over `flate2::write::ZlibEncoder` and `crc32fast::Hasher`: the signature, `IHDR`, one `IDAT`, `IEND`. Same plot, same bytes.

#### `TextPlot` (`src/render/text_plot.rs`; lane `terminal`)

```rust
pub struct TextPlot;
impl TextPlot { pub fn write(plot: &Plot, out: &mut dyn Write) -> io::Result<()>; }
```

Per panel: a title line (the vertical axis title), a frame 100 columns wide and 24 rows high whose left border carries the maximum on the first row and the minimum on the last (as tick labels are written), a bottom line with the horizontal minimum at the left, the title in the middle and the maximum at the right. Each point of a run is placed from its SVG coordinates scaled from the panel's `area` to the cells inside the frame, and consecutive points of a run are joined cell by cell. The mark of series `k` is the `k`-th of `*+ox#@%&`; where two series share a cell the later one shows. After the panels: one row per lane (`_` low, `#` high, a space for no value; an integer lane shows `#` above the middle of its range), labelled at the left within the same 100 columns; then one legend line per series, `<mark> <label>`; then, when the first panel has more than 8 series, `not drawn: <label>, <label>, ...`. No line is longer than 100 characters and none ends with a space. Same plot, same text.

---

## Error Handling Strategy

| Scenario | Handling | The user sees |
| -------- | -------- | ------------- |
| `add` of a present name; `remove` of an absent one; `update` of a name the lockfile lacks | `Failure::Host` `P0010` from `Packages` | exit 1, the name and the list |
| `add` whose resolution fails | manifest restored, lockfile never written (the resolver writes it only after a whole walk) | exit 1, the resolver's `E017x` report |
| `add`, `remove`, `tree`, `update` outside a package | `Packages::root` | exit 1, `E0170` naming the missing `Piperine.toml` |
| `--locked` and the lockfile would change | `E0176` from the resolver, nothing written | exit 1, the dependency named |
| `--offline` and a commit is not cached or not locked | `E0172` from the resolver, no fetch | exit 1, the dependency and the commit |
| `raw` on `tf`, `pz`, `sens`, `sp`; on a batch; `raw_format` unknown or alone; `plot` with another extension | `P0010` at the key's span in the manifest, or naming the flag | exit 1, before the design is compiled |
| a text leaf in a raw file | `P0010` from `RawPlot::of` after the run | exit 1; the table was printed, no raw file is written |
| the raw or plot file cannot be written | `Failure::Io` | exit 1, the path |
| an unknown command with no `piperine-<name>` | `ExternalCommand`, through clap's error | exit 2, `error:` with the name and the built-in commands, then `Usage:` |
| a REPL line that fails | reported, counted, the shell goes on | the report; exit 1 at the end |
| ngspice absent in the round trip | the test fails | a red test naming ngspice |

---

## Risks & Concerns

| Concern | Location | Impact | Mitigation |
| ------- | -------- | ------ | ---------- |
| The resolver writes the lockfile and fetches on every command, `fmt` and `clean` included | `crates/piperine-project/src/resolver.rs:218`, `crates/piperine-cli/src/commands/{fmt,clean}.rs` | `piperine fmt` can reach the network | not changed here; A10 gives both commands the two switches |
| `add` writes the manifest, then resolves, then restores on failure: a kill between the two leaves the new manifest | `Packages::add` | a manifest with a dependency that does not resolve; the next command reports it | accepted; the alternative (resolving from a text not on disk) breaks the spans `Resolver::fault` reads from the file. Named in the spec's edge cases |
| `toml_edit` moves three crates of the `toml` family in `Cargo.lock` | root `Cargo.lock` | a changed TOML parser under `piperine-project` and the run table | T8 runs the manifest, lock and request tests on the new lock; if one moves, pin `toml_edit = "=0.22.27"` (in the registry, its own older family, nothing else moves) and report |
| `piperine clean` removes `target/deps`, the git cache | `crates/piperine-cli/src/commands/clean.rs` | an offline build fails after a clean | P8; the edge case is specified and tested |
| A tag that moved is followed only by `update` | `ResolverWalk::checkout` | none new | this is §3.6.13 |
| The `ac` table gives magnitude and phase; the raw file needs the phasor | `crates/piperine-api/src/table.rs:295` | the complex value is recomputed, one rounding away from the solver's | A7 defines the value written; the round trip compares what was written |
| An integer above 2^53 loses digits as an `f64` | `RawPlot` | a raw vector not exact for such a counter | as a plot reads it (A9); named in the Book's paragraph on `raw` |
| The bitmap font is written by hand, 95 glyphs | `render/bitmap_font.rs` | a wrong glyph is a cosmetic fault | a unit test holds ten glyphs to their dots and every printable character to a non-empty, distinct glyph |
| `every_command_is_built` asserts no command says "not built yet"; `an_unknown_command_or_flag_exits_2` asserts exit 2 for `piperine frobnicate` | `crates/piperine-cli/src/cli.rs` tests, `tests/commands/usage.rs` | both red from T8 until the lanes are merged | expected and named in T8; green is a criterion of T40. Neither test is edited beyond the list of command names |
| The Python surface gate lists every public item of the api | `crates/piperine-python/tests/host_surface.tsv` | a new `pub` item without a row fails `pytest` | T41 writes the rows after the merge |
| `RUN_KEYS` and the flag list are pinned in tests and in the Book | `request.rs` tests, `cli.rs` tests, `docs/book/content.html` | exact re-pins | each re-pin adds the two keys and nothing else; the Book's are T43 |
| An external command inherits the terminal; a test cannot hold what it prints to a pipe order | `tests/commands/external.rs` | flaky order of two streams | the test program writes one stream only |

---

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Manifest editing | `toml_edit` 0.25.21 in `piperine-project`, `default-features = false`, features `parse` and `display` (P1). Licence MIT OR Apache-2.0. Not in `Cargo.lock`; `toml_edit-0.25.21+spec-1.1.0.crate` and the versions it asks (`toml_datetime` 1.1.3, `toml_parser` 1.1.7, `toml_writer` 1.2.0, `winnow` 1.0.x, `indexmap` 2.14) are in `~/.cargo/registry/cache` | the spec's assumption "a format-preserving TOML editor"; TOML 1.1 lets an inline table span lines, so a splice by lines is wrong and a splice by spans needs the spans of headers the reader does not keep |
| PNG | the CLI's own `Raster` and `BitmapFont`; `flate2` 1.1.11 and `crc32fast` 1.5.6 as direct dependencies of `piperine-cli` (P2). Both MIT OR Apache-2.0, both already in `Cargo.lock` and in the registry | no new crate in the lock; `resvg` would add about twenty and draw text from the machine's fonts, so the same plot would not be the same bytes everywhere |
| REPL input | `std::io::Stdin::lines`, no crate | `rustyline` and its like are neither in the lock nor in the registry |
| External commands | `std::process::Command` and a walk of `PATH` | no `which` crate |
| The date of a raw file | UTC, computed from `SystemTime` by the days-to-civil arithmetic | no time crate |
| Where the raw writer lives | `piperine-api`, public, beside `CsvTable` | the rule of what a file holds is the library's; a Python host can reach it later |
| `RunSpec.plot` | stays `Option<PathBuf>`; `plot_target()` reads it | the session, the batch and the streaming of the CSV read `plot` as a path today and do not change |
| Exit code of an external command | `CliExit::Code(i32)` | the three codes of today stay what the built-in commands return |
| No decision recorded in `.specs/STATE.md` | none here sets a project-wide convention | feature-local |
