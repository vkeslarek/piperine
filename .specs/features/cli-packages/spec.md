# CLI Packages and Outputs Specification

> **Refine before execution (user, 2026-11-29).** Written before `code-clarity` (renamed crates and types, no language special cases, `std` declarations), before `device-abi-simplification` and the other features queued ahead of it; re-read it against the code of the day and amend it before planning tasks. V1 position: 8 in the order of `ROADMAP.md`. Runs together with `device-plugins`: packages extend the tooling, as in Rust.

**Approved**: 2026-11-18 - user: "Sobre as open questions, vou de aceito todas ok?" (every open question takes its recommended option; exceptions noted where the user decided otherwise)

**Refined**: 2026-12-24, against `all-join` 7d89d69d7 (spec-closure, the host features and the SPICE library). The refinement is the section "Refinement of 2026-12-24" below: what the first text got wrong, what the code already does, each amendment (A1 to A19) and the questions P1 to P10 it leaves with the default the plan uses. The approval above is of the first text; it does not approve the refinement. `device-plugins` is not part of this plan (A1).

**Size:** L, 47 tasks in `tasks.md` (the first text said M, about 26). Part of the host-iii group (`.specs/features/host-iii/spec.md` holds the group's "Gaps closed" table).

## Questions answered (user, 2026-11-18: every recommendation accepted - "Sobre as open questions, vou de aceito todas ok?")

| # | Question | Options | Recommendation |
| - | -------- | ------- | -------------- |
| Q1 | "Plugin scripts" (H10): the plugin system was removed (user, `solver-restructure`: "plugin pro enquanto vai embora"). What closes the item? | (a) external subcommands, as Cargo does: `piperine <name> [args]` with `<name>` not a built-in command runs `piperine-<name>` found on `PATH`, with the project root in `PIPERINE_ROOT`; (b) scripts declared by a package: `[scripts] <name> = "<command>"` in `Piperine.toml`, run by `piperine x <name>`; (c) retire the item with the plugin system: `GAPS.md` drops it, citing the user's removal | **(a)**. It needs no plugin system, no manifest key and no trust model; a team ships a tool as a binary. With (b), CLP-08 is rewritten around the table; with (c), CLP-08 is dropped and H10's row is closed by the decision |
| Q2 | The REPL (H10) | (a) `piperine repl`: a line shell over a session with the commands `open <run>`, `set <path>=<value>`, `run`, `continue <stop>`, `print <path>`, `info`, `quit`, each a call of `piperine-api`; (b) the REPL is Python's: `piperine repl` starts Python with `piperine` imported and the project opened (needs `python-host`); (c) none: the item is closed by `python-host`'s interactive use | **(b)** if `python-host` is approved, else **(a)**. A second command language duplicates a host language; Python's REPL is the one users know. With (a), CLP-09 holds; with (b), CLP-09 becomes a launcher criterion and moves after `python-host` |
|  | **Resolved (user, 2026-11-18): (a), the Rust line shell.** User, 2026-11-18, verbatim: "Eu acho que podemos fazer tudo em RUST por enquanto e DEPOIS pensamos em integrar python. Senão cada mod da api do host vai tomar mais tempo ainda". A Python REPL comes with `python-host`, later. |  |  |
| Q3 | How does a run ask for a PNG or a terminal plot? | (a) the `plot` path's extension: `.svg` (today) or `.png`; `plot = "-"` (or `--plot -`) draws a text plot on standard output; (b) a separate key `plot_format` | **(a)**. One key, the format read from what the user wrote |

## Refinement of 2026-12-24

The user's answers Q1 (a), Q2 (a) and Q3 (a) stand as written above. Everything below is the planner's reading of the code of 7d89d69d7; nothing here is a user decision.

### What the first text got wrong

| # | The first text | The code and documents of today |
| - | -------------- | ------------------------------- |
| F1 | The REPL story and its criteria (CLP-10) describe Q2 (b), a Python launcher, although the user resolved Q2 to (a) the same day | The story is rewritten for the Rust line shell (A2). `python-host` is delivered, and its REPL is Python's own; `piperine repl` does not start it |
| F2 | "`piperine` has seven commands" | Nine: `check`, `build`, `run`, `test`, `new`, `clean`, `fmt`, `info` and `py` (`crates/piperine-cli/src/cli.rs`, `COMMANDS` and `py_command`) |
| F3 | The Q table numbers plugin scripts CLP-08 and the REPL CLP-09 | The criteria and the traceability table number them CLP-09 and CLP-10; CLP-08 is the plots. The Q table is kept verbatim; the body's numbers are the ones in force |
| F4 | `add --git` "with none or more than one of `--rev`, `--tag`, `--branch`" is a usage error | `docs/spec` §3.6.7: a git dependency takes at most one, and none means the repository's default branch. The manifest reader accepts it (`GitRef::DefaultBranch`). None is allowed (A3) |
| F5 | "WHERE ngspice is absent the test SHALL print the harness's skip line" | `CLAUDE.md`, gate policy: a missing ngspice fails the parity targets and the twins. The raw test fails without ngspice (A4) |
| F6 | The Independent Test `cargo test -p piperine-cli --test book --test docs` | There is no target `docs`. The Book is held by `cargo test -p piperine --test book` (`tests/book/`) and `cargo test -p piperine-cli --test book` |
| F7 | Sources: `crates/piperine-cli/src/render/` holds the formats | The CSV table, the JSON record and the geometry of a plot moved to `piperine-api` (`csv_table.rs`, `json_record.rs`, `plot.rs`); the CLI keeps the text table, the record line and the SVG text. The raw writer goes to `piperine-api` (A5) |
| F8 | "the cache under `deps`" | The cache is `<root package>/target/deps/<url>/{db,<commit>}`. `piperine clean` removes `target`, so it removes the cache (edge case added, A6) |
| F9 | A raw file "of the run's table", with `flags real or complex` | An `ac` table holds `mag(x)` and `phase(x)` in degrees, two real columns, not a complex one; an `op` table is rows of `signal`, `value`. The raw writer builds its vectors from those (A7, A8) |
| F10 | "the 7 twins" | The corpus `tests/e2e/twins/` holds more than seven; the seven are `divider`, `isrc_r`, `diode_series`, `diode_iv`, `diode_rev`, `ac_rc`, `tran_rc` (`BEFORE_THE_LONG_RUN` of `crates/piperine-cli/tests/twins.rs`). Three of them are `op` runs, so an `op` raw file is in scope (A8) |
| F11 | `P0010` for a raw file of "`sp`, `pz`, `tf` or `sens`", and for "a carrier of a type other than `bool` or an integer" | Tables also hold `f16`, `f32`, `f128`, integers wider than 64 bits and composite values (`TableCell`); a plot already reads them through `Table::plotted` and `Table::expanded`. The raw writer reads them the same way and refuses only a leaf that is text (A9) |
| F12 | `--locked` and `--offline` "to `check`, `build`, `run` or `test`" | `info`, `fmt` and `clean` resolve the package too (`Locate::package`), and so will the new commands. The two switches go where `--project` goes (A10) |
| F13 | "Depends on `python-host` for CLP-10 under Q2 (b)"; "`host-iii` for `continue`" | Q2 is (a): no dependency on `python-host`. `host-iii` is in the base: `Session::run_until`, `continue_to`, `set`, `read`, `table` exist |
| F14 | Size M, about 26 tasks | 47 tasks: the run keys are registered in ten places (the request, its rules, the run table, the flags, the batch refusal, the Python host's keyword table), and a PNG needs a rasterizer |

### What the code of today already does

| Requirement | Already there | Still to build |
| ----------- | ------------- | -------------- |
| CLP-01, CLP-02 | `ProjectManifest` reads and validates a manifest with spans (`E0170`, `E0171`); the resolver gives `E0172` for a path with no manifest and `E0173` for another package name | editing the file; the commands |
| CLP-03, CLP-04 | `ResolverOptions { update }` resolves every reference again and rewrites the lockfile; a `rev` resolves to itself; the lockfile is rewritten only when its text changes; `PackageGraph` holds every package with its manifest and commit | updating one package; reporting what changed; the tree; the commands |
| CLP-05 | a dependency whose locked commit is checked out under `target/deps` is read without opening the repository, so such a build already touches no network; a failed resolution writes no lockfile | the two switches; refusing instead of fetching or writing |
| CLP-06, CLP-07 | `Table`, `Probe` (node, flow, discrete net), `Table::plotted` and `Table::expanded`; the run keys `csv`, `records`, `plot` with their flags; `Session::table` | the keys `raw` and `raw_format`; the writer; the round trip through ngspice |
| CLP-08 | `Plot` (the geometry, in `piperine-api`), `Plot::family` for a sweep, `SvgPlot`; `P0010` for a plot of `op`, `tf`, `pz`, `sens`, `noise`, `sp` | reading the format from the path; the PNG; the text plot |
| CLP-09 | nothing: an unknown command is clap's usage error, exit 2 | all of it |
| CLP-10 | `Session::open`, `set`, `run`, `run_until`, `continue_to`, `read`, `table`, `metadata`; `piperine info` prints seven tables of a design | the shell |
| CLP-11, CLP-12 | the Book's chapters "The command line" and "Files, modules and packages", held by `tests/book/{cli,packages}.rs` and `crates/piperine-cli/tests/book.rs` | the new listings; `GAPS.md` H10 |

### Amendments

| # | Amendment | Why |
| - | --------- | --- |
| A1 | `device-plugins` is planned apart. The first text's "runs together with `device-plugins`" is dropped | the brief of 2026-12-24; `ROADMAP.md` marks `device-plugins` "much later" |
| A2 | CLP-10 is the line shell of Q2 (a): `piperine repl [<run>]` with `open`, `set`, `run`, `continue`, `print`, `info`, `quit` | F1 |
| A3 | `add --git <url>` with none of `--rev`, `--tag`, `--branch` adds a dependency on the default branch; more than one is exit 2 | F4, §3.6.7 |
| A4 | The raw round trip fails when ngspice is not on `PATH` | F5 |
| A5 | The raw writer, the rule of the plot's format and the package operations live in `piperine-api`; the CLI parses, calls and prints | `CLAUDE.md`: every rule of what a run prints lives in `piperine-api`; F7 |
| A6 | Edge case: after `piperine clean`, `--offline` fails for a git dependency, naming it | F8 |
| A7 | An `ac` raw file holds, per printed signal, one complex vector `mag * (cos(phase), sin(phase))`, the phase in radians from the table's degrees; a column of an operating-point variable is a complex vector with imaginary part 0 | F9 |
| A8 | An `op` raw file is one plot of one point with one variable per row of the table. `dc`, `ac`, `transient`, `pss` and `noise` are one plot over their scale. `tf`, `pz`, `sens` and `sp` are refused (`P0010`), and so is `raw` on a batch (`sweeps`, `mc`, `optimize`) | F9, F10 |
| A9 | A cell is written as the plot reads it: a number of any width as the nearest `f64`, a `bool` as 0 or 1, a composite as one vector per numeric leaf, an absent or unknown value as NaN. A leaf that is text is refused (`P0010`), naming the signal | F11 |
| A10 | `--locked` and `--offline` are flags of every command that takes `--project`: `check`, `build`, `run`, `test`, `clean`, `fmt`, `info`, `add`, `remove`, `tree`, `update`, `repl` | F12; one rule instead of a list |
| A11 | A `--locked` refusal is `E0176` ("a lockfile that cannot be used: ... one that cannot be written") and an `--offline` refusal is `E0172` ("a dependency that cannot be located: ... a repository that cannot be fetched"). `docs/spec` is not changed | both conditions are already in the table of §3.6 |
| A12 | A variable of a raw file is named `v(<path>)` for a node, `i(<path>)` for a flow (the table's own label) and by its column name otherwise; the scale is `time`, `frequency`, or the swept param's path. Letter case is kept | tried on ngspice-47, 2026-12-24: it loads such a file in both forms, finds `v(top.out)` for `v(Top.out)`, and reads NaN |
| A13 | The `Date:` line of a raw file is the UTC time of the write; a test compares the file without that line | the first text asks for a date; a run's standard output stays deterministic |
| A14 | `update <name>` names a package of the lockfile; a name that is none is exit 1, naming it and listing the locked packages | the lockfile is keyed by package name and source, and holds transitive packages a dependency key does not name |
| A15 | `add --git` without a name takes the last segment of the URL, less a trailing `.git`; `add` fetches a git source before it edits the manifest and, for `--git` and `--path` alike, writes `package = "<name>"` when the located package's name is not the key. `add` writes no `version` key | amended 2026-12-24: without `package` the manifest `add` wrote did not resolve (`E0173`) |
| A16 | `remove` leaves the `[dependencies]` header in place, also when the table is then empty | so that `add` then `remove` is byte-identical on a manifest that had the header (`examples/buck`) |
| A17 | A PNG is drawn by the CLI's own rasterizer over the `Plot` geometry, with an embedded bitmap font: the same panels, series, lanes, ticks, labels and legend at the same coordinates and size as the SVG, not the same letter shapes | no rasterizer of SVG text without a font stack; see P2 |
| A18 | The terminal plot is 100 columns by 24 rows for each panel, one mark per series (`*`, `+`, `o`, `x`, `#`, `@`, `%`, `&`), the range of each axis on its border, a legend line per series, and one row per discrete lane | the first text gives only the width and the limit of 8 |
| A19 | The REPL prints its prompt only when standard input is a terminal; a line that fails is reported and the shell goes on; the exit code is 1 when any line failed, else 0 | a piped session is data and has an exit code a script can read |

### Questions left with the user (the plan uses the default)

| # | Question | Default the plan uses | Tasks an answer changes |
| - | -------- | --------------------- | ----------------------- |
| P1 | The manifest editor: the crate `toml_edit` (0.25.21, MIT OR Apache-2.0, in `~/.cargo/registry`, not in `Cargo.lock`; it moves `toml_datetime`, `toml_parser` and `toml_writer` to newer patch versions, all in the registry), or a splice of the text by the spans the manifest reader already has | `toml_edit` | T1, T9, T10 |
| P2 | The PNG: the CLI's own rasterizer and bitmap font with `flate2` and `crc32fast` (both already in `Cargo.lock`, MIT OR Apache-2.0), or the `resvg` stack over the SVG (in the registry, not in the lock, MPL-2.0 and a font database of the machine) | own rasterizer (A17) | T1, T26 to T30 |
| P3 | The names in a raw file (A12): ngspice's `v(...)` and `i(...)` around the paths, or the bare column names | `v(...)`, `i(...)` | T21, T25 |
| P4 | A raw file of an `op` run (A8), and none of a batch | as A8 | T21, T23 |
| P5 | The reach of `--locked` and `--offline` (A10) and their codes (A11) with no change to `docs/spec` | as A10, A11 | T5, T12, T13 |
| P6 | A git dependency added with no reference (A3) | allowed | T16 |
| P7 | `remove` keeps an empty `[dependencies]` (A16) | kept | T10 |
| P8 | `piperine clean` removes the git cache, so an offline build after it fails (A6). Moving the cache out of `target` is not planned | documented | none |
| P9 | The REPL has no line editing or history (no crate for it is in the registry) and exits 1 when a line failed (A19) | as A19 | T36 to T38 |
| P10 | An external command killed by a signal exits 1 with a line on standard error; `piperine --list` prints the built-in commands, then each `piperine-*` found on `PATH`, once, sorted | as stated | T33, T34 |

## Problem Statement

`piperine` has nine commands (`check`, `build`, `run`, `test`, `new`, `clean`, `fmt`, `info`, `py`; the first text said seven, F2). A dependency is added by editing `Piperine.toml` by hand; there is no way to see the dependency tree, update a locked dependency, refuse a lockfile change in CI (`--locked`) or build without the network (`--offline`), although `piperine-project` resolves git dependencies and writes a lockfile (MD-58, MD-59). A run writes text, CSV, JSON Lines and SVG; it cannot write ngspice's raw format (so ngspice's and other waveform viewers cannot open it), nor a PNG or a terminal plot. Plugin scripts and a REPL existed in the PHDL era and left with the plugin system and Python (`GAPS.md` H10). Python came back as a host (`python-host`, delivered); the plugin system did not.

## Goals

- [ ] `piperine add`, `remove`, `tree` and `update` manage dependencies as `cargo` does, keeping the manifest's comments.
- [ ] `--locked` and `--offline` make a build reproducible and network-free, loud when they cannot.
- [ ] A run writes an ngspice raw file that ngspice itself loads back with the same values.
- [ ] A run draws a PNG or a terminal plot.
- [ ] Plugin scripts and the REPL are closed by the user's answers to Q1 and Q2.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| A package registry (`piperine publish`, versions resolved by semver from an index) | Not in `GAPS.md`; dependencies are path and git (MD-58) |
| The plugin system (trust, permissions, device plugins) | Removed by the user; Q1 (a) needs none |
| Python itself | `python-host`, delivered; the run keys `raw` and `raw_format` are command-line keys there, as `csv` and `plot` are |
| Device plugins | `device-plugins`, planned apart (A1) |
| A `version` key written by `add`; line editing and history in the REPL | A15, P9 |
| A raw file of a batch | A8 |
| A raw file of an `sp`, `pz`, `tf` or `sens` result | The raw format's plots are vectors over a scale; those results are tables of another shape. Refused naming the analysis |
| Interactive plot windows | A file or the terminal only |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Plugin scripts | external subcommands (Q1 (a)) | Q1 recommendation | y - user, 2026-11-18 |
| REPL | a Rust line shell over `piperine-api` (Q2 (a)) | the user's answer | y - user, 2026-11-18 |
| Plot formats | by the `plot` path's extension, `-` for the terminal (Q3 (a)) | Q3 recommendation | y - user, 2026-11-18 |
| Editing the manifest | a format-preserving TOML editor: comments, order and spacing of untouched lines stay byte-identical | a user's manifest is source; `cargo add` behaves so | n - planner |
| `add` sources | `--git <url>` with at most one of `--rev`, `--tag`, `--branch` (A3), or `--path <dir>`; the name defaults to the target's `[package] name` for a path and to the URL's last segment for git (A15) | the two sources MD-58 has; §3.6.7 | n - planner |
| `--locked` | fails when the lockfile is missing or would change, before any write | Cargo's meaning | n - planner |
| `--offline` | no network call; a git dependency is taken from the cache at its locked commit; fails naming the dependency when it is not cached | Cargo's meaning | n - planner |
| Raw format | ngspice's binary raw by default; `raw_format = "ascii"` for the text form; the run key `raw` with the flag `--raw` | ngspice writes binary by default; both are documented by ngspice | n - planner |
| A discrete signal in a raw file | written as the plot reads it: a number or a `bool` as a real vector, a composite as its numeric leaves, absent or unknown as NaN; a text leaf refused naming the signal (A9) | the raw format has no digital type; a silent drop would lose a printed signal | n - planner |
| The refinement's defaults | P1 to P10 of "Questions left with the user" | each is the cheapest option consistent with `docs/spec` and the code | n - planner, 2026-12-24 |

**Open questions:** Q1 to Q3 were answered 2026-11-18 (see the top of this file). The refinement leaves P1 to P10, each with the default the plan uses; none blocks the lanes.

**Implicit-requirement dimensions.** Input validation and bounds: CLP-01 AC 3 to 5, CLP-02 AC 2, CLP-07 AC 4. Failure and partial-failure states: CLP-01 AC 6 (a failed resolve leaves the manifest unchanged). Idempotency and retry: CLP-03 AC 2 (`update` with nothing new changes nothing). Auth and rate limits: N/A, git auth is the user's git configuration. Concurrency and ordering: N/A, one command at a time. Data lifecycle: CLP-04 (the lockfile). Observability: CLP-03 AC 1 (each updated dependency printed). External-dependency failure: CLP-05 (network down, `--offline`), CLP-07 AC 5 (ngspice absent fails the oracle, A4), CLP-09 AC 1 (an external command that fails or is killed). State-transition integrity: CLP-01 AC 6.

---

## User Stories

### P1: Add and remove a dependency ⭐ MVP

**User Story**: As a package author, I want `piperine add` and `piperine remove`, so that I never hand-edit `Piperine.toml` for a dependency.

**Why P1**: H10.

**Acceptance Criteria**:

1. WHEN `piperine add [<name>] --git <url>` runs in a package with at most one of `--rev`, `--tag`, `--branch` THEN the system SHALL add the dependency to `[dependencies]`, resolve it, update the lockfile and exit 0 (CLP-01; A3, A15)
2. WHEN `piperine add --path <dir>` runs THEN the system SHALL add a path dependency named by the target's `[package] name` (CLP-01)
3. IF the dependency's name is already in `[dependencies]` THEN the system SHALL exit 1 with `P0010` naming it and change nothing (CLP-01)
4. IF `--git` is given with more than one of `--rev`, `--tag`, `--branch`, or both or neither of `--git` and `--path` are given, or one of the three is given with `--path` THEN the system SHALL exit 2 naming the flags (CLP-01; A3)
5. IF `--path` names a directory with no `Piperine.toml` THEN the system SHALL exit 1 with the package error the resolver gives (CLP-01)
6. IF the resolution fails THEN the system SHALL leave `Piperine.toml` and the lockfile byte-identical and exit 1 with the resolver's error (CLP-01)
7. The system SHALL keep every comment and every untouched line of `Piperine.toml` byte-identical when it adds or removes a dependency (CLP-01)
8. WHEN `piperine remove <name>` runs THEN the system SHALL remove the dependency from `[dependencies]` and its entries from the lockfile, and exit 0 (CLP-02)
9. IF `<name>` is not a dependency THEN the system SHALL exit 1 with `P0010` naming it and listing the dependencies (CLP-02)
10. WHEN `piperine remove` empties `[dependencies]` THEN the system SHALL keep the table's header (CLP-02; A16)

**Independent Test**: in a copy of `examples/buck`, `piperine add --path ../rc` then `piperine remove rc` leaves `Piperine.toml` byte-identical to the start.

---

### P1: See and update the dependency tree ⭐ MVP

**User Story**: As a package author, I want `piperine tree` and `piperine update`, so that I see what I depend on and move it forward on purpose.

**Why P1**: H10.

**Acceptance Criteria**:

1. WHEN `piperine tree` runs THEN the system SHALL print the package as `<name> v<version>`, then each dependency two spaces deeper than its dependent as `<package> v<version> (path <path as written>)` or `<package> v<version> (git <url> <40-digit commit>)`, in manifest order, a package seen twice marked ` (*)` after its first listing and not expanded again, and a dependency whose key is not the package's name written `<key>: <package> ...` (CLP-03)
2. WHEN `piperine update` runs THEN the system SHALL re-resolve every git dependency to the current commit of its `branch`, its `tag` or the default branch, rewrite the lockfile, and print one line `updated <package> <old commit> -> <new commit>` per package whose commit changed (CLP-03)
3. WHEN `piperine update <name>` runs THEN the system SHALL resolve again the packages of the lockfile named `<name>` only; IF no package of the lockfile has that name THEN it SHALL exit 1 with `P0010` naming it and listing the locked packages (CLP-03; A14)
4. WHEN nothing changed upstream THEN `piperine update` SHALL leave the lockfile byte-identical and print nothing (CLP-03)
5. WHEN a dependency is pinned by `rev` THEN `piperine update` SHALL leave it at that commit (CLP-04)

**Independent Test**: a package with a git dependency on a local bare repository; a new commit on its branch, then `piperine update`, moves the lockfile to it.

---

### P1: Reproducible and offline builds ⭐ MVP

**User Story**: As a CI owner, I want `--locked` and `--offline` on every command that resolves, so that a build uses exactly the lockfile and no network.

**Why P1**: H10.

**Acceptance Criteria**:

1. WHERE `--locked` is given to a command that takes `--project` (A10) the system SHALL fail with exit 1 and `E0176`, naming the dependency, when resolving would change or create the lockfile, and SHALL not write the lockfile (CLP-05; A11)
2. WHERE `--offline` is given the system SHALL make no network access, and take each git dependency from the cache at its locked commit (CLP-05)
3. IF `--offline` is given and a git dependency's locked commit is neither checked out nor held by the cached repository THEN the system SHALL fail with exit 1 and `E0172`, naming the dependency and the commit (CLP-05; A11)
4. IF `--offline` is given and a git dependency has no lockfile entry THEN the system SHALL fail with exit 1 and `E0172`, naming the dependency (CLP-05)
5. WHERE neither switch is given the system SHALL resolve as it does today: the same lockfile bytes and the same errors (CLP-05)

**Independent Test**: with the cache filled and the git URL made unreachable, `piperine build --offline --locked` succeeds; with the cache cleared it fails naming the dependency.

---

### P1: ngspice raw output ⭐ MVP

**User Story**: As a designer, I want a run to write ngspice's raw format, so that I open it in the viewers I already use.

**Why P1**: H10; the raw file is ngspice's interchange.

**Acceptance Criteria**:

1. WHEN a run gives `raw = "<file>"` (or `--raw <file>`) THEN the system SHALL write the run's table as one ngspice raw plot: title, date, plot name, flags `real` or `complex`, the number of variables and points, the variables with their names (A12) and types (`time`, `frequency`, `voltage`, `current`, `notype`), then the values, and print `wrote <file>` after the table (CLP-06)
2. WHEN the run is `ac` THEN the system SHALL write complex values, each `mag * (cos(phase), sin(phase))` of the table's columns, and the type `frequency` for the scale (CLP-06; A7)
   - WHERE `raw` is `-` the system SHALL write the raw file, and nothing else, on standard output, and the report of the run on standard error (amended 2026-12-24)
   - WHERE `csv` or `records` is `-` the system SHALL do the same with the CSV table or the JSON Lines records; IF two of `raw`, `csv`, `records` and `plot` are `-` THEN it SHALL report `P0010` naming them (amended 2026-12-24)
3. WHERE `raw_format = "ascii"` (or `--raw-format ascii`) is given the system SHALL write ngspice's text raw form; otherwise, and for `"binary"`, its binary form: IEEE 754 doubles, little-endian, point by point; IF `raw_format` is another text, or is given without `raw` THEN the system SHALL report `P0010` naming the key (CLP-06)
4. IF `raw` is given to an `sp`, `pz`, `tf` or `sens` run or to a batch, or a printed signal has a leaf that is text THEN the system SHALL report `P0010` naming the key and the analysis, the batch key or the signal (CLP-07; A8, A9)
5. WHEN ngspice loads the raw file written by each of the 7 twins (F10) and prints every vector with 17 digits THEN each value SHALL equal the value the run wrote, bit for bit, in the binary form, and SHALL agree with it under the contract of its domain in the text form; IF ngspice is not on `PATH` THEN the test SHALL fail (CLP-07; A4)
6. WHEN the run is `op` THEN the system SHALL write one plot of one point with one variable per row of the table (CLP-06; A8)

**Independent Test**: in `tests/e2e/twins/`, `piperine run tran_rc.msl --analysis transient --stop 10e-6 --max-step 1e-8 --print-step 1e-7 --print out --raw out.raw`, then `ngspice -b` with `load out.raw` and `print all`.

---

### P2: PNG and terminal plots

**User Story**: As a user at a terminal or writing a report, I want a PNG or a text plot.

**Why P2**: H10.

**Acceptance Criteria**:

1. WHEN `plot` names a path ending in `.png` THEN the system SHALL write a PNG image of the plot it draws as SVG today, same series, axes and labels (CLP-08)
2. WHEN `plot` is `-` THEN the system SHALL draw the plot as text on standard output after the table, at most 100 columns wide, as A18 lays it out (CLP-08)
3. IF `plot` names a path with an extension other than `.svg` and `.png` THEN the system SHALL report `P0010` naming the key and the two extensions (CLP-08)
4. WHEN a sweep gives `plot` THEN the family of its points SHALL be drawn in the format the path names, as one run's plot is (CLP-08)
5. WHILE `plot` names a `.svg` path the bytes of the `.svg` SHALL be as before, except three repairs: the tick labels of an axis (ac4ed03d3), the last value of a digital lane drawn up to the instant it becomes unknown (68b21bde2), and lanes whose integers span more than an i128 (4426a9fda) (CLP-08; amended 2026-12-24, ruling of the orchestrator)

**Independent Test**: in `examples/rc`, `piperine run step --plot out.png` writes a PNG whose width and height are the SVG's, 800 by 480.

---

### P2: Plugin scripts (Q1 (a))

**User Story**: As a team, I want to add our own commands to `piperine`, so that our tools sit beside the built-in ones.

**Why P2**: H10.

**Acceptance Criteria**:

1. WHEN `piperine <name> [args]` names no built-in command and `piperine-<name>` is on `PATH` THEN the system SHALL run it with the arguments, with `PIPERINE_ROOT` set to the package root found upward from the working directory when there is one, and exit with its exit code; IF a signal ends it THEN the system SHALL exit 1 and say so on standard error (CLP-09; P10)
2. IF neither a built-in command nor `piperine-<name>` exists THEN the system SHALL exit 2 naming `<name>` and listing the built-in commands (CLP-09)
3. WHEN `piperine --list` runs THEN the system SHALL list the built-in commands and every `piperine-*` on `PATH` that a built-in command does not shadow (CLP-09; amended 2026-12-24, accepted by the user, question 93)

**Independent Test**: a script `piperine-hello` on `PATH` is run by `piperine hello world`.

---

### P2: The REPL (Q2 (a))

**User Story**: As a user exploring a design, I want an interactive prompt on a session.

**Why P2**: H10.

**Acceptance Criteria** (rewritten for the user's answer (a), A2; the first text held the criteria of (b)):

1. WHEN `piperine repl [<run>]` runs in a package THEN the system SHALL read commands from standard input, one per line, until `quit` or the end of the input, opening `<run>` first when it is named (CLP-10)
2. WHEN the line is `open <run>` THEN the system SHALL open a session of that run of the manifest, replacing the one open, and print `run <name>: <analysis>, top <top>` (CLP-10)
3. WHEN the line is `set <path>=<value>` THEN the system SHALL set the param where the session is (`Session::set`, `At::Now`), the value read as `--param` reads it (CLP-10)
4. WHEN the line is `run` THEN the system SHALL run the session to its stop, print each record as it arrives and then the rows of the table not printed yet under the column names (CLP-10)
5. WHEN the line is `continue <stop>` on a transient that reached its stop THEN the system SHALL move the stop to `<stop>` seconds, run, and print the new rows (CLP-10)
6. WHEN the line is `print <path>` THEN the system SHALL print `<path> = <value>`, the value as a table cell is written (`Session::read`) (CLP-10)
7. WHEN the line is `info` THEN the system SHALL print the tables `piperine info` prints, for the open session (CLP-10)
8. IF a line names no command, lacks its argument, needs a session when none is open, or the library refuses it THEN the system SHALL report it on standard error with the library's code where there is one, leave the session as the library leaves it, and go on to the next line (CLP-10)
9. WHEN the input ends THEN the system SHALL exit 1 if any line failed, else 0; WHILE standard input is no terminal it SHALL print no prompt (CLP-10; A19)

**Independent Test**: in `examples/rc`, `printf 'open step\nrun\nprint vout\nquit\n' | piperine repl` prints the header, the table and one `vout = ...` line, and exits 0.

---

### P3: The documents

**User Story**: As a reader of the Book and `GAPS.md`, I want the new commands documented.

**Why P3**: no behavior depends on it.

**Acceptance Criteria**:

1. WHEN this feature merges THEN the Book's chapter "The command line" SHALL show `add`, `remove`, `tree`, `update`, `--locked`, `--offline`, `raw`, a terminal plot, an external command and a `repl` session, each a listing held to the binary (CLP-11)
2. WHEN this feature merges THEN `GAPS.md` SHALL no longer list H10, and `piperine --help` SHALL list the new commands (CLP-12)

**Independent Test**: `cargo test -p piperine --test book` and `cargo test -p piperine-cli --test book` (F6).

---

## Edge Cases

- WHEN `piperine add` runs outside a package THEN the system SHALL exit 1 naming the missing `Piperine.toml`.
- WHEN `piperine tree` runs in a package with no dependency THEN the system SHALL print the package line only.
- IF a raw file's directory does not exist THEN the system SHALL exit 1 naming the path.
- WHEN a terminal plot has more series than 8 THEN the system SHALL draw the first 8 and print one line naming the rest.
- WHEN `piperine clean` has removed `target` THEN `--offline` SHALL fail for a git dependency, naming it (A6).
- WHEN `piperine add` fails after it wrote the manifest THEN the system SHALL write the manifest's first bytes back before it exits.
- WHEN `plot = "-"` is given with `csv` THEN the text plot SHALL follow the `wrote` line.
- WHEN a built-in command and a `piperine-<name>` share a name THEN the built-in command SHALL run.

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| CLP-01 | P1: Add and remove | 1, 2 | Planned |
| CLP-02 | P1: Add and remove | 1, 2 | Planned |
| CLP-03 | P1: Tree and update | 1, 2 | Planned |
| CLP-04 | P1: Tree and update | 1, 2 | Planned |
| CLP-05 | P1: Reproducible and offline | 1, 2 | Planned |
| CLP-06 | P1: ngspice raw output | 1, 2 | Planned |
| CLP-07 | P1: ngspice raw output | 1, 2 | Planned |
| CLP-08 | P2: PNG and terminal plots | 1, 2 | Planned |
| CLP-09 | P2: Plugin scripts | 1, 2 | Planned |
| CLP-10 | P2: The REPL | 1, 2 | Planned |
| CLP-11 | P3: The documents | 5 | Planned |
| CLP-12 | P3: The documents | 5 | Planned |

**Coverage:** 12 total, 12 mapped to tasks (`tasks.md`).

## Gaps closed

| Gap | What | Requirements |
| --- | ---- | ------------ |
| H10 | `add` | CLP-01 |
| H10 | `remove` | CLP-02 |
| H10 | `tree` | CLP-03 |
| H10 | `update` | CLP-03, CLP-04 |
| H10 | `--locked` | CLP-05 |
| H10 | `--offline` | CLP-05 |
| H10 | plugin scripts | CLP-09 (Q1 (a)) |
| H10 | a REPL | CLP-10 (Q2 (a), a line shell) |
| H10 | ngspice raw output | CLP-06, CLP-07 |
| H10 | a terminal or PNG plot | CLP-08 |

## Dependencies

| Depends on | For |
| ---------- | --- |
| `piperine-project` (MD-58, MD-59) | resolution, the cache under `deps`, the lockfile |
| `host-iii` (in the base) | `set`, `continue` and `print` of the line shell |
| `python-host` (delivered) | not needed by CLP-10 (F13); its keyword table names the two new run keys as command-line keys, and its surface table lists the new public items |
| ngspice on `PATH` | CLP-07 AC 5 |
| `toml_edit` (P1), `flate2` and `crc32fast` (P2) | CLP-01, CLP-02; CLP-08 |

## Sources

- `GAPS.md` H10; the coverage map of 2026-11-17.
- `.specs/STATE.md` MD-58, MD-59, MD-65; the `solver-restructure` decision removing plugins and Python.
- `crates/piperine-project/src/{manifest,resolver,lockfile,git}.rs`; `crates/piperine-cli/src/{cli.rs,commands/,render/}`; `crates/piperine-api/src/{request.rs,request/,plot.rs,table.rs,probe.rs,project.rs,session/}`; `crates/piperine-python/src/request.rs`.
- `docs/spec/part_i_values.md` §3.6 (packages, the manifest, the lockfile, `E0170` to `E0176`).
- ngspice-47 on this machine, 2026-12-24: three hand-made raw files (text, binary real, binary complex) loaded and printed (A12).
- ngspice manual, chapter on the raw file format (`write`, `load`).

---

## Success Criteria

- [ ] `add` then `remove` leaves a manifest byte-identical.
- [ ] ngspice loads every twin's raw file back with the same values.
- [ ] `--offline --locked` builds `examples/buck` with no network.
