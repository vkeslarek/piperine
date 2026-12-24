# Conformance Design

**Spec**: `.specs/features/conformance/spec.md`
**Status**: Draft, 2026-12-23; written on the recommended answers to Questions A to D of the spec

Everything this design calls existing was read at `8e9441fc5` (sc-join), `12595a00a` (`main`) or the phase 11 branches; T1 confirms it on the `main` of the day.

---

## Architecture Overview

```
docs/spec/*.md ──► SpecInventory ──► items (id, text, fingerprint)
                                       │ joined by id
crates/piperine-conformance/ledger/*.tsv ──► RuleLedger ──► guard: nothing missing, stale or dangling
                                       │ cites
             ┌─────────────────────────┼───────────────────────────┐
     existing #[test]s          cases/**/*.msl               tables of the spec
     (TestTargets)              CaseFile ► CaseRunner        generated cases
                                check │ run (ApiProject)

oracle/verilog/*.v ─(record, on request)─► *.changes ─┐
oracle/xspice/*.cir ─(ngspice, live)──────────────────┴─► ChangeList == ChangeList of the MSL twin

a device library (.so) ► ExternalLibrary (piperine-transpile) ► LibraryConformance (piperine-abi-conformance)
                                                                 ► ConformanceLine per section ► `piperine abi-check`
```

Two new crates. One general rule carries the language half: **an item has a row, a row has a proof per side, and a proof is a name that exists.** The generated cases, the galleries and the ABI use the same row format and the same guard.

## Owners, crates and arrows

| Owner | Crate, file | Job |
| ----- | ----------- | --- |
| `SpecInventory`, `SpecItem`, `ItemId` | `piperine-conformance` `src/inventory.rs` | reads the items out of the specification |
| `RuleLedger`, `LedgerRow`, `RuleClass`, `Evidence` | `src/ledger.rs` | reads the tables, joins them to the inventory, says what is wrong |
| `CaseFile`, `CaseExpectation` | `src/case_file.rs` | reads a case and its header |
| `CaseRunner` | `src/case_runner.rs` | checks or runs a case, compares with the header |
| `ExpressionSet` | `src/expressions.rs` | draws typed value expressions and writes the model that computes each twice |
| `ChangeList`, `OracleRecord` | `src/change_list.rs` | the comparison unit of the digital oracles and the file it is kept in |
| `LibraryConformance`, `ConformanceLine`, `CheckOutcome` | `piperine-abi-conformance` `src/lib.rs` | the ABI kit, over a loaded library |
| `AbiCheck` command | `piperine-cli` `src/commands/abi_check.rs` | loads the file, prints the lines, sets the exit code |

Arrows (each a row of `dependency_graph.rs`):

| Crate | `[dependencies]` in the tree | Kind |
| ----- | ---------------------------- | ---- |
| `piperine-conformance` | `piperine-api`, `piperine-language`, `piperine-language-fixtures`, `piperine-parity` | test-only; `piperine-repository-guards` as a development dependency, as every user of it |
| `piperine-abi-conformance` | `piperine-abi` | product; `piperine-transpile` as a development dependency, to load the C fixtures in its tests |
| `piperine-cli` | the three of today and `piperine-abi-conformance` | - |

The kit depends on the ABI alone, so a third party can also link it as a library. Loading a file needs `unsafe`, which lives in `piperine-transpile`'s loader; the CLI already depends on that crate, so the kit gets a loaded library and stays free of `unsafe`.

---

## The contract (lands in phase 1, before any lane opens)

### Items and fingerprints

```rust
/// One item of the specification: a numbered rule, a Resolution note or an error code.
pub struct SpecItem { pub id: ItemId, pub file: String, pub line: usize, pub text: String }
/// `8.2.3`, `T2`, `B.3.7/10`, `B.3.7/10#2`, `note 8.2/1`, `E0318`: as written, `#n` from the second of a duplicate on.
pub struct ItemId(String);
impl SpecInventory {
    pub fn of_workspace() -> SpecInventory;
    pub fn of_texts(files: &[(&str, &str)]) -> SpecInventory;
    pub fn items(&self) -> &[SpecItem];
}
impl SpecItem { /// Sixteen hex digits over the text with runs of white space made one.
    pub fn fingerprint(&self) -> String; }
