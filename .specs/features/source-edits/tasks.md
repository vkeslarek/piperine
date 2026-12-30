# Source Edits Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: activate it by name and follow its Execute flow and Critical
Rules. If the skill cannot be activated, STOP and tell the user.

---

**Spec**: `spec.md` (approved 2026-12-29). **Design**: `design.md`. **For**: v0.6.
**Base**: `main` once v0.5.0 is on it.

**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`
**Run guards**: `cargo test -p piperine-repository-guards`
**Run edits**: `cargo test -p piperine-language --test source_edits`
**Run language**: `cargo test -p piperine-language`
**Run api**: `cargo test -p piperine-api --test project_edits`
**Run python**: the installed-package `pytest` of `piperine-python`, the file `test_edits.py` alone

Executors: **Sonnet** for every task, one commit each; an independent **Opus** verifies each phase; **Fable** writes
the Book text of T12. At most four agents. Environment and the rules of `CLAUDE.md` as in every feature: a worktree
and a target directory a lane, `PIPERINE_CACHE_DIR` beside it, no `pkill`, no `git stash`, never kill a parent
process.

- **Nobody writes the POM.** No task adds a `&mut` path into `pom/`, and no task stores layout in the POM; the
  boundaries guard gets one line for `edit/` (reads `msl` and `pom`, is read by nobody in the crate).
- **Few tests, in seconds.** One target in `piperine-language`, `source_edits`, holds P1 to P7 as tables of cases,
  one `#[test]` a property. It reads text and compares text: no device is built, no solver runs. The whole target
  runs in under ten seconds; a slower run is a defect to profile, not to accept. One small target in `piperine-api`
  and one file in Python hold only what those layers add (files written, the surface). No task adds another target.
- **A case is a row.** The fixtures (`piperine-language-fixtures`: `EditCases`, `EditCorpus`, `EditGenerator`) hold
  the source texts, the batches and the texts expected; a task adds rows, not test functions.
- **No formatter change.** `msl/format.rs` and the printer's layout are read and not edited. The blank line between
  `use` lines stays the formatter's (the note in the spec).
- **No special case for a spelling.** No task writes the name of a module, a package or a namespace in `edit/`.

## Execution plan

```
Phase 1   Lane A: T1 -> T2 -> T3                         (changes, layout, the first verbs and the guard)
Phase 2   Lane A: T4 -> T5 -> T6                         (every list, rename, every refusal)
          Lane B: T7, T8                                 (the pairing, the origin; after T1, beside lane A)
Phase 3   Lane A: T9                                     (the example and the random run; after T6 and T7)
          Lane C: T10 -> T11                             (api, Python; after T6)
Phase 4   T12 (texts), T13 (verification, the full gate once)
```

Lane B touches `edit/pairing.rs` and `edit/origin.rs` alone; lane A owns every other file of `edit/`.

## Phase 1

### T1. Text changes, the splice and the inverse

- **Does**: creates `crates/piperine-language/src/edit/` with the data of the surface (`EditBatch`, `Edit`, `Place`,
  `NewMember`, `TextChange`, `FileChanges`, `EditAnswer`, `EditRefusal`; plain data, `serde`) and the one splice
  routine: changes of a file sorted and not overlapping, applied in one pass, the inverse computed from the bytes
  replaced. Creates the target `source_edits` with its `//!` header and the fixtures' types.
- **Spec**: SED-01, SED-12 (shape), SED-13, SED-19.
- **Proof**: P2 and P3 on hand-made changes over texts with comments, tabs, `\r\n`, a byte order mark and one-line
  bodies; an overlap is refused.
- **Gate**: Build, Run edits, Run guards.

### T2. How a list is written, and the text of a new member

