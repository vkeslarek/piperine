# Conformance Specification

**Approved**: 2026-11-18 - user: "Sobre as open questions, vou de aceito todas ok?" (the spec of that day, requirements CONF-01 to CONF-13)
**Refined**: 2026-12-23, by the planner, against `spec-closure` with phases 7 to 10 joined (`8e9441fc5`), its unmerged phase 11 branches (`sc-11-spec` `c6e25d9c8`, `sc-11-twins` `9083da3b6`) and `main` (`12595a00a`, with `mcu-cosim`). The refinement is **not approved yet**: "Questions for the user" and "Decisions marked for review" wait for the user.

Piperine has a written language specification and a written device ABI. This feature makes both of them testable claims: each normative rule of the language is tied to a program the toolchain accepts and to one it refuses, or to an exact value; what is executed has a second opinion that Piperine did not write; and a third party can run one command on a device library and read which sections of the ABI it breaks.

## Problem Statement

After `spec-closure`, every form the specification defines is delivered or refused by name, and the forms that were unproven run. What is still missing is the reverse direction: nobody can start from a rule and find its proof.

- **No rule has an address in the suite.** The specification holds 1 286 numbered rules, 187 normative **Resolution** notes (`index.md` "Notes": "Such a note is normative") and 192 error codes: 1 665 items. The tests hold 6 447 `#[test]`s and spell 503 of the numbered rules by id. For the other 783 there may be a test, and nothing says so; a rule reworded tomorrow leaves its test proving the old text.
- **U2.** Digital and mixed-signal behaviour has no second implementation. It is held to values written by the authors of the engine.
- **U9.** Since `interpreter-removal` there is one implementation of every function. Elaboration and the run are compared bit for bit on 37 methods of `f64` only.
- **The device ABI has a conformance chapter and no conformance test a producer can run.** Chapter 10 is proven on Piperine's own validator; a library written in C or by another generator can only be tried inside a simulation.
- **The galleries run in transient only.** Of the 277 rows of the walkthrough tables of Appendices D, E and F, those about the operating point, `Dc`, `Ac`, `Noise`, time points and singular starts have no test.

## Goals

- [ ] Every one of the 1 665 items has a row in a ledger, and a guard fails on an item with no row, on a row whose rule text changed, and on a row whose proof does not exist.
- [ ] Every rule that can be broken by a program has an accepted program and a refused one, the refusal held to its code and position.
- [ ] Every rule that defines a value or an order has a test with the exact value.
- [ ] Digital designs are compared with Verilator and mixed designs with ngspice XSPICE, event by event.
- [ ] `piperine abi-check <library>` gives a verdict per section of the ABI.
- [ ] The suite's cost is stated, measured and small enough to stay in the gate.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Twins of the `.cir` fixtures, transistors, switching and nonlinear capacitance | Delivered by `spec-closure` T422 to T431 and `spice-models` (see "The line with spec-closure") |
| New language forms, or lifting a refusal owned by a later feature | A rule behind such a refusal gets the refusal as its proof and the owner's gap id |
| A certificate or a public conformance programme | The kit is a command and the cases are files; publishing them is a later decision |
| Loading third-party device libraries as models of a design (GAPS §4.9-D7) | `foreign-models` and the later plugin feature. The kit only checks a file |
| A second digital or analog implementation inside Piperine | Approved Q2: external oracles are the second opinion |
| Retuning a tolerance | MD-38: a twin that fails is a finding |
| Performance | `digital-performance`, `transient-performance` |

---

## The line with spec-closure

`spec-closure` proves that **what was refused or untested now runs**. `conformance` proves that **each rule has a proof, and that proof is not only Piperine's own word**. Nothing below is done twice; the last column says who owns each part from today.

