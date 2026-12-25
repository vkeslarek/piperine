# book-excellence: specification

**Approved** by the user, 2026-12-25: "Ok, segue autônomo. Escreve o book que quero ler. O capítulo de exemplo ficou muito
bom!" The sample is the mould (D10 of the review page). The user named no choice for D1 to D10, so they stand at their
recommended defaults under the delegation, to be shown at the Book review.
**Inputs:** `idea.md` (the user's wishes, 2026-12-07), `review.md` (the Book read whole, 2026-12-25), `sample.html`
(chapter 6 rewritten to the rubric below).
**Base text:** `docs/book/content.html` at `origin/all-join-round-5`; Part 5 at `origin/mcu/join`.

## Problem Statement

The Book is approved and liked as a base, and it reads as a book about MSL: the language first, in the order of its
grammar, and circuits as its examples. The user wants a guide to building and checking circuits with Piperine that
teaches the language on the way, didactic and precise at once, in which every chapter knows where it comes from and
where it goes, and which a verifier can rate "excellent" by checkable criteria.

`review.md` finds that the sentences, the examples and Part 4 already meet that wish, and that six things do not:
the path from chapter 1 to the next real circuit crosses three chapters of value language; reference chapters stand
in the reading line while tutorials hide in reference chapters; no chapter states what the reader has or hands over
to the next; 327 of 754 blocks are only `shown`, twelve of them hand-drawn outputs in a form the program does not
print; project status is reported inside the Book; and the assumed reader is a Rust programmer.

This feature reorders the Book into a path, gives each chapter a contract, puts a run behind every result, and holds
every chapter to one rubric. It rewrites as little as that needs: most paragraphs and nearly all listings stay.

## Out of Scope

- The text of `docs/spec/` and `docs/abi/`. A divergence the rewrite finds is fixed in the Book or the code, or goes
  to the user as a proposed amendment.
- New language or tool features. Where a task of the path meets a refusal, the Book shows the refusal as the
  program prints it and the gap keeps its owner in `GAPS.md`.
- The look of the Book (`template.html`), beyond what the new parts and the appendix page need in `build.py`.
- The ESP32 build of Part 5 and the unexplained 40 mV swing of chapter 41: both are code work of `mcu-cosim`. This
  feature rewrites Part 5's text only when that work has landed.
- Translating the Book.

## Assumptions & Open Questions

Each row is a decision that is the user's. The "chosen default" is this spec's recommendation; the tasks are
written for it, and `tasks.md` says what changes if the user chooses otherwise.

| Assumption | Chosen default | Rationale |
| --- | --- | --- |
| D1. How far the order may change | Arc B, "path first": the chapters are regrouped into six parts (below); language detail moves behind the circuits; reference moves to a last part | The first finding of the review is the order. Polishing each chapter in place (Arc A) leaves three language chapters between the reader and the second circuit |
| D2. The primary reader | The circuit designer (analog, power, mixed-signal) who wants a design verified; the digital designer second; the tool builder is served by the last part | It is the reader of the user's own examples ("verify a converter, characterize a part, sweep, find a corner"), and today's mistakes tables are written for a Rust programmer |
| D3. One running design or several | One spine and small satellites: the buck converter is met in the mixed-signal chapter, designed in Part 2, and driven by firmware in Part 4, with one power stage and declared values; the amplifier stage carries Part 2's first four chapters; each other chapter has a small circuit of its own | The Book already has three unrelated bucks and a fourth in Part 5. One family costs little and gives the Book its line. One circuit for everything would force digital and SPICE chapters onto a converter |
| D4. Where the reference lives | In the Book, as a last part "Reference", and the 1.2 MB param table as an appendix page of its own, linked from every SPICE chapter | One artifact stays one address. Chapter 34 is a quarter of the Book's lines and makes the page slow |
| D5. Design part before the SPICE library | Yes: Part 2 is "From a model to a design", Part 3 the SPICE library | Part 2 needs only the path of Part 1 and uses no library device. The reader meets sweeps and margins while the buck is fresh |
| D6. Exercises | Keep "Try it" as it is, one per chapter, the answer printed with it, and every printed answer held by a test | The form works and is liked. A second kind of exercise is new text with no finding behind it |
| D7. `Status` callouts | Removed from the Book. A form that is refused is shown where an example meets it, with the code; the list lives in `GAPS.md` | A guide says what runs. Two status boxes contradict each other today |
| D8. Chapter cross-references | Written by section id and numbered by `build.py` | The review found seven stale chapter numbers; a reorder would make dozens |
| D9. An appendix "Coming from Rust, Verilog or SPICE" | Yes: the mistakes rows and lists that explain MSL by another language move there | They are useful to that reader and dry to the others |
| D10. Part 5 (firmware) in this feature | In scope as text, last, and only after `mcu-cosim` is on main with both targets built | Its text depends on results that do not exist yet |

**Open questions:** D1 to D10 above wait for the user. Nothing else is open: the questions of `idea.md` are answered
by D1 (reorder), D2 (audience), D3 (running designs), D4 (reference), D6 (exercises), and "how are chapters reordered
while every listing keeps its test" by BEX-07 below.

## The arc

In five lines: (1) run a circuit and watch it; (2) learn the constructs one design at a time, analog, digital, then
both, and see what the solver does with them; (3) turn a model that runs into values you can trust, on an amplifier
and then on the converter; (4) place real devices from the SPICE library and drive the converter from firmware;
(5) write models for others to reuse, with the reference at hand.

### The parts (Arc B)

Section ids do not change, so no inventory id changes by a reorder alone. "From" names today's chapter numbers.

| Part | Chapter (working title) | From | Kind |
| --- | --- | --- | --- |
| **1 Circuits** | 1 Welcome: an RC filter | 1 | teach |
| | 2 The arithmetic of a model | 2 | teach |
| | 3 A clock and a counter: state you can watch | 5 (blinky, `emit`, records, first values) | teach |
| | 4 Natures and carriers: wires of every kind | 6 (the sample) | teach |
| | 5 Building from parts | 7 (first half) | teach |
| | 6 Just enough types | 3 (Option, enums, structs, `match`), 4 (reading `<…>`), 5 (enum on a wire, undriven input) | teach |
| | 7 Analog behavior | 8 (first half), library sources as a user | teach |
| | 8 Digital behavior | 9, 5 (`Logic`), 6 (bundle), one resolved net | teach |
| | 9 Mixed-signal: the converter's loop | 10 | teach |
| | 10 Inside a simulation | 11 (without "Many points from one run"), 23 (a transient in pieces) | teach |
| | 11 Other questions to ask a circuit | 15 (`tf`, `pz`, `pss`, Fourier, `nodeset`, `repl`), 20 (one run per analysis), 8 (noise) | teach |
| | 12 Reading errors | 14 | teach |
| | 13 Projects and packages | 12 | teach |
| **2 From a model to a design** | 14 One circuit, many points | 35, 11 (grid) | teach |
| | 15 What moves what: slopes | 36 | teach |
| | 16 Sizing a circuit | 37, 11 (search) | teach |
| | 17 Parts that are not exact | 38, 11 (Monte Carlo) | teach |
| | 18 A design from end to end | 39 | teach |
| **3 The SPICE library** | 19 to 28 | 24 to 33 | manual |
| **4 Firmware in the loop** | 29 to 33 | 40 to 44 (`mcu/join`) | teach |
| **5 Models for others** | 34 Types in depth | 3 (rest) | teach |
| | 35 Traits and generics | 4 | teach |
| | 36 Templates, aliases and many instances | 7 (second half), 8 (law and waveform, nullor, coupled inductors) | teach |
| | 37 Nets with many drivers | 9 (resolved nets), 6 (`Resolve`) | teach |
| | 38 Writing a device by hand | 19 | teach |
| **6 Reference** | 39 Cheat sheet | 16, 2 (keywords), 5 (eleven concepts) | reference |
| | 40 Core and standard library | 13, 8 (operators) | reference |
| | 41 The command line | 15 (reference half) | reference |
| | 42 The host library | 23 (tables) | reference |
| | 43 The solver: every analysis and option | 20 (reference half) | reference |
| | 44 Inside Piperine | 17, 21, 22 | reference |
| | 45 The device ABI: a guide | 18 (first half; the rest is `docs/abi/`) | reference |
| | Appendix A: every param of the library | 34 | reference, own page |
| | Appendix B: coming from Rust, Verilog or SPICE | rows of 2-5, 12, 24 | reference |

Under Arc A (in place) the table is today's contents; BEX-01 to BEX-06 and BEX-08 to BEX-10 apply unchanged and
BEX-07 shrinks to moving chapter 34 and the six tutorials of chapter 15.

### The running designs

| Design | Where it is built | Where it returns | What it carries |
| --- | --- | --- | --- |
| RC filter (`rc`) | 1 | 2 (its numbers), 8 (its verdict), 10 (as the divider with a capacitor), 12 | first run, `emit`, hosts, tests |
| Counter and PWM | 3 | 8 (counter, debouncer, PWM, check), 9 (the PWM drives the converter) | state, events, checks |
| **Buck converter (the spine)** | 9 (power stage, integrator loop) | 10 (why a fast clock is slow), 18 (PID, corners, boards), 30 (firmware closes the loop with the gains of 18) | mixed-signal, design, firmware |
| Amplifier stage (`stage`) | 14 | 15, 16, 17; 26 (the same stage with a `Bsim` device, as a Try it) | margins, sweeps, search, yield |
| One small circuit per chapter | clipper (7), alarm line, heater and motor (4), ladder and low-pass (5), divider (10) | - | the construct of that chapter |

The buck is one family: one `PowerStage` text, two declared sets of values (a slow one for a first loop, a fast one
for the design), and each chapter that uses it says which and why in one sentence.

### Each chapter's contract

"Before" is what the Goal box states the reader can do; "after" is the task with a number that the chapter ends
on; "prepares" is what the closing section hands over. The writer of a chapter may sharpen the wording and may not
change the dependency.

| Ch | Before | After (a result the reader produced) | Prepares |
| --- | --- | --- | --- |
| 1 | nothing | the RC's step response printed, its 693 ns crossing explained, the same from a program | every later "Run it" |
| 2 | 1 | the RC's time constant, thresholds and divider computed in MSL, with what arithmetic does at its limits | params and `where` in 3 to 5 |
| 3 | 1, 2 | a clocked counter whose every edge is a record, read from the shell, Python and Rust | 8; `emit` everywhere |
| 4 | 1, 3 | a resistor's temperature, a motor's speed, a two-driver line's value | 5, 8, 9 |
| 5 | 4 | a ladder of N stages built by a loop, its nodes named by path, a low-pass with memory | 7, 9 |
| 6 | 3, 5 | a window monitor whose state is an enum, an input that may be absent handled on purpose | 7, 8 |
| 7 | 4 to 6 | a diode clipper: waveform, clipping instant against a hand value, a Newton trace of a hard case | 9, 10 |
| 8 | 3, 6 | a debounced button and a PWM, each with a check and a verdict from `piperine test` and a program | 9 |
| 9 | 7, 8 | a converter that starts and regulates, its loop read period by period, its acceptance test | 10, 18, 30 |
| 10 | 9 | the reader says, for one run, where the steps went and why; a failure read from its code | 11, 12, 14 |
| 11 | 10 | gain and phase, noise, poles, a periodic steady state and its harmonics of one small circuit | 16 to 18, Part 3 |
| 12 | 1 to 10 | three broken designs repaired from their messages | - |
| 13 | 1 to 10 | a library used from a second project, with a locked dependency | Parts 3 and 5 |
| 14 | 9, 10 | four wishes as margins, a map, a corner table | 15 to 17 |
| 15 | 14 | which part moves which margin, before any sweep | 16 |
| 16 | 14, 15 | values chosen by a search, and the reasons to trust or distrust them | 17, 18 |
| 17 | 16 | a yield, the part that causes the failures, a design centred for it | 18 |
| 18 | 9, 14 to 17 | a controller's three gains that pass two corners and 199 of 200 boards | Part 4 |
| 19 to 28 | 7, 10, 11 | per chapter: one device placed, one curve measured and checked, one use in a circuit | each other; 14 |
| 29 to 33 | 9, 18 | firmware that measures, acts, talks, survives a fault, and builds for two targets | - |
| 34 to 38 | Part 1 | a reusable model of each kind: a typed param set, a generic part, a template, a bus nature, a hand-written device run in a design | - |
| 39 to 45 | any | (reference: no task) | - |

## The rubric for "excellent"

A chapter is excellent when a verifier who did not write it answers **yes** to every line that applies, and backs
each answer with a quoted line of the chapter (for a "no", the line that breaks it; for a "yes" on R1, R2, R5 and
R6, the line that meets it). Taste is not a criterion: where a line cannot be settled by a quote or a count, the
answer is "yes". Teaching chapters take R1 to R10. Manual chapters (Part 3) take R1 to R10 with R3 read per device.
Reference chapters take R4, R6, R8, R9, R10 and RR.

| # | Question | How it is settled |
| --- | --- | --- |
| R1 | Does the Goal box say what the reader can already do (with chapter references), what they will have done by the end (a task with a result that can be checked), and what the chapter prepares? | Quote the three clauses |
| R2 | Does the chapter close by saying what comes next and why? | Quote the closing sentence that names the next chapter and the reason |
| R3 | Does every section that introduces a construct open with a circuit or a question about one, before the construct? | For each `h3`, quote its first sentence. Sections marked as rules to come back to are exempt: at most one per chapter, after the examples |
| R4 | Is every term explained where it is first used, or in an earlier chapter of the path? | List the terms in bold or in code that are new in this chapter; for each, the explaining sentence, or the earlier chapter found by search. A pointer forward ("chapter N builds it") is allowed; needing chapter N to follow the page is not |
| R5 | Is each main result held against a pencil estimate, and the difference explained? | Quote one such sentence for each example the chapter runs |
| R6 | Does every sentence that states a number or an outcome have, in the chapter, the program's output that contains it? | Quote any that has none. No output block is drawn by hand; every block's inventory row is `run`, `held`, `fragment` of one of those, or `refused` with an owner; `shown` remains only for a file tree |
| R7 | Does each listing add only constructs that the list under it explains? | Name each construct a listing uses that no earlier chapter and no bullet under it explains |
| R8 | Is the voice direct? | None of: "you do not need to know", "do not worry", "simply", "just" (as a softener), "obviously", "of course", "easy"; no sentence about the project's state ("exists and is growing", "today", a feature name, "not run yet"); no paragraph over 130 words. Quote any hit |
| R9 | Does a program appear where a program is the right tool? | The chapter has a host box (shell, Python, Rust) whose question a single command cannot answer, with its output held; or the chapter's row in the contract table says why it has none. The reference chapter 42 uses nothing no earlier chapter ran |
| R10 | Is it exact? | Three claims per section, chosen by the verifier, each found in `docs/spec/` or `docs/abi/` with its paragraph; every chapter reference resolves to the chapter that does what is said; every error code is in appendix E of the spec and is raised by a test of `tests/book/`; every "Try it" answer is held by a test |
| RR | (reference only) Does each entry say what it is for and where the Book teaches it? | Each table has a column or a line that points to the teaching chapter; a row with neither is quoted |

Across the Book, once, at the end: every design of "The running designs" appears where the table says, with the
same text of its shared modules; no section is told twice in full (a recall of three sentences with a pointer is
not a repeat); `tests/book/inventory.tsv` has no `shown` row but file trees.

## User Stories

### P1: A reader gets a circuit done, and learns MSL on the way (BEX-01, BEX-02, BEX-03)

As an engineer who has never seen MSL, I read from chapter 1 and each chapter gives me a design question, a circuit,
a run and a checked answer.

**Acceptance Criteria**

1. WHEN a teaching chapter is verified, the chapter SHALL get "yes" on R1 and R2 with the quoted lines in `verification.md`.
2. WHEN a section of a teaching chapter introduces a construct, the section SHALL open with a circuit or a question about one (R3).
3. The Book SHALL place no chapter of Part 1 after a chapter that it is listed as "before" in the contract table.
4. IF a term is new in a chapter, THEN the chapter SHALL explain it at its first use or an earlier chapter of the path SHALL have explained it (R4).
5. WHEN a listing uses a construct for the first time in the Book, the list under that listing SHALL explain the construct (R7).

### P1: Every result is the program's (BEX-04, BEX-05)

As a reader, I can trust a number because the page shows where it came from.

**Acceptance Criteria**

1. WHEN a sentence states a number or an outcome of a run, the chapter SHALL hold the program's output that contains it (R6).
2. The Book SHALL contain no output block that the program did not print.
3. The inventory SHALL have, for every block, a row whose verdict is `run`, `held`, `fragment`, or `refused` with an owner; `shown` SHALL remain only for file trees.
4. WHEN a chapter runs an example, the chapter SHALL compare one result of it with a hand estimate and explain the difference (R5).
5. WHEN a "Try it" prints an answer, a test of `tests/book/` SHALL hold that answer.

### P1: The Book is exact and speaks plainly (BEX-06, BEX-08)

**Acceptance Criteria**

1. WHEN the verifier samples three claims of a section, each SHALL be found in `docs/spec/` or `docs/abi/` (R10).
2. The Book SHALL contain none of the phrases of R8 and no `Status` callout.
3. WHEN a chapter refers to another, the reference SHALL be written by section id and numbered by `build.py`.
4. IF the rewrite finds a sentence against the spec, THEN the task SHALL fix the Book, or fix the code, or record a proposed amendment for the user, and SHALL NOT leave it.

### P1: A reorder loses no proof (BEX-07)

**Acceptance Criteria**

1. WHEN a listing moves inside the Book with its text unchanged, its fingerprint SHALL be unchanged and its test SHALL hold it under its new id.
2. WHEN a task ends, `cargo test -p piperine --test book inventory` SHALL pass on the task's branch.
3. The Book SHALL lose no listing that has a test, unless the task names the listing and the reason in its commit.

### P2: Programs where programs belong (BEX-09)

**Acceptance Criteria**

1. WHEN a teaching chapter's question needs a loop or a decision, the chapter SHALL show it from the shell, Python and Rust with the output held (R9).
2. The host reference chapter SHALL teach nothing that no earlier chapter ran.

### P2: One spine design (BEX-10)

**Acceptance Criteria**

1. The buck converter SHALL use one `PowerStage` text in chapters 9, 18 and 30, and each SHALL state its values and why.
2. WHEN Part 4 closes the loop in firmware, it SHALL use the converter and the gains of chapter 18.

## Requirement Traceability

| ID | Requirement | Rubric | Stories |
| --- | --- | --- | --- |
| BEX-01 | Each chapter has an opening contract and a closing hand-over | R1, R2 | P1 reader |
| BEX-02 | Teaching sections are task-first; the order of Part 1 follows the contract table | R3 | P1 reader |
| BEX-03 | Terms and constructs are explained at first use | R4, R7 | P1 reader |
| BEX-04 | Every stated result has the program's output; no hand-drawn output; no `shown` block but trees | R6 | P1 result |
| BEX-05 | Each example is checked by hand; each "Try it" answer is held | R5, R10 | P1 result |
| BEX-06 | Claims agree with the spec; references are symbolic; codes exist | R10 | P1 exact |
| BEX-07 | A move keeps every listing's test and inventory row | - | P1 reorder |
| BEX-08 | The voice rules; no `Status` callouts | R8 | P1 exact |
| BEX-09 | Host examples spread; the host chapter is detail only | R9 | P2 hosts |
| BEX-10 | The buck is one family from chapter 9 to Part 4 | whole-Book check | P2 spine |

## Standing rules this feature keeps

- Every listing is held by a test in `tests/book/` and a row of `tests/book/inventory.tsv`. A rewrite moves
  listings; it never drops their proof.
- Host examples are spread through the teaching chapters; the host chapter keeps only detail.
- The voice is direct and never condescending.
- Fable writes the Book; Opus verifies, chapter by chapter, with the rubric; the full gate runs once at the end;
  the artifacts are republished and the user reviews the Book before the merge.
- Numbers may move only with the code. A re-pin is exact.

## Sources

- `idea.md`: the user's wishes and questions (2026-12-07).
- `review.md`: the findings, by chapter, with quoted lines.
- `sample.html`: chapter 6 to this rubric; its header lists what changed and the runs behind its numbers.
- Memory notes `book-didactic` and `book-review-gate` (the user's standing rules on hosts and on review).
