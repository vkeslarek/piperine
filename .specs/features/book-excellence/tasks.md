# book-excellence: tasks

**Status:** approved with `spec.md` (2026-12-25), for its defaults (Arc B). Order of work changed so that the user can
read early: the text of the chapters is written first, in lanes, and the tests and inventory rows of new blocks follow
as one batch per part, before verification.
"If the user chooses otherwise" at the end says what changes.

**Who does what.** Fable writes every chapter task (the user's rule for Book rewrites). Opus verifies each chapter
against the rubric of `spec.md`, with a quoted line for each answer, and never the chapter it wrote. Tooling tasks
(T01 to T04) are code: Sonnet implements, Opus verifies. The full gate runs once, in T31.

**What a chapter task hands in.** The chapter's text; every block with a row of `tests/book/inventory.tsv` whose
verdict is `run`, `held`, `fragment` or `refused` with an owner; the tests of `tests/book/` for new blocks, new
claims and "Try it" answers; new MSL passing `piperine check` and every new number taken from a run; the chapter's
lines removed from the allowance list of the rubric guard (T03); one commit.

## What waits for the final code of `spec-closure`, and what does not

`spec-closure` still moves two things: **forms** (what the checker accepts, error codes and their text) and
**numbers** (solver output). Numbers are handled once, by T30, so no text task waits for them. Forms decide the
order:

| Does not wait (starts on approval) | Waits for `spec-closure` on main |
| --- | --- |
| T01 to T04 (tooling, the move) | T07 (first values, `derive`, `Default`: the status boxes of chapters 3 and 4 disagree today) |
| T05 (chapters 1, 2), T06 (natures), T08 (parts) | T10, only its bundle section (a bench for `Stream` met E0187 "no initial value" in the newer checker) |
| T09 (analog), T11 (mixed), T12 (simulation), T13 (other analyses) | T14 (error codes and the printed form of a diagnostic) |
| T15 to T17 (Part 2) | T19, T21 (VBIC, HICUM, BSIM3, HiSIM: forms such as `dc: Some(0.7)`, refused rows) |
| T18, T20, T22 (SPICE chapters that are "keep" or "touch") | T23, T24 (types, traits, templates, `Resolve`) |
| T27 (command line and host reference) | T25, T28 (device ABI after `device-abi-simplification`), T26 (the library's lists) |
| | T29 waits for `mcu-cosim` on main with both targets built, not for `spec-closure` |
| | T30 (the re-pin) and T31 (the close) wait for everything |

## Test Coverage Matrix

| Requirement | Held by |
| --- | --- |
| BEX-01 contract and hand-over | T03 guard (the three clauses of the Goal box, the closing section) + the Verifier's R1, R2 rows |
| BEX-02 task-first, order | the Verifier's R3 row per chapter; T03 guard (order file against the contract table) |
| BEX-03 terms and constructs | the Verifier's R4, R7 rows |
| BEX-04 results have output | `inventory_guard` (no `shown` but trees), T03 guard (no hand-drawn stream block), the Verifier's R6 row |
| BEX-05 pencil check, Try it | the Verifier's R5 row; one test per "Try it" answer in `tests/book/<chapter>.rs` |
| BEX-06 exact | the Verifier's R10 row; T01 guard (every reference resolves) |
| BEX-07 a move loses no proof | `inventory_guard`, `listing_guard`, and the whole `book` target of `piperine` and `piperine-cli` |
| BEX-08 voice | T03 guard (phrases, `Status`, paragraph length) + the Verifier's R8 row |
| BEX-09 hosts | `tests/book/host.rs` for each host box; the Verifier's R9 row |
| BEX-10 the spine | T03 guard (one `PowerStage` text in the three chapters) |

## Gate Check Commands

Per task, the touched targets only (the repository's gate policy):

```sh
python3 docs/book/build.py
cargo test -p piperine --test book <chapter module>        # the chapter's listings, claims and Try it
cargo test -p piperine --test book inventory               # every block has its row
cargo test -p piperine --test book rubric                  # the mechanical half of the rubric (from T03)
cargo test -p piperine-cli --test book                     # when a command's printed output changed
```

Once, in T31: `cargo build --workspace --all-targets`, the `--no-run` lines, `cargo test --workspace`, the buck
stage. `CARGO_TARGET_DIR` per worktree, under `/var/tmp`.

**Build**: python3 docs/book/build.py

## Execution Plan

```
T01 -> T04
T02 -> T04
T03 -> T04
T04 -> T05
T04 -> T06
T04 -> T07
T04 -> T08
T04 -> T09
T04 -> T10
T04 -> T11
T04 -> T12
T04 -> T13
T04 -> T14
T12 -> T15
T15 -> T16
T11 -> T17
T16 -> T17
T04 -> T18
T04 -> T19
T04 -> T20
T04 -> T21
T04 -> T22
T15 -> T22
T07 -> T23
T08 -> T24
T10 -> T24
T04 -> T25
T23 -> T26
T13 -> T27
T12 -> T28
T25 -> T28
T17 -> T29
T05 -> T30
T29 -> T30
T30 -> T31
```

- **Serial:** T01, T02, T03 in any order, then T04 alone. T04 moves every chapter and nothing else may edit the Book
  while it runs; it is also the moment to take in the small Book edits of `sc-wave-2`.
- **Parallel after T04:** the chapters are separate files (T02), so each chapter task is a lane of its own. At most
  three lanes at once (the machine's limit): start with T06 (the sample, already written), T09 and T12; then T05,
  T08, T11; then the rest as the table of waits allows.
- **Order inside a part** follows the contract table: a chapter is verified after the chapters it names as "before".
- T30 and T31 are last and serial.

## Task Breakdown

### Phase 0: tooling

#### T01: Chapter references by id
**What:** a reference to a chapter is written `<a class="ch" href="#simulation"></a>` and `build.py` writes
"chapter N" from the order of the Book; every "chapter N" of the text is converted; a test refuses a bare
"chapter <digits>" and an id that does not exist.
**Where:** `docs/book/build.py`
**Depends on:** none
**Tests:** `book::references::every_chapter_reference_names_a_section_that_exists`, planted cases included
**Gate:** `python3 docs/book/build.py; cargo test -p piperine --test book references`

#### T02: One file per chapter, and a move that keeps the proofs
**What:** `content.html` becomes `docs/book/chapters/<id>.html`, one per section, and `docs/book/order.txt` (parts
and chapter ids in order); `build.py` and the Book reader of the tests read through that order. A method of the
inventory support writes, for a moved block, its new id from its fingerprint, in `inventory.tsv` and in the ids the
tests cite (`"natures#8"`).
**Where:** `tests/book/support/book.rs`
**Depends on:** none
**Tests:** the whole `book` target unchanged and green; a planted move of one block keeps its row and its test
**Gate:** `python3 docs/book/build.py; cargo test -p piperine --test book; cargo test -p piperine-cli --test book`

#### T03: The mechanical half of the rubric, as a guard
**What:** a module `rubric` of the `book` target, a ratchet over an allowance list that starts with every chapter
and shrinks by one in each chapter task: the Goal box has the three clauses; the chapter ends with a closing
section; none of the phrases of R8; no `Status` callout; no paragraph over 130 words; no block that begins
`stream <name>, written by`; `shown` only for file trees; the three converter chapters hold one `PowerStage` text.
**Where:** `tests/book/rubric.rs`
**Depends on:** none
**Tests:** each rule on planted input, and on the Book with its allowances
**Gate:** `cargo test -p piperine --test book rubric`

### Phase 1: the move

#### T04: The six parts, by moving whole sections
**What:** `order.txt` takes the order of `spec.md`; sections that change chapter are moved whole, with no sentence
rewritten: "Many points from one run" (11) to open Part 2; the six tutorials of chapter 15 to chapter 11 of the new
order; "A transient in pieces" (23) to the simulation chapter; the second halves of 3, 4, 7 and the resolved nets
of 9 to Part 5; chapter 34 to an appendix page built on its own; chapters 16, 17, 21, 22 to Part 6. The part
leads are rewritten (five short texts).
**Where:** `docs/book/order.txt`
**Depends on:** T01, T02, T03
**Tests:** `inventory_guard`, `listing_guard`, every chapter module: no listing lost, every moved block held
**Gate:** `python3 docs/book/build.py; cargo test -p piperine --test book; cargo test -p piperine-cli --test book`

### Phase 2: Part 1, Circuits

#### T05: Chapters 1 and 2 (Welcome; the arithmetic of a model)
**What:** touch. Chapter 1: the hand-over, the `Status` box out, "four parts" corrected, "elaboration" in plain
words. Chapter 2: its four files serve the RC of chapter 1 (time constant, thresholds, divider); the keyword table
and the Rust rows move out.
**Where:** `docs/book/chapters/welcome.html`
**Depends on:** T04
**Tests:** `book::welcome`, `book::language`; the changed files' outputs held by the CLI's book guard
**Gate:** `cargo test -p piperine --test book welcome language rubric; cargo test -p piperine-cli --test book`

#### T06: Natures and carriers (the sample)
**What:** `sample.html` becomes the chapter. New rows and tests for `hot.msl`, `motor.msl`, the two refusals and
the heater's "Try it"; the hidden benches of `tests/book/natures.rs` give way to the Book's own; the host box (the
highest supply voltage under a 60 K rise, a loop that decides) in Python and Rust.
**Where:** `docs/book/chapters/natures.html`
**Depends on:** T04
**Tests:** `book::natures` (the temperature 42.705 K, 85.41 mA, the sweep's four rows, 133.3 rad/s, 2.667 A, 57.14 rad/s, E0220, E0187), `book::host` for the box
**Gate:** `cargo test -p piperine --test book natures host rubric; cargo test -p piperine-cli --test book`

#### T07: A clock and a counter; just enough types
**What:** rewrite as a split of today's chapter 5 and the needed third of 3 and 4. Blinky, `emit` and the host
tabs come first under their real name; enums, `Option` and structs arrive with the window monitor and the undriven
input. The "eleven concepts" table goes to the cheat sheet. Real output replaces the drawn stream tables.
**Where:** `docs/book/chapters/values.html`
**Depends on:** T04
**Tests:** `book::values`, `book::types`, `book::generics`, `book::host`
**Gate:** `cargo test -p piperine --test book values types generics host rubric`

#### T08: Building from parts
**What:** touch. The first half of today's chapter 7; the ladder's crossing times printed (today "left for you");
`lowpass` and the switched-capacitor integrator run; "the `Step` of chapter 1" corrected.
**Where:** `docs/book/chapters/modules.html`
**Depends on:** T04
**Tests:** `book::modules`
**Gate:** `cargo test -p piperine --test book modules rubric`

#### T09: Analog behavior
**What:** rewrite the second half. Keep the clipper, the host box and the trace; run the trace (`--stream newton`)
and print it; library sources used before they are written; the operator table to the reference; a noise run.
**Where:** `docs/book/chapters/analog.html`
**Depends on:** T04
**Tests:** `book::analog`
**Gate:** `cargo test -p piperine --test book analog rubric; cargo test -p piperine-cli --test book`

#### T10: Digital behavior
**What:** touch. Real output for the counter and the debouncer; the microstep rules where an example needs them;
`Logic` on a wire (from 5), the valid/ready bundle with a bench (from 6), one resolved net (I2C) run.
**Where:** `docs/book/chapters/digital.html`
**Depends on:** T04
**Tests:** `book::digital`, and the moved `natures::the_stream_bundle_and_its_slice_run`
**Gate:** `cargo test -p piperine --test book digital rubric; cargo test -p piperine-cli --test book`

#### T11: Mixed-signal: the converter's loop
**What:** touch. The buck family declared (one `PowerStage`, two sets of values); chapter 8's PWM in the loop or
one sentence on why not; the start-up told as the output shows it (the swing to −7.7 V); the microstep shown from
the records file; delta-sigma run.
**Where:** `docs/book/chapters/mixed.html`
**Depends on:** T04
**Tests:** `book::mixed_design`, `book::buck`
**Gate:** `cargo test -p piperine --test book mixed_design buck rubric; cargo test -p piperine-cli --test book`

#### T12: Inside a simulation
**What:** touch. The forbidden sentence of the Goal out; the fast-clock case told on chapter 9's buck; "A
transient in pieces" (from 23) as the chapter's host section.
**Where:** `docs/book/chapters/simulation.html`
**Depends on:** T04
**Tests:** `book::simulation`, `book::host`
**Gate:** `cargo test -p piperine --test book simulation host rubric`

#### T13: Other questions to ask a circuit
**What:** a new chapter made of moved text: AC, noise, `tf`, `pz`, `pss` with Fourier, `nodeset`, `repl`, each as a
question about one small circuit, with one frame written around them.
**Where:** `docs/book/chapters/analyses.html`
**Depends on:** T04
**Tests:** the moved tests of `book::cli` and `book::solver`
**Gate:** `cargo test -p piperine --test book cli solver rubric; cargo test -p piperine-cli --test book`

#### T14: Reading errors; projects and packages
**What:** touch both. Chapter 14: the five stale references, the two diagnostics in the form the program prints,
the code table to the reference. Chapter 12: `include_str` as the spec has it.
**Where:** `docs/book/chapters/errors.html`
**Depends on:** T04
**Tests:** `book::errors`, `book::packages`
**Gate:** `cargo test -p piperine --test book errors packages rubric`

### Phase 3: Part 2, From a model to a design

#### T15: One circuit, many points; slopes
**What:** touch. The grid section of chapter 11 opens the part; the loop that decides, in Python and Rust; the
first `--gradients` output printed; E0807 and E0808 shown.
**Where:** `docs/book/chapters/exploring.html`
**Depends on:** T12
**Tests:** `book::sizing` (exploring and slopes rows), `book::host`
**Gate:** `cargo test -p piperine --test book sizing host rubric`

#### T16: Sizing; parts that are not exact
**What:** touch. Three claims of chapter 37 get their output; chapter 38's counting of failures becomes a program
on the page; E0802 defined once.
**Where:** `docs/book/chapters/tolerances.html`
**Depends on:** T15
**Tests:** `book::sizing`, `book::host`
**Gate:** `cargo test -p piperine --test book sizing host rubric`

#### T17: A design from end to end
**What:** keep; add the program that runs the search and then the boards with the winner; the converter is
chapter 9's family; the closing hands over to Part 4.
**Where:** `docs/book/chapters/converter.html`
**Depends on:** T11, T16
**Tests:** `book::sizing` (converter rows), `book::host`
**Gate:** `cargo test -p piperine --test book sizing host rubric`

### Phase 4: Part 3, the SPICE library

#### T18: Using the library, passives, sources, diodes
**What:** touch. Contract lines; one host box per chapter; the comparison with ngspice shown once, and a mark on
each number that parity holds; the netlist table to appendix B.
**Where:** `docs/book/chapters/spice.html`
**Depends on:** T04
**Tests:** `book::spice_library`, `book::spice_passive`, `book::spice_sources`, `book::spice_diode`
**Gate:** `cargo test -p piperine --test book spice_ rubric`

#### T19: Bipolar transistors
**What:** rewrite from VBIC on; Gummel-Poon stays; the fT curve by a program.
**Where:** `docs/book/chapters/bipolar.html`
**Depends on:** T04
**Tests:** `book::spice_bipolar`, `book::spice_gummel_poon`
**Gate:** `cargo test -p piperine --test book spice_bipolar spice_gummel_poon rubric`

#### T20: JFETs; classic MOS and the power MOSFET
**What:** touch 29 (the GaAs half gets a measured curve), keep 30 (switching loss by a program).
**Where:** `docs/book/chapters/spice-mos.html`
**Depends on:** T04
**Tests:** `book::spice_jfet`, `book::spice_mos`
**Gate:** `cargo test -p piperine --test book spice_jfet spice_mos rubric`

#### T21: BSIM; SOI and HiSIM
**What:** rewrite BSIM3 to the shape of BSIM4; gm/id by a program; HiSIM gets a circuit.
**Where:** `docs/book/chapters/spice-bsim.html`
**Depends on:** T04
**Tests:** `book::spice_bsim`, `book::spice_bsim_family`, `book::spice_soi`
**Gate:** `cargo test -p piperine --test book spice_bsim spice_soi rubric`

#### T22: Transmission lines; the library meets the design part
**What:** keep 33, with a run of the coupled lines; the amplifier stage of Part 2 with a `Bsim` device and a
mismatch draw, as the bridge the two parts lack.
**Where:** `docs/book/chapters/spice-lines.html`
**Depends on:** T04, T15
**Tests:** `book::spice_lines`, `book::sizing`
**Gate:** `cargo test -p piperine --test book spice_lines sizing rubric`

### Phase 5: Part 5, Models for others

#### T23: Types in depth; traits and generics
**What:** the moved halves, each section given the model that needs it; the three sentences against the spec
fixed (`Add` and its family, `bool` and `PartialOrd`).
**Where:** `docs/book/chapters/generics.html`
**Depends on:** T07
**Tests:** `book::types`, `book::generics`
**Gate:** `cargo test -p piperine --test book types generics rubric`

#### T24: Templates, aliases and many instances; nets with many drivers
**What:** the moved halves of 7, 8 and 9, each with a bench and a run (the nullor, the coupled inductors, the
pulse stage, the four nets).
**Where:** `docs/book/chapters/templates.html`
**Depends on:** T08, T10
**Tests:** `book::modules`, `book::analog`, `book::digital`
**Gate:** `cargo test -p piperine --test book modules analog digital rubric`

#### T25: Writing a device by hand
**What:** touch. The last step it lacks: the hand-written device placed in a design and run.
**Where:** `docs/book/chapters/device-authoring.html`
**Depends on:** T04
**Tests:** `book::device_authoring`
**Gate:** `cargo test -p piperine --test book device_authoring rubric`

### Phase 6: Part 6, Reference

#### T26: Cheat sheet, core and standard library, appendix B
**What:** the method lists chapters 2 and 3 send the reader to; the keyword, operator and "eleven concepts"
tables; "Coming from Rust, Verilog or SPICE".
**Where:** `docs/book/chapters/core-std.html`
**Depends on:** T23
**Tests:** `book::core_std`, `book::cheat_sheet`
**Gate:** `cargo test -p piperine --test book core_std cheat_sheet rubric`

#### T27: The command line and the host library, as reference
**What:** what remains after the moves, with a pointer from each entry to the chapter that teaches it; `source`
and `drive` get a listing; the `gradient` column of `info` explained.
**Where:** `docs/book/chapters/cli.html`
**Depends on:** T13
**Tests:** `book::cli`, `book::host`
**Gate:** `cargo test -p piperine --test book cli host rubric; cargo test -p piperine-cli --test book`

#### T28: The solver's options, inside Piperine, the ABI guide
**What:** chapter 20 keeps its run reference and loses the half that repeats the simulation chapter; 17, 21 and
22 become one chapter; chapter 18 keeps its first half and points to `docs/abi/`; "internal nodes are private"
corrected.
**Where:** `docs/book/chapters/solver.html`
**Depends on:** T12, T25
**Tests:** `book::solver`, `book::pom`, `book::compiler`, `book::structure`, `book::abi`
**Gate:** `cargo test -p piperine --test book solver pom compiler structure abi rubric`

### Phase 7: Part 4, Firmware in the loop

#### T29: The five firmware chapters
**What:** after `mcu-cosim` is on main: the loop closed on chapter 18's converter with its gains; draft notes out;
chapter 43 given one design to carry its eight sections; a host program for the figures.
**Where:** `docs/book/chapters/mcu-measure.html`
**Depends on:** T17
**Tests:** the `mcu` modules of the `book` target on main
**Gate:** `cargo test -p piperine --test book mcu rubric`

### Phase 8: the close

#### T30: The re-pin
**What:** on the final code of `spec-closure`: every held output regenerated; each number that moved listed for the
user with its old and new value and the tolerance it stayed in.
**Where:** `tests/book/inventory.tsv`
**Depends on:** T05, T29
**Tests:** the whole `book` target of `piperine` and `piperine-cli`
**Gate:** `cargo test -p piperine --test book; cargo test -p piperine-cli --test book`

#### T31: The whole-Book check, the gate, the review
**What:** the Verifier's whole-Book lines (the running designs, no section told twice, no `shown` but trees, an
empty allowance list); the full gate once; "main" republishes the artifacts; the user reviews the Book before the
merge.
**Where:** `.specs/features/book-excellence/verification.md`
**Depends on:** T30
**Tests:** `cargo test --workspace`
**Gate:** the three stages of the full gate, once

## Checks

**Run rubric**: `cargo test -p piperine --test book rubric`
**Run inventory**: `cargo test -p piperine --test book inventory`
**Run references**: `cargo test -p piperine --test book references`

**C1** - every chapter's Goal box has the three clauses and the chapter closes with a hand-over (BEX-01)
Proof: run rubric | test rubric::every_chapter_opens_with_its_contract_and_closes_with_a_hand_over ... ok

**C2** - the order of Part 1 follows the contract table (BEX-02)
Proof: run rubric | test rubric::no_chapter_comes_before_one_it_needs ... ok

**C3** - no output block is drawn by hand and no block is only shown, file trees apart (BEX-04)
Proof: run rubric | test rubric::only_file_trees_are_shown_in_a_chapter_held_to_the_rubric ... ok

**C4** - every chapter reference names a section that exists (BEX-06)
Proof: run references | test references::every_chapter_reference_names_a_section_that_exists ... ok

**C5** - a moved block keeps its row and its test (BEX-07)
Proof: run inventory | test inventory_guard::every_block_of_the_book_has_one_row ... ok

**C6** - none of the phrases of R8, no `Status` callout, no paragraph over 130 words (BEX-08)
Proof: run rubric | test rubric::the_voice_rules_hold_in_every_chapter ... ok

**C7** - the three converter chapters hold one `PowerStage` text (BEX-10)
Proof: run rubric | test rubric::the_converter_is_one_family ... ok

**C8** - the judged lines of the rubric (R3, R4, R5, R6, R7, R9, R10) are "yes" for every chapter, each with a quoted line (BEX-02, BEX-03, BEX-05, BEX-09)
Proof: run rubric | test rubric::every_chapter_has_a_verdict_row_for_every_line ... ok

## If the user chooses otherwise

- **Arc A (in place) instead of B (D1):** T04 shrinks to chapter 34 as an appendix and the six tutorials of chapter
  15; T07, T13, T23, T24 become touches of today's chapters 3 to 5 and 7; T02 is still worth doing for the
  parallel lanes. The rubric and every other task stay.
- **SPICE before the design part (D5):** only `order.txt` and the part leads change.
- **Reference as a second book (D4):** T26 to T28 write to a second `order.txt`; `build.py` builds two pages.
- **`Status` callouts kept (D7):** the rule leaves R8 and T03; each box is still made true and consistent.
- **Part 5 outside this feature (D10):** T29 goes to `mcu-cosim`; T30 no longer waits for it.

## Handoff

**Dispatched:** nothing. The feature stops here for the user's decisions.