| Subject | `spec-closure` (phase 11 unless noted) | `conformance` | What moves |
| ------- | -------------------------------------- | ------------- | ---------- |
| U1, twins of the 43 fixtures; nonlinear capacitance; switching transistors | T422 to T431, `spice-models` SPM-30 | only the cause of the two near-floor twins (CONF-04) | CONF-01, 02, 03 leave this feature |
| U3, buck S1 at 3.3 V and S1b | T432 | nothing | nothing |
| U4, galleries | T433 to T435: every fence checked, elaborated and run in transient, with its main observables | the walkthrough rows those tests do not assert (CONF-12) | the transient half of CONF-12 leaves |
| U6, the six unnamed rules of Part V | T436 | every rule of the whole specification (CONF-14) | CONF-08 leaves; CONF-09 grows from Part V to all parts |
| U8, `ac` with a digital part and `dc` over a threshold | T437, against analytic values | `ac` after an operating point that does not go quiet (CONF-10) | CONF-10 AC 1, 2, 4, 5 leave |
| §15.1, the trace of `Front` | T440 | nothing | CONF-07 AC 1 leaves |
| Error codes | T389, T390, T598: every listed code raised by some source | each code's row in the ledger cites that test; no code is raised a second time (CONF-14) | nothing |
| C.2.3 and G.38, per item | T444: `per_item.tsv` and its guard | the ledger rows of Appendices C and G cite those rows | CONF-13 AC 2 leaves |
| Casts and shifts of the old spec | T438, T439 | nothing | nothing |
| U2, a second opinion for digital and mixed | named in PROOF-04 as a record, not built | built here (CONF-05, CONF-06) | **from the closure to this feature** |
| U9, one implementation of every function | named in PROOF-04 as a record, not built | built here (CONF-11) | **from the closure to this feature** |
| U11 | proven | nothing | nothing |

**Between the two.** Three things had no owner and come here: the refused side of rules that are accepted today (CONF-15), the tables of the appendices as generated cases (CONF-16), and the device ABI seen from a producer (CONF-17, CONF-18). `spec-closure` T452 should leave U2 and U9 in `GAPS.md` with owner `conformance`; T456 closes without them.

## Changes from the approved spec

| Requirement | Change | Why |
| ----------- | ------ | --- |
| Q1 (device models in fixtures) | Void | `std::spice` holds them (`spice-models`) |
| Q2 (Icarus Verilog and ngspice XSPICE) | XSPICE kept. Icarus becomes Verilator with recorded results: **Question A** | `iverilog` is not installed any more; Verilator 5.032 is, and `digital_bench` already uses it |
| Q3 (the interpreter stays frozen) | Void; its purpose kept in CONF-11 | The interpreter was removed (MD-92, `interpreter-removal`) |
| Q4 (Fourier owned by `host-analyses`) | Kept | - |
| Q5 (`uic` by held nodes) | Kept, done by the closure's twins | - |
| Q6 (`SPEC-COVERS` tags and a gate over Part V) | The gate is kept and widened to the whole specification; the tags become a table: **Question B** | A tag cannot say accept or refuse, nor notice that the rule's text changed; and tagging would edit some hundreds of existing files |
| CONF-01, CONF-02, CONF-03 | Dropped | Delivered elsewhere (the line above) |
| CONF-04 | Reduced to AC 3 | Margins and named failures exist (`crates/piperine-parity/src/deviation.rs`) |
| CONF-05 | Verilator and records in place of Icarus and a skip line | Question A |
| CONF-06 | The three mixed twins kept; a tri-state bus added; the skip line dropped | XSPICE is the only oracle at hand with X, Z and strengths; `CLAUDE.md`: a missing ngspice fails |
| CONF-07 | Dropped | AC 1 closure T440, AC 2 closure T435, AC 3 moved into CONF-12 AC 3 |
| CONF-08 | Dropped | Closure T436 |
| CONF-09 | Replaced by CONF-14 | Whole specification |
| CONF-10 | Reduced to AC 3 | Closure T437 |
| CONF-11 | Rewritten: elaboration against the compiled run | No interpreter |
| CONF-12 | Reduced to the rows the closure does not assert | Closure T433 to T435 |
| CONF-13 | Rewritten | The documents of the day |
| CONF-14 to CONF-20 | New | The coordinator's brief of 2026-12-23: rules tied to accept and refuse, generated coverage, an ABI kit, the cost |

