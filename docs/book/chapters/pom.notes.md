# Chapter 44, `pom` with its sections `compiler` and `structure`: notes for the tests

Reference; the old chapters 17, 21 and 22 as one chapter of three files (`pom.html` carries the number, `compiler.html`
and `structure.html` are the joined sections of `order.txt`). Program: `/var/tmp/round4-check/piperine-r5`
(commit 2e9c801a9), 2026-12-25. Files as run: `/var/tmp/bk6b/ch44/`.

## `pom.html`

| Block | Command | Assert |
| --- | --- | --- |
| `Front` (unchanged) with a new four-line top (`Vdc`, `Top`) | `piperine run front.msl --top Top --analysis transient --stop 2e-6 --print q --print-step 1e-6` | `Top.q` false, true, true (the test `front_runs_with_its_analog_and_digital_events` runs the same shape) |
| the three build lines (new) | a Rust test | `Design::builder().source("front.msl", src).build()` has no diagnostics. The lines are those of the doctest of `piperine_language::pom::guide` (`docs/pom/index.md`, "A quick tour"). **Not run by me: no cargo in this task.** |
| the tour (unchanged; `shown` in the inventory) | a Rust test | its eight assertions; the same doctest holds them for the `Front` of the guide, whose `q` has no initial value |

Changed: the Goal box and "Everything so far" open as a section of the chapter; "What it is and is not" is a table
with a column for what each property buys a tool (the review's DRY); one paragraph explains why `above(..)` is an
instance (the review's TERM); a table points to the five pages of `docs/pom/`. The comparison with another language's
reflection is dropped (voice rule). Mistakes table and Try it unchanged.

## `compiler.html`

| Block | Command | Assert |
| --- | --- | --- |
| `divider.msl` (**changed**: one file with its two devices, placements in the Book's usual form `Vsource(vin, gnd) { dc: 10.0 }`) | `piperine run divider.msl --analysis op` | `Divider.mid  7.500000e0` |
| the P0003 diagnostic (new) | `piperine run divider.msl --analysis op --top Nope` | the printed text |
| the `terms_block` listing (**changed**: positions are those of `divider.msl`, `4:1` and `5:34`) | read `rust/<hash>/design.rs` of the cache after the run | the six lines, as they stand in the file (they are indented there) |
| the `Diode` block (unchanged) | as before | as before |

Claims checked: the cache entry `rust/<hash>/` holds `design.rs`, `libdesign.so`, `manifest`, `tables.bin`,
`runtime.rs` (seen with an empty `PIPERINE_CACHE_DIR`); the default directory is `$XDG_CACHE_HOME/piperine`, then
`~/.cache/piperine` (`crates/piperine-transpile/src/settings.rs`; the page names the second); a file that does not
parse ends with `error: parse failed with 1 diagnostic(s)`, a P0003 with `error: typeck failed with 1 diagnostic(s)`;
the stages of E0903, E0170, E0175, E0180, E0220, E0339 are the spec's.

Dropped: the `Status` callout; "What comes next" (a roadmap); "Twenty-two deliberate faults were planted" (a count no
test holds); the second saying of "a host has nothing to pick" stays here, once. New: the table "Which stage reports
which error". "cannot run it yet" in the P0001 row became "this compiler does not run it" (no project state).

## `structure.html`

The crates table gained `piperine-python`, `piperine-numbers`, `piperine-mcu`, `piperine-abi-conformance` and the
root package (the review's CLAIM), a line for the test-only crates, and a column "Used in". The paragraph of eleven
owner types is one sentence that points to `ARCHITECTURE.md`. The link to an artifact page in the `piperine-abi` row
is dropped: `docs/abi/` is the reference. Checked against `ls crates/` and the table of `ARCHITECTURE.md`.

## What disagreed

1. The old `structure` table had 12 of the 16 crates that are not test-only.
2. The old `compiler` chapter said the generated Rust is "next to the library"; it is, in `rust/<hash>/` of the cache,
   and the page now says where.
3. "typeck failed" is also the last line for a top that does not exist (P0003), which no type check found: the word
   names every check after the parse.

## Rows the simplification branches touch

`origin/sc-wave-2` moves `gnd` as a name from E0457 to E0903; the stage table already cites E0903 for a reserved word.
Nothing else of these three files.

## Error codes these sections name (for chapter 39)

P0001, P0003, P0004, P0010, P0012, E0170, E0175, E0180, E0220, E0339, E0350, E0417, E0432, E0501, E0503, E0506, E0801, E0903.

## After the coordinator's reading (2026-12-25)

- "Which stage reports which error" now has the last line of the command in its first column, as the program prints
  it, and the specification's stage beside it. Each row was run: `parse failed` (E0900 for `module M( { }`; E0161 for
  `let r = Nope();`), `the package failed with 1 error(s): E0170` (`piperine check` in an empty folder),
  `typeck failed` (E0432, E0180, E0220, E0339, P0003), `elaborate failed` (E0317 for `R(a, gnd) { r: -1.0 }` with
  `r: f64 where r > 0.0`), `the op analysis failed: Newton: E0503` (a capacitor alone on a node), `error: P0010: …`.
- "Compared with ngspice" sends the reader to chapter 19 with the size of the set: "about six thousand circuits".
  The count is the ngspice decks under `crates/piperine-parity/tests/spice/`: 6 035 files `*.cir` in 62 matrices of
  `coverage.tsv`. **To check:** chapter 19 says "one case of 86 for the diodes", and `tests/spice/diode/` holds
  80 decks; a case is not always one deck, so the page gives the round number only.
- Codes added for chapter 39: E0161, E0317, E0900.
- "One path: compiled Rust" now says which `rustc` is used and what happens with none (`PIPERINE_RUSTC`, then
  `PATH`, then one pinned release downloaded into `<cache>/toolchain`). Source: `crates/piperine-transpile/src/
  toolchain.rs` and `settings.rs`; the download was seen by the writer of chapter 41, not run by me. The old
  sentence "if the compiler cannot be found or run, the run fails" was wrong for the first case.