```

The forms read, each probed on today's text: `- **§8.2.3**`, `- **§1 rule 8.**`, `- **§3.3.1 Title.**`, `- **T1.**`, `N. ` under a numbered section, `> **Resolution.**` (`note <section>/<n>`), and a code row `` | `E0318` | ``. An item's text runs to the next item, heading or table end. Expected on `8e9441fc5`: 1 286 rules, 187 notes, 192 codes; T1 re-counts on `main` and T3's test holds the new numbers.

The fingerprint is a stable hash written in the crate (FNV-1a of 64 bits), not `DefaultHasher`, whose result may change with the toolchain.

### Ledger rows

`ledger/<part>.tsv`, tab-separated, a `#` header line, one row per item in the specification's order:

```
item	class	fingerprint	accepts	refuses	note
```

| Class | Meaning | `accepts` | `refuses` |
| ----- | ------- | --------- | --------- |
| `refusable` | a program can break it before or during a run | required | required, with a code |
| `value` | it defines a value, an order or a time | required, an exact value | `value` |
| `code` | an error code | `-` | required: a source that raises it at an exact place |
| `definition` | it names a term or repeats a rule that `note` cites | `-` | `-`; `note` cites the rule that carries the meaning |

Evidence, separated by `;` when there are several:

- `test:<package>/<target>::<path>`, an existing test, looked up through `TestTargets` of `piperine-repository-guards`;
- `case:<path under cases/>`, which must name the item in its header;
- `generated:<table>/<row>`;
- `gap:<GAPS id>`, whose row in `GAPS.md` must name an owner feature.

`definition` is the class a lazy author would choose, so it has a price: the cited rule must itself be `refusable` or `value`, and the verification reads every `definition` row.

`ledger/abi.tsv` and `ledger/gallery_{d,e,f}.tsv` use the same columns with their own inventories; the class column of `abi.tsv` is `producer`, `caller` or `definition`, and `accepts`/`refuses` hold a kit check and its broken fixture.

### Case files

`cases/<part>/<section>-<name>.msl`. The header is comment lines at the top:

```
//! items: 8.2.3, 8.2.4
//! expect: accept
```
```
//! items: 8.2.3
//! expect: refuse E0318 at 7:21
```
```
//! items: 3.4.2, 3.4.3
//! expect: run op
//! checks: 3.4.2, 3.4.3
```
```
//! items: 15/I3
//! expect: fail transient stop=20n E0501
```

A refused case holds one mistake and lists every diagnostic it gives; two diagnostics are two `refuse` lines. A run case names each check after its item, `require("3.4.2", …)`: the runner reads the records and requires the set of names to equal the `checks` line and every record to pass. `require` itself is held by the existing host-side tests of §22.6 and §23.2, not by itself.

If `//!` is not accepted at the top of a lone file on the `main` of the day, T5 uses `//`; nothing else depends on it.

A run case has one top module and covers as many `value` items of its section as fit: one compiled design per section, not per rule. Every design of the target, those of the galleries and the twins included, is compiled through `SuiteDesigns`, which counts them and fails the compile that passes 200.

```rust
impl CaseRunner {
    pub fn check(case: &CaseFile) -> CaseVerdict;            // parse, resolve, check, elaborate; no rustc
    pub fn run(case: &CaseFile, cache: &CompileCache) -> CaseVerdict;
}
pub enum CaseVerdict { Held, Broken { wanted: String, given: String } }
```

A test of the target covers one part of the specification, runs all its cases and reports all broken ones at once.

### Change lists

```rust
/// What a named net did: `(tick, value as binary digits)`, one entry per instant at which it changed.
pub struct ChangeList { pub net: String, pub changes: Vec<(i64, String)> }
```

A record file `oracle/verilog/<twin>.changes` begins with `# verilator <version>` and `# sha256 <of the .v>` and has one line `net<TAB>tick<TAB>value` per change. `PIPERINE_RECORD_VERILATOR=1` makes the same test write instead of compare, as `PIPERINE_WRITE_APPENDIX_I=1` does for Appendix I.

### As built (phase 1)

What the lanes need and the sketches above leave open. The sources are the record: `ledger.rs`, `case_file.rs`, `case_runner.rs` and `change_list.rs` open with their format.

- **A table's first line** is `# skeleton` or `# filled`. A lane changes it when every row is judged; the guard then holds the rows and not only the coverage.
- **A row of class `definition`** has a note that starts with `see <item>` (several separated by `,`; free text after a `;`). The cited row must itself have a proof.
- **`proposed:` in a note** is the skeleton's guess, made by searching the tests for the item's number: it says that a test mentions the item, not that it proves it. A filled
  table keeps none.