---

## Questions for the user

The plan is written on the recommendation of each. `tasks.md` names the tasks an answer changes.

**A. Which simulator judges the digital side, and when does it run?** You approved Icarus Verilog; it is not installed on this machine now, Verilator is.
- (a) Verilator. Its results are saved in the repository as small text files, the tests compare with the files, and one command regenerates them. The gate needs no Verilator and pays nothing. *Recommended.*
- (b) Install Icarus and run it in every gate.
- (c) Verilator in every gate: about 15 CPU seconds for each of the five designs (measured).

The cost of (a): someone could edit a saved file by hand. The verification of this feature regenerates all of them and requires no difference.

**B. Where is it written which test proves which rule?** You approved a comment tag in each test file.
- (a) A table with one line per rule: its class, the accepted case, the refused case, and a fingerprint of the rule's text, so that a changed rule fails until somebody looks at it again. Existing tests are not touched. *Recommended.*
- (b) Tags in the tests, as approved: nothing to keep in a second place, but no accept/refuse distinction, no notice of a changed rule, and edits in hundreds of files.

**C. How does a third party run the ABI kit?**
- (a) A command of the installed tool: `piperine abi-check mydevice.so`. *Recommended.*
- (b) A separate small program.
- (c) Only our own tests, no public command for now.

**D. Two lines in `CLAUDE.md`.** The feature adds two crates, and a guard requires each crate in the table of `CLAUDE.md`, a file agents may not edit without your word. Is it all right for T2 to add those two rows? *Recommended: yes.*

## Decisions marked for review

Settled by the planner on evidence; each stands unless the user changes it.

| # | Decision | Reason |
| - | -------- | ------ |
| R1 | A rule that no program can break (an order of events, a value, a definition of a run) needs a test with the exact value; its refused side is written `value` in the ledger, not invented | "Refuse" has no meaning for "a commit rounds to the nearest tick". The verification breaks a sample of these on purpose to see the test fail (CONF-14 AC 6) |
| R2 | The 187 **Resolution** notes are rules too | `index.md` says they are normative |
| R3 | An existing test is cited, never moved or rewritten; new cases are written only for sides with no proof | Cheapest, and disjoint from every other feature |
| R4 | A defect a case finds is fixed in this feature (CONF-20), unless a later feature owns the form. A contradiction inside the specification goes to the user | The user's rule: no work pushed to later |
| R5 | The new cases, the records and XSPICE are in the gate; more random expressions than the fixed seeds, and regeneration of the Verilator records, are not | Cost below |
| R6 | The kit compares partials at the relative bound `1e-6`, the one `piperine-abi`'s own tests use, stated once in `piperine-abi`'s `verify` | `ToleranceContract` is test-only and the command is a product |
| R7 | `target_plan.tsv` gains two rows (two new crates, one test target each) | Its header says nothing raises it; `piperine-mcu` set the precedent for a new crate |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Start | after `spec-closure` (all phases) is on `main`, which holds `mcu-cosim` already | the ledger is keyed by rule text, and phases 11b to 14 still edit it; the kit reuses `ExternalLibrary`, on `main` only | n - planner |
| Order against the host features | independent of `host-analyses` and `sweeps-montecarlo-optimization`; the rules of §23 and §16 those features deliver are ledger rows with their owner | no file is shared but `GAPS.md` and `ROADMAP.md` | n - planner |
| Unit of a change list | `(time in ticks, value)` for each instant at which a named net changed; microsteps are not compared | Verilog has no observable microstep number | n - approved with Q2 on 2026-11-18, kept |
| Two-valued Verilator | the twins are written so that no unknown level shows after time 0; unknown, high-impedance and strength come from XSPICE | Verilator prints `x` as 0 (probed) | n - planner |
| Mixed comparison | analog under `TRAN_VOLTAGE`; each digital edge within the `cross` `ttol` plus one tick plus the declared delays of the XSPICE bridges, 1 ps each | probed: the delays show as printed | n - planner |
| Self-judging run cases | a case names each check after its rule (`require("8.2.3", …)`) and the runner requires exactly the names its header lists, each passing | probed: records carry name and pass; a check that never ran is then a failure, not a silence | n - planner |