- **Does**: `ListLayout` (delimiters, separator, one line or many, indentation bytes, blank lines between the last
  two members, the place after a sibling and after its end-of-line comment; read from the tokens between spans the
  POM has) and `MemberText` (a syntax node built from a `NewMember`, printed by `SyntaxPrinter`, re-indented, raw
  names from the lexer's word table).
- **Spec**: SED-02, SED-03, SED-04.
- **Proof**: rows of P1's layout table: each of the eight lists, written on one line, on many, empty, closed
  (`{}`), with and without blank lines; the text of each member kind.
- **Gate**: Build, Run edits.

### T3. `Set`, `Clear`, `Insert`, `Remove` in a module, and the guard

- **Does**: `SourceEditor` runs a batch against one reading: each edit to changes, the splice, reading B built over
  `MemorySources`, `EditGuard`. Lists of this task: a module's body, an instance's connections and bindings. The
  guard holds SED-06 whole: asked members present with the asked content; every declaration not removed is there;
  every untouched name resolves as before; **every name inside a changed range is found, else the resolver's own
  `E0161` is the refusal**. The map by edit (old declaration to new). The comments of a removed member (SED-23).
  A batch is judged after all its edits; an edit may name a member an earlier edit inserts.
- **Spec**: SED-06, SED-09, SED-11, SED-12, SED-14, SED-15, SED-23.
- **Proof**: P1 for these lists and slots; P3 for each (apply, inverse, same bytes; insert then remove, set there
  and back); a `use` and the instance that needs it in both orders; a type error passes with its diagnostic; a
  name not found that the text already had does not stop a batch.
- **Gate**: Build, Run edits, Run language.

**Phase 1 verification (Opus)**: the criteria above against the code; no write into `pom/`; the guard cannot be
skipped by any path of `SourceEditor`.

## Phase 2

### T4. The other lists

- **Does**: file items (module, alias, `use`, `mod` with its new file, and the file named for deletion on
  `Remove`), ports, the body of a generation and `Insert` of a generation, attributes, the group of a `use`; the
  slots left (types, defaults, the module an instance names, the bound of a `for`, attribute arguments).
- **Spec**: the tables of "The vocabulary"; SED-08 (an edit inside a `for` is one edit of one line), SED-10.
- **Proof**: P1 and P3 rows for each; "make a block, give it a pin" as one batch (a port, and a connection in each
  instance).
- **Gate**: Build, Run edits.

### T5. `Rename`

- **Does**: the name at its declaration and at every path segment of the package that resolves to it, found by
  the link and never by the spelling (globs, `r#`, a name shadowed elsewhere is not touched); the answer says when
  the declaration is visible outside the package.
- **Spec**: the `Rename` row; SED-06 (capture is refused); the edge cases of `pub`, globs and a file that does not
  parse.
- **Proof**: P1 and P3 rows (there and back gives the bytes): a signal, an instance, a module used in two files, a
  param used in an `analog` block, a port; a capture refused with each use listed.
- **Gate**: Build, Run edits.

### T6. Every refusal

- **Does**: the rows of SED-07 as diagnostics of one new family (the first free block of numbers; the task finds where the
  front end's codes are declared and listed, and adds these the same way, with the list the documentation guard reads), each with its span and
  help line. If the base's `E0161` has no help line naming the `use` to add, this task adds it in the checker, for
  every reader.
- **Spec**: SED-07, SED-10, SED-14.
- **Proof**: P7, one row a refusal: code, span, help line; after each, the text is untouched.
- **Gate**: Build, Run edits, Run language.

### T7. The pairing of two readings (lane B)

- **Does**: `ReadingPairing`: same path and kind; then everything the same and one candidate on each side (kind,
  module named, every connection, every binding, every attribute, type and default; the name alone differs in one
  module, or the place alone differs with one name); the rest gone and new. Layout and plain comments are not
  compared. A function of the two texts alone.
- **Spec**: SED-16, SED-17, SED-18.
- **Proof**: P5's table: rename by hand; move by hand; rename with one binding changed (not paired); two candidates
  (not paired); two names swapped (paired by path, as written); a member of a generation; a connection kept by
  port name when a port is added in the middle.
- **Gate**: Build, Run edits.

### T8. Where an elaborated path comes from (lane B)

- **Does**: `AuthoredOrigin`: for a path of the elaborated tree, the declaration and the chain between (each
  generation, instance and alias, with span and package), by a walk of the POM along the path. First measures
  whether `IrOrigin` already gives it; the walk is the answer if it does not.
- **Spec**: SED-08.
- **Proof**: three rows in `source_edits`: a copy of a `for`, an instance two modules deep, an instance through an
  alias of `std`.
- **Gate**: Build, Run edits.

**Phase 2 verification (Opus)**: each row of SED-07 has a case; the pairing never pairs on a partial match (the
user's words in SED-16); no name of a module or package in `edit/`.

## Phase 3

### T9. The example and the random run

- **Does**: P6, the nine steps of the spec's example, text for text, the pairing of step 5 and the four cases of
  step 9 included. P4: `EditGenerator`, a fixed-seed generator of batches over every verb and list, run over
  `EditCorpus` (the MSL of `std`, the spec corpus, the Book's listings, the conformance cases, and copies of the
  designs of Volterine's tests kept as fixtures); for each batch either a refusal of SED-07, or P1, P2, P3, every
  plain comment once and in order, and SED-05 (a file `fmt` left alone is left alone after). The count of batches
  is set so the whole target stays under ten seconds; the seed and the count are constants of the fixture.
- **Spec**: SED-05, the Proof table.
- **Proof**: itself. A failure prints the seed, the file and the batch, so one row reproduces it; every defect it
  finds is repaired in the task that owns the code and gets a row of its own.
- **Gate**: Build, Run edits (timed), Run language.

### T10. `Project::edit` (lane C)

- **Does**: `piperine-api`: the reading of a project, `Project::edit(batch) -> EditAnswer`, the files written each
  whole by rename, all or none, new files created and named files deleted; undo as `Project::apply(inverse)`,
  refused on a text that is not the one the batch produced; a `Session` sees the new text at its next run.
- **Spec**: SED-13, SED-20.
- **Proof**: target `project_edits`, three cases on a temporary directory: a batch over two files, its undo back
  to the bytes, a file changed on disk between reading and edit refused as old. No run of a design.
- **Gate**: Build, Run api.

### T11. Python (lane C)

- **Does**: the same surface in the Python host, the batch and the answer as plain data; rows in
  `host_surface.tsv`.
- **Spec**: SED-20.
- **Proof**: `test_edits.py`, one test: the example's steps 2, 6 and 8 through Python, text for text.
- **Gate**: the `maturin` build of the wheel, Run python, the host-surface guard.

**Phase 3 verification (Opus)**: the random run is not narrowed to pass (every verb and list drawn; refusals
counted and below a bound written in the fixture); times measured.

## Phase 4

### T12. Texts

- **Does**: `docs/pom/edits.md` (the guide for tool authors: places, verbs, the answer, the pairing, the example)
  and its line in `docs/pom/index.md`, whose "What the POM does not do" now points to it; a Book section written
  by Fable, its listings held by rows of `tests/book/inventory.tsv`; `ARCHITECTURE.md` (the owner type of the
  step), `CLAUDE.md` (one line in the crate table), `ROADMAP.md`. The Book and Spec artifacts are republished and
  the user reviews the Book change before the merge.
- **Gate**: Build, the `book` target, Run guards.

### T13. Verification and the gate

- **Does**: Opus judges every SED criterion against its test (author is not verifier), then the full gate of
  `CLAUDE.md`, once: the Build line with the `--no-run` lines, `cargo test --workspace`, the buck stage. No other
  feature's proofs are rerun; a failed target is rerun alone.
- **Hands to**: Volterine, which then replaces its generator of whole files (its own feature, in its own
  repository).

## Criteria to tasks

| Criterion | Task |
| --------- | ---- |
| SED-01, SED-13 | T1 |
| SED-02, SED-03, SED-04 | T2 |
| SED-06, SED-09, SED-11, SED-12, SED-14, SED-15, SED-23 | T3 |
| the vocabulary's tables, SED-08 (edits), SED-10 | T4 |
| `Rename` | T5 |
| SED-07 | T6 |
| SED-16, SED-17, SED-18 | T7 |
| SED-08 (origin) | T8 |
| SED-05, P4, P6 | T9 |
| SED-19 | T1, guards |
| SED-20 | T10, T11 |
| SED-21 | the "No formatter change" rule; T13 checks the diff |
| SED-22 | `lang-server`, which comes after; nothing here |