- **A case stands on one side.** A case that is accepted or run proves `accepts`; one that is refused, warned of or fails proves `refuses`, and for a `code` row it must expect that code.
- **Two more headers than the sketch**: `//! expect: warn W0101 at 5:25` (accepted, with exactly that warning) and `set:<path>=<value>` among the keys of a run. `accept` allows no
  warning. A check may be named `<item> <words>`; every item of a run case has a check. Any remark is a `//` comment: every `//!` line is an entry.
- **What a run is held to beyond its own checks** (the grammar is the table `case_file.rs` opens with):
  `row: <item>: <column> at <point> is <value> [within <contract>]` for a cell of the table; `record: <item>: <stream> count <number>` and
  `record: <item>: <stream>[<place>].<field> is <value> [within <contract>]` for the records, the first being 0; `std_checks: hold, 22.5.5/2 setup` for a `require` a module of `std` names
  itself. A real names a constant of `ToleranceContract` and a case writes no tolerance; a phase is in degrees, as the table gives it, and is held within `AC_PHASE`, where the magnitude of its
  row has a phase. The run is asked for the streams the claims name, so a trace is read and a stream the design does not have fails the case.
- **A refusal in another file** is `refuse E0414 in analog.msl`: the file by the name a report gives it, with no line, for a line of `std` moves.
- **Classes of the galleries**: `value`, `refusable`, `structure`, `explanation`; the last two have `-` on both sides and say why in the note. Items are `D.1/w1`, in the order of the
  rows of every table of the walkthrough.
- **Classes of the ABI**: `producer` (both sides), `caller` (`accepts`; `refuses` is `-`), `definition`.
- **`generated:<section>/<row>`**: the row is the text of its first cell without backticks, or its number from 1.
- **`ExpressionSet::DESIGNS`** is read by the count of compiled designs (`SuiteDesigns`): the lane keeps the constant and its meaning.
- **A Verilog twin** is `oracle/verilog/<twin>.v` with a module `testbench` that prints `<net> <time> <binary digits>` on each change; `VerilogTwin::new("<twin>", <ticks per unit>).record()`
  gives its record and `ChangeList::of_run` the MSL side, from `BuiltDesign::run`.

### The ABI kit

```rust
/// What a library is held to: the device types of a library a loader opened.
pub struct LibraryConformance { /* … */ }
impl LibraryConformance {
    pub fn of(device_types: Vec<&'static RawDeviceType>) -> LibraryConformance;
    /// Calls `starting` before each check and `finished` after it.
    pub fn run(&self, report: &mut dyn ConformanceSink) -> bool;
}
pub trait ConformanceSink { fn starting(&mut self, check: CheckName<'_>); fn finished(&mut self, line: &ConformanceLine); }
pub struct ConformanceLine { pub section: &'static str, pub device_type: String, pub entry: Option<String>, pub outcome: CheckOutcome }
pub enum CheckOutcome { Passed, Failed(String), NotApplicable(String), NotExercised(String) }
```

In `piperine-transpile`: `ExternalLibrary::at(path: &Path, cache: &Cache) -> Result<ExternalLibrary, String>` holds what `open` does after it has found the path (read, copy, `Loaded::export`, `Loaded::checked`); `open` calls it and adds its `E0372` wording. No behaviour of `open` changes.

What each producer section becomes:

| ABI | Check |
| --- | ----- |
| §2.1, §11.1, §11.3, §11.5 | the loader: symbol, size, minor, revision |
| §2.2, §2.3, §10 V1 to V9 | `Validator` on the default shape; no null entry |
| §2.5, §3.3, §8.2 | `create` with no value, with each parameter at its default bytes, and with a changed value per parameter; the created shape validated and compared with the default |
| §8.1.1 | an entry given operands that make it fail answers `FAULT`; a process that ends is reported by the line printed before (CONF-17 AC 3) |
| §8.1.3 | the same call with buffers at offsets 0 and 1 gives the same bytes; bytes on both sides of each write buffer are unchanged |
| §8.1.4 | a `FAULT` carries at most 248 bytes of UTF-8; the message is untouched on `OK` |
| §8.4, purity | two calls, calls in another order, and calls on a second instance give the same bytes and partials |
| §8.4, partials | `VerifyVerdict::of_partials` at the drawn points; an unwanted partial changes nothing else |
| §8.4, §8.5, statuses | only the statuses each entry may answer; `RESHAPE` only from a digital function in the parameter cone |
| §8.5 | the same reads give the same commits; each commit inside its site's declared range |
| §8.1.2 | the read buffers are freed and refilled with another pattern before the next call; the result is unchanged |
| §8.3, §12.2 | create, call and destroy many instances; two instances on two threads against a serial run |