**Open questions:** none left unwritten - the four product questions (A to D) are under "Questions for the user", each with the default this plan is written on; they wait for the user's answer.

**Implicit-requirement dimensions.** Input validation: CONF-17 AC 4 (a file that is no library). Failure states: CONF-14 AC 2 to 4, CONF-17 AC 3. Idempotency: CONF-05 AC 3 (a regenerated record is byte-equal). Auth and rate limits: N/A because every tool is local. Concurrency: CONF-17 AC 5 (instances on two threads). Data lifecycle: CONF-05 AC 2 (a record names the hash of its source). Observability: CONF-19 AC 1. External dependency: CONF-05 AC 4, CONF-06 AC 4. State transitions: N/A because the feature keeps no state.

---

## User Stories

Every criterion is one EARS sentence. "The ledger" is the set of tables of `crates/piperine-conformance/ledger/`; "an item" is a numbered rule, a Resolution note or an error code of `docs/spec/`.

### P1: Every rule has its proof ⭐ MVP

**User Story**: As the owner of the specification, I want to start from any rule and reach the program that obeys it and the one that breaks it, so that "the toolchain follows its specification" is a fact I can check.

**Why P1**: it is what conformance means.

**CONF-14** (the ledger)

**Acceptance Criteria**:
1. WHEN the ledger guard runs THEN the system SHALL read every item from `docs/spec/` itself and SHALL fail naming each item that has no ledger row.
2. IF the text of an item differs from the fingerprint in its row THEN the guard SHALL fail naming the item, the row and the new fingerprint.
3. IF a row cites a test or a case that does not exist, or a case that does not name the row's item THEN the guard SHALL fail naming the row.
4. IF a row names no proof for a side its class requires, and no gap id of `GAPS.md` with an owner feature THEN the guard SHALL fail naming the row and the side.
5. The guard SHALL write per part of the specification the number of items by class and the number whose proof is a gap, and `GAPS.md` §9 SHALL carry those numbers.
6. WHEN the feature is verified THEN a sample of at least five rows per lane SHALL each be shown to fail when the behaviour its rule names is broken.

**CONF-15** (accepted and refused programs)

**Acceptance Criteria**:
1. WHEN a case expected to be accepted is checked THEN the system SHALL give no diagnostic.
2. WHEN a case expected to be refused is checked THEN the system SHALL give exactly the listed diagnostics, each with its code and its line and column.
3. WHEN a run case runs THEN the checks it writes SHALL be exactly those its header lists, each passing.
4. IF a case file has no header, names no item, or is cited by no ledger row THEN the guard SHALL fail naming the file.

**Independent Test**: `cargo test -p piperine-conformance --test conformance`.

---

### P1: The specification's tables are their own tests ⭐ MVP

**User Story**: As the owner of the grammar and of the library reference, I want the cases made from the tables, so that a row added to the specification is tested the same day.

**Why P1**: the tables hold more claims than anyone will write by hand.

**CONF-16** (generated coverage)

**Acceptance Criteria**:
1. WHEN the placement cases run THEN for each of the 24 positions of B.2.1 and each construct of its columns, the system SHALL accept the program where the table allows the construct and SHALL refuse it with the table's code where it does not.
2. WHEN the forbidden-form cases run THEN each row of B.3.6 SHALL be refused with the code the row gives.
3. WHEN the library cases run THEN each method of the tables of Appendix H SHALL be accepted with the operand and result types of its row, and SHALL be refused with a type-mismatch code when the result is annotated with another type.
4. IF a table gains a row for which no case can be made THEN the test SHALL fail naming the row.

**Independent Test**: `cargo test -p piperine-conformance --test conformance generated_`.

---

### P1: Digital and mixed behaviour have a second opinion ⭐ MVP

**User Story**: As the owner of the event semantics, I want them compared with simulators other people wrote, so that a misreading of ours cannot pass its own test.

**Why P1**: U2.

**CONF-05** (digital against Verilator)

**Acceptance Criteria**:
1. WHEN each digital twin (the `Counter` of §12.1, the flip-flop of E.1, the pipeline of E.3, the UART of E.4, the buck's `Dpwm` at a fixed duty) runs THEN the change list of every named net SHALL equal the recorded list of its Verilog twin, time in ticks and value bit for bit.
2. IF the hash of a Verilog twin differs from the one its record names THEN the test SHALL fail naming the twin and the command that records it again.
3. WHEN the records are regenerated with the Verilator version they name THEN every record SHALL be byte-equal to the committed one.
4. IF Verilator is absent when records are regenerated THEN the command SHALL fail naming it, and a run of the gate SHALL not need it.
5. IF a change list differs THEN the test SHALL fail naming the net, the first differing time and both values.

**CONF-06** (mixed against ngspice XSPICE)

**Acceptance Criteria**:
1. WHEN each mixed twin (a comparator into a flip-flop into a `D2A` loaded by an RC; the delta-sigma modulator of D.5; a counter-driven converter into an RC) runs THEN its analog rows SHALL agree with ngspice under `TRAN_VOLTAGE`.
2. WHEN those runs complete THEN each digital edge SHALL lie within the `cross` `ttol`, one tick and the declared bridge delays of the XSPICE edge.
3. WHEN the tri-state bus twin runs THEN each resolved level SHALL equal the XSPICE node's state, unknown and high impedance included.
4. IF ngspice or its digital code models are absent THEN the test SHALL fail naming them.

**Independent Test**: `cargo test -p piperine-conformance --test conformance oracle_`.

---

### P1: One value language, two evaluations ⭐ MVP

**User Story**: As the owner of the compiled path, I want every kind of value expression computed at elaboration and in the run and compared, so that the one implementation of each function has a witness.

**Why P1**: U9.

**CONF-11** (elaboration against the run)

**Acceptance Criteria**:
1. WHEN the generated expressions run THEN each SHALL give the same bytes folded in a `const` as computed in a reaction, over integers of 1 to 256 bits, `bool`, `f32`, `f64`, structs, tuples, arrays, enums and `match`.
2. WHEN the set is generated THEN every operator of §1.5, every conversion of §1 that the type rules allow and every method of H.2 to H.5 SHALL occur in it, and the test SHALL fail naming one that does not.
3. IF two evaluations differ THEN the test SHALL fail with the smallest failing expression, its operands and its seed.
4. WHERE C.2.4 names a permitted difference in the last bit THEN the test SHALL exclude exactly the forms C.2.4 names.
5. The system SHALL state in Appendix C.2, per area, what the second opinion is: ngspice, Verilator, XSPICE, elaboration against the run, fused against event-driven, or a closed form.

**CONF-10** (small-signal after a point that never settles)

**Acceptance Criteria**:
1. IF the operating point of a design does not go quiet THEN `ac` SHALL fail with `E0501` or `E0506` naming the net and SHALL give no row.

**Independent Test**: `cargo test -p piperine-conformance --test conformance expressions::`.

---

### P1: A device library can be checked by whoever wrote it ⭐ MVP

**User Story**: As the author of a device library, in any language, I want one command that says which sections of the ABI my file breaks, so that I do not find out inside a simulation.

**Why P1**: `docs/abi/` promises a contract "for a library written in any language" (§8.2); today only our own generator is held to it.

**CONF-17** (the kit)

**Acceptance Criteria**:
1. WHEN `piperine abi-check <library>` runs on a conforming library THEN the system SHALL print one line per ABI section and device type, SHALL print none as failed, and SHALL exit with 0.
2. IF a library breaks a section the kit checks THEN the system SHALL print that section, the device type, the entry and the cause, and SHALL exit with 1.
3. WHILE a check calls the library the system SHALL have already printed the section it is about to check, so that a library that ends the process shows where.
4. IF the file is absent, is not a shared library, or has no `piperine_abi_1` THEN the system SHALL exit with 1 naming the file and the cause.
5. WHEN a device type can be instantiated twice THEN the kit SHALL run two instances on two threads and SHALL require the results of a serial run.
6. WHERE a section does not apply to a device type, or every operand the kit draws makes the device answer `FAULT`, the line SHALL say "not applicable" or "not exercised" with the reason, and SHALL not say passed.
7. WHEN the kit runs on a library the transpiler generated from `std` and on a device written in C THEN both SHALL conform.

**CONF-18** (the ABI's own ledger)

**Acceptance Criteria**:
1. WHEN the ledger guard runs THEN every numbered paragraph of `docs/abi/`, every entry section of chapter 8 and every rule V1 to V9 SHALL have a row that says whom it binds, producer or caller, and cites a kit check or a test.
2. WHEN the kit runs on the broken fixture of a producer row THEN it SHALL report that section and no other as failed.

**Independent Test**: `cargo test -p piperine-abi-conformance` and `cargo test -p piperine-cli --test commands abi_check::`.

---

### P2: The galleries' other rows

**User Story**: As a reader of Appendices D, E and F, I want the operating point, the sweeps and the time points of the walkthroughs proven, not only the waveforms.

**Why P2**: the galleries run already; this is the rest of what they say.

**CONF-12** (walkthrough rows)

**Acceptance Criteria**:
1. WHEN the gallery ledger guard runs THEN each of the 277 walkthrough rows SHALL be cited to a test, or marked as a statement of structure or as explanatory text.
2. WHEN a gallery model runs in `op`, `dc`, `ac` or `noise` as its walkthrough says THEN each stated observable SHALL be asserted with the value the row gives or the closed form it names.
3. IF `ShareCharge` (F.5) starts with its switch closed THEN the operating point SHALL fail with `E0503` naming the holds and the switch.
4. IF a row contradicts the normative parts THEN the test SHALL hold the normative behaviour and the row SHALL be reported to the user as a defect of the specification.

**Independent Test**: `cargo test -p piperine-conformance --test conformance gallery_`.

**CONF-04** (margins)

**Acceptance Criteria**:
1. WHEN this feature completes THEN the twins `diode_iv` and `tran_rc` SHALL have the cause of their thin margin recorded in their test's header, with the experiment that shows it.

---

### P1: What it costs and what it finds ⭐ MVP

**User Story**: As the owner of the machine and of the gate, I want the suite's price known before it joins the gate, and what it finds repaired.

**Why P1**: a suite too slow to run proves nothing.

**CONF-19** (cost)

**Acceptance Criteria**:
1. WHEN the feature is verified THEN its verification report SHALL give the measured wall time, CPU time, peak memory and cache size of the conformance target, cold and warm.
2. The conformance target SHALL compile at most 200 new designs, those of the galleries, the twins and the planted cases included, and a guard SHALL fail naming the count above that. (Amended 2026-12-24, PARA REVISÃO: the coordinator's decision under the user's delegation of that day, not the user's. The bound was 120, over the run cases and the expressions alone. The whole target compiles 198: 109 run cases, 8 designs of expressions and 81 of the gallery walkthroughs, the twins and the other tests, in 24 min 1 s cold and 12 min 54 s warm. None of the 198 is an accidental copy of another.)
3. WHERE the random expression count is raised above the fixed seeds or records are regenerated, the run SHALL be asked for by name and SHALL be no stage of the gate.

**CONF-20** (defects)

**Acceptance Criteria**:
1. WHEN a case shows that the toolchain contradicts a rule THEN the finding SHALL be written with its rule, its program and both behaviours before any code changes.
2. WHEN this feature completes THEN no finding SHALL be open except one whose form a later feature owns, and that one SHALL have its row in `GAPS.md`.

---

### P3: The documents say what is true

**User Story**: As a reader of `GAPS.md`, `ROADMAP.md` and the Book, I want them to say what is proven and how to run it.

**Why P3**: no behaviour depends on it.

**CONF-13** (documents)

**Acceptance Criteria**:
1. WHEN this feature merges THEN `GAPS.md` SHALL list neither U2, U4 nor U9, and `ROADMAP.md` SHALL mark the feature delivered.
2. WHEN this feature merges THEN `docs/abi/` SHALL say which sections `piperine abi-check` checks, and the Book SHALL show the command with its output held by a test.

---

## Edge Cases

- WHEN two items carry one id (B.3.7 rule 10, H.10 rules 1 to 3) THEN the ledger SHALL tell them apart by order of appearance, and the duplicate SHALL be reported to the user as a defect of the specification's numbering.
- WHEN one program proves several rules THEN each rule SHALL be named in it, and the rows SHALL share the file.
- WHEN a code is raised only through `extern` modules or gradients (`E0124`, `E0807` to `E0809`) THEN its row SHALL carry the owner feature's gap.
- WHEN a Verilog twin and the model differ by a documented semantic THEN the twin SHALL be written so that the difference cannot show, and its header SHALL say how.
- WHEN a rule can only be refused at run time THEN its refused side SHALL be a run that fails with the rule's code.

---

## Cost

Probed 2026-12-23 with an already built debug binary, on the 12-thread, 24 GB machine under load. The totals are estimates from those unit costs; T67 replaces them with measurements.

| Part | Unit cost (probed) | How many | Cold | Warm | In the gate |
| ---- | ------------------ | -------- | ---- | ---- | ----------- |
| Guards over the ledgers | text only | 1 665 + 277 + 70 rows | seconds | seconds | yes |
| Check cases (written and generated) | 0.2 to 0.34 s, 31 MB | at most about 1 500 | 450 CPU s | the same | yes |
| Run cases, one design per section | 8.6 s wall, 9.5 CPU s, 301 MB to build; 0.8 s warm; 9 MB of cache | at most 200, every compiled design counted (AC 2) | 1 100 CPU s | 100 CPU s | yes |
| Expressions, about 200 to a design | 9.5 CPU s | 8 designs, inside the 200 | - | - | yes |
| Verilator records | 0 when compared; 15 CPU s to record | 5 | 0 | 0 | compared yes, recorded no |
| XSPICE | 0.8 s at a step of 1 ps | 4 | 3 s | 3 s | yes |
| ABI kit | a C compile and calls | 1 good and 10 broken libraries | seconds | seconds | yes |

About 1 600 CPU seconds cold and 550 warm: at the working cap of three CPUs, 9 minutes cold and 3 warm. For comparison, the last full gate on a loaded machine was 2 h 46 min of tests. Peak memory is bounded by the parallel `rustc`s, about 300 MB each. The compile cache grows by about 1.1 GB, against 8 to 9 GB held today and a limit of 16 GB.

---

## Gaps closed

| `GAPS.md` id | Requirement(s) | How |
| ------------ | -------------- | --- |
| U2 | CONF-05, CONF-06 | Verilator records and ngspice XSPICE |
| U4 (the rest after the closure) | CONF-12 | the walkthrough rows |
| U9 | CONF-11 | elaboration against the run over the whole value language, and Appendix C.2 naming the second opinion per area |
| §9, the share per part | CONF-14 AC 5 | the numbers come from the ledger |

---

## Dependencies

- `spec-closure`, all phases, on `main`: the texts are settled, `per_item.tsv`, `code01_ac3`, the gallery harnesses and `mixed_analyses` exist.
- `mcu-cosim`, on `main` already: `ExternalLibrary`, the descriptor checks and `REVISION`.
- Not needed: `host-analyses`, `sweeps-montecarlo-optimization`, `foreign-models`, `gradients`. The rules they deliver get rows with their owner; each of those features then turns its rows into proofs.

## Size

67 tasks in six phases, 14 parallel lanes (`tasks.md`).

---

## Requirement Traceability

| Requirement ID | Story | Tasks | Status |
| -------------- | ----- | ----- | ------ |
| CONF-01 | twins (approved spec) | - | Dropped: `spice-models`, `spec-closure` PROOF-02 |
| CONF-02 | twins (approved spec) | - | Dropped: `spec-closure` T422 to T431 |
| CONF-03 | twins (approved spec) | - | Dropped: `spice-models` SPM-30 |
| CONF-04 | P2: the galleries' other rows | T50 | Pending |
| CONF-05 | P1: a second opinion | T7, T47, T48, T59 | Pending |
| CONF-06 | P1: a second opinion | T49 | Pending |
| CONF-07 | spec traces (approved spec) | - | Dropped: `spec-closure` T435, T440; CONF-12 AC 3 |
| CONF-08 | Part V rules (approved spec) | - | Dropped: `spec-closure` T436 |
| CONF-09 | the rule gate (approved spec) | - | Replaced by CONF-14 |
| CONF-10 | P1: two evaluations | T50 | Pending |
| CONF-11 | P1: two evaluations | T45, T46, T65 | Pending |
| CONF-12 | P2: the galleries' other rows | T40 to T42 | Pending |
| CONF-13 | P3: documents | T64, T65 | Pending |
| CONF-14 | P1: every rule has its proof | T1, T3, T4, T8 to T39, T57, T58, T66 | Pending |
| CONF-15 | P1: every rule has its proof | T5, T9 to T39 | Pending |
| CONF-16 | P1: tables are tests | T43, T44 | Pending |
| CONF-17 | P1: a device library can be checked | T6, T51 to T53, T55, T56 | Pending |
| CONF-18 | P1: a device library can be checked | T54, T55 | Pending |
| CONF-19 | P1: cost | T5, T67 | Pending |
| CONF-20 | P1: cost and defects | T60 to T63 | Pending |

**Coverage:** 20 total; 6 dropped or replaced, 14 mapped to tasks, 0 unmapped.

---

## Sources

- The user, 2026-11-18: "Sobre as open questions, vou de aceito todas ok?"; `ROADMAP.md` row 8: conformance is "muito importante".
- The coordinator's brief of 2026-12-23 (scope of the refinement; not a user approval).
- `GAPS.md` §8 (U1 to U11) and §9 at `8e9441fc5` and at the head of `sc-11-twins`; `spec-closure` `tasks.md` phases 9d and 11 to 14, `spec.md` PROOF-02 to PROOF-04.
- `docs/spec/index.md` §0.3 and "Notes"; Appendices B.2, B.3, C.2, D, E, F, H; `docs/abi/` chapters 1 to 13.
- Counts: a script over `docs/spec/*.md` at `8e9441fc5` (1 286 rules, 187 notes, 192 codes; 503 rules spelled in tests; 277 walkthrough rows; 54 numbered ABI paragraphs, 55 on `main`).
- Probes of 2026-12-23: Verilator 5.032, ngspice-47 with `digital.cm`, `piperine check` and `run`.
- `.specs/STATE.md` MD-38, MD-51, MD-92.

---

## Success Criteria

- [ ] A reader picks any rule of the specification and finds its proof in one table.
- [ ] Changing one word of a rule fails the suite until someone confirms its proof.
- [ ] The five digital twins match Verilator event for event; the four mixed ones match XSPICE.
- [ ] `piperine abi-check` passes a device written in C and names the broken section of each of the ten broken ones.
- [ ] The target runs within the cost above, measured.