Caller sections (§3.4, §5 to §7 as contracts, §9, §12.1, §12.3) are rows of `abi.tsv` that cite the solver's tests. The kit's report ends with the list of sections it cannot see from outside, so a pass is never read as more than it is.

Operands: each read's present bytes from the default shape, then values from a fixed-seed generator by layout kind (zero, one, the extremes, small and ordinary magnitudes), and never a value outside the declared bounds of a parameter. A point at which the device answers `FAULT` is allowed by §8.4 and is counted: a function that faulted at every point is `NotExercised`.

---

## Components

### Rule lanes

Each rule lane takes a part of the specification and, for each item of the skeleton rows T8 wrote: reads the rule, finds the test that proves each side, cites it if its assertion is as strong as the rule, and writes a case where there is none. The tool at hand is the binary T8 built: `piperine check` on a case costs 0.3 s and no cargo. A run case may be tried once with `piperine run`, in the lane's own cache, under the CPU cap.

When the toolchain disagrees with the rule, the lane writes the case as the rule says, adds an entry to `findings/<lane>.md` and goes on. It never edits the compiler, and never writes the case to match the behaviour.

### Generated cases

- **Placement (B.2.1).** A data table maps each of the 24 positions to a program with one hole and the text for the construct classes (an expression of each stage, an `emit`, a placement). The expectation is read from the specification's table, not from the compiler's `POSITIONS` table, which `types_analog/stages.rs` already compares with it. So the third corner is closed: text, table in the code, behaviour.
- **Forbidden forms (B.3.6).** Each row's example is placed in a minimal program; the code is read from the row.
- **Library (Appendix H).** The signature column is parsed; `Self` ranges over the types of the section's heading. One accepted `let` with the row's types and one refused with another annotated type. Values are not checked here: they are `value` items of H and the expression set.

A row the generator cannot turn into a program fails the test by name (CONF-16 AC 4); a skip list would hide it.

### Expressions (U9)

`ExpressionSet::drawn(seed, count)` builds typed trees: a type first, then an operator, conversion or method that gives it, down to literals. The model holds each expression twice, in a `const` over literal operands and in a reaction over signals holding the same operands, and commits both results; the test compares bytes. It generalises `elaboration_equality.rs` (37 `f64` methods), which stays as it is.

Rules the generator keeps so that every draw is a legal program: no literal division by zero, shifts in range or marked wrapping, no conversion that §1 refuses, no form C.2.4 names (`powi`). A mismatch is reduced by replacing subtrees with their values until it disappears. Eight designs of about 200 expressions with fixed seeds are in the gate; `CONFORMANCE_EXPRESSIONS=<n>` draws more on request.

What it can see: a difference between the front end's evaluator and the generated Rust with its runtime. What it cannot: an error both make. H's closed forms and ngspice hold that side, and C.2 will say so.

### Digital and mixed oracles

The five Verilog twins carry a testbench that prints `net tick value` on each change. They reset or initialise every register, so Verilator's two-valued view shows nothing false. The MSL side reads the same nets through the change list of a transient.

XSPICE runs as every parity test runs ngspice. Its decks set each bridge and gate delay to 1 ps, and the comparison adds those delays, read from the deck's own table in the test, to the `ttol` and one tick. The tri-state deck gives each driver a strength, and the XSPICE state (`0s`, `1s`, `Us`, `0z`) maps to the MSL level of §6.

A probe on 2026-12-23 showed one trap to write around: the time grid of XSPICE's analog side places a bridge's edge at the analog step, so the deck fixes the maximum step (the same edge printed at 5.066 ns, 5.056 ns and 5.0515 ns with a free maximum step, 10 ps and 1 ps). The three mixed decks use a maximum step of 1 ps around edges or a run short enough for it.

### Galleries

The closure's harnesses `crates/piperine-api/tests/fixtures/gallery_runs/*.msl` are read, not copied. `gallery_{d,e,f}.tsv` have one row per walkthrough row, cited to the closure's test, to a test here, or marked as structure or explanation. New assertions run on the closure's designs, so an `op`, `dc`, `ac` or `noise` costs no new compile.

### Findings and defects

`findings/<lane>.md` entries: item, program, what the rule says, what happens. T60 joins them, removes duplicates, and sorts each into: a wrong case; a defect of the toolchain (T61 to T63, Opus); a form a later feature owns (a `GAPS.md` row); a contradiction in the specification (to the user, with a proposal). Changing a rule is never a fix.

---

## Failures

| Situation | Answer |
| --------- | ------ |
| an item with no row | the guard fails: ``part_iii_structure.md:412: item `8.2.3` has no ledger row`` |
| a rule reworded | the guard fails: the item, the file and line of the row, the new fingerprint, and "read the rule again, then write this fingerprint" |
| a proof that does not exist | the guard fails naming the row and the test or file |
| a refused case that is accepted, or refused elsewhere | the case, the wanted diagnostics, the given ones |
| a run case whose check never ran | the missing name, as a failure |
| a Verilog twin edited without recording | the twin and `PIPERINE_RECORD_VERILATOR=1 cargo test …` |
| ngspice or `digital.cm` missing | a failure naming it, as in all parity |
| `abi-check` on a file that is no library | exit 1, the path and the loader's cause |
| a library that ends the process | the last line printed names the section and the entry |

## Oracles

| Result | Oracle | Bound |
| ------ | ------ | ----- |
| refusals | the specification's text | exact code, line and column |
| `value` items | the value the rule gives, or a closed form written in the case | exact for integers, levels and ticks; `ToleranceContract` for reals of a solve |
| expressions | the other evaluation | bit for bit |
| digital twins | Verilator record | bit and tick |
| mixed twins | ngspice XSPICE | `TRAN_VOLTAGE`; `ttol` + one tick + declared delays |
| kit partials | central differences (`VerifyVerdict`) | `1e-6` relative and the difference's own round-off |

No constant is added to `ToleranceContract`.

## Documents

- `docs/spec/appendix_c_implementation.md` C.2: the second opinion per area. No rule changes.
- `docs/abi/`: a section of chapter 10 on the kit: which sections it checks and which it cannot see.
- Book: a short part in the chapter on devices with `piperine abi-check` and its output, one inventory row per listing.
- `GAPS.md` §8 and §9, `ROADMAP.md`.
- `CLAUDE.md`: two rows of the crate table (Question D).

---

## Tech Decisions

| Decision | Choice | Rejected | Why |
| -------- | ------ | -------- | --- |
| Where the proof is written | tables keyed by item | tags in tests (approved Q6) | accept/refuse per rule, the fingerprint, no edit of existing files. Question B |
| Format of a new test | a file of MSL with a header | Rust tests | readable beside the rule; usable by another implementation of the language; written and tried without cargo |
| Judge of a run case | the model's own `require` records, compared by name | expected tables in Rust | one design holds many rules, and a check that does not run is seen |
| Verilator | recorded | live | 75 CPU seconds a gate for text that changes only with the twin. Question A |
| The kit's home | its own crate over `piperine-abi`, a CLI command on top | inside `piperine-abi`; a test-only crate | the ABI crate is linked into every generated library and must stay small; a test-only kit helps nobody outside |
| The device in C | one source file with a preprocessor switch per broken section | ten Rust `cdylib`s | proves the language-neutral claim, and a C compile is fast; `cc` is present wherever `rustc` links |
| Crash of a checked library | the section is printed before the call | a child process per check | same information, far less code |
| Defects | fixed here, after the merge | listed in `GAPS.md` | the user's rule against deferral |

## Machine

Lanes run no cargo, so up to 14 may write at once; one lane builds. `CARGO_TARGET_DIR=/var/tmp/piperine-target-conformance` (about 20 to 30 GB at the end of a feature, 40 GB free in `/var/tmp` on 2026-12-23: T1 checks before the build), caches under `/var/tmp/piperine-cache-conformance*`, every cargo under `nice` and `CPUQuota=300%`. The unit costs and totals are in the spec, "Cost".

## Risks

| Risk | Mitigation |
| ---- | ---------- |
| The number of defects is unknown: 783 rules have no named test | findings are sorted before fixing (T60); phase 4 has three tasks and T60 splits them if more than about 15 findings fall on one, before any fix starts |
| A row cites a weak test and the ledger looks complete | the class rules, the reading of every `definition` row, and the broken-behaviour sample per lane (T66) |
| Lanes write to the behaviour instead of the rule | the brief forbids it; the reviewer compares each new case with the rule's text, not with the run |
| `spec-closure` still changes texts when the ledger exists | the start condition; after it, the fingerprint finds each changed rule |
| Later features pay for the guard: each edited rule needs its row confirmed | one line per rule, and the failure prints it |
| XSPICE edge times depend on its analog step | decks fix the step; the bound is stated, never widened |
| A checked library corrupts memory and the kit reports a wrong section | stated in the report's last lines; the kit is a test tool, not a sandbox |
