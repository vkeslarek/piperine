# Amendment draft: Appendix C (implementation)

**Status**: draft of phase 0b (T15), read by the review of T21 against the design. Nothing here is in `docs/spec/` yet.
**Sources**: `principles.md` (T4: P3.3, P3.4, P3.8, P3.10, P5.3, P5.4, P5.5, the code map rows `E0106` and `E0341`), `design.md`
(the amendment plan rows "0", "6" and "11"; D-19), `spec.md` (EVAL-03, EVAL-07, EVAL-09, PROOF-03, TEXT-01), and the decisions
CD-119, SC-8 and X2 (`GAPS.md` row X2, old `spec-closure` SC-09).
**How to read it**: each block names the section of `docs/spec/appendix_c_implementation.md` it rewrites and gives the text as
it will read. A tag at the end of a sentence names the requirement or decision it states. Appendix C is informative; the three
limits and the three exposures are stated here because Part I and Part V cite them (P3.8, P3.10), and they are the only
numbers of C that a model can meet as an error code.
**Lands in** (rewritten by the fix of phase 0, round 3, R3-4: each section lands with the task that changes the code it states; the one list, row by row, is `compat/draft-receivers.md`): phase 0, T34 (SC-8, X2, the C.2.1 rows of CD-119, the temperature rows of SC-28); the C.1.2 row of `let` and value inputs with T56; C.1.1, the sentence that opens C.1 and C.2's limits and exposures with T238 (phase 6); the run keys `ttol` and `dt_min` with T407; C.2.3 per item, and its `source_nets` row, with T444.

---

## Introduction, three sentences changed

The sentence "Where the reference implementation does not yet meet a guarantee, the row says so and cites Appendix G.6" stays,
and G.6 now lists only what `GAPS.md` lists (SC-8, below). The sentence that opens C.1 and the sentence that opens C.2 change:

> ## C.1 Lowering to AIR
>
> Structure is resolved at elaboration. A call is a residual call, lowered as written, unless its signature has an
> elaboration-value type, and then it is specialised (C.1.1). AIR v2 therefore sees flat instances, core primitives, and the
> functions the program calls. [EVAL-03; P3.3]

> ## C.2 Reference implementation
>
> How the Piperine solver meets Part V. Every number is a default; **the host may change those that have a run key** (the run keys of
> §23: `reltol`, `abstol`, `vntol`, `trtol`, `temp`, `resolution`, `maxrounds`, `maxmicro`, `max_steps`, `ttol`, `dt_min`, and a transient
> request's `max_step`, which is a run key too); the other
> numbers are fixed by the implementation and are listed in C.2.1 for the reader, not as a promise. [CD-119]

(The old sentence read "Every number is a default the host may change", which the Book's two immutable numbers contradicted.)

---

## C.1.1 What elaboration removes

The table changes in four rows and gains a note. Rows not named are as today (bundles, generation `for` and `if`, the standard
library).

| Language construct | Resolved by | Section |
| --- | --- | --- |
| templates, aliases, binning functions | evaluation: a template is a module with some params bound (§8.4); an alias is a named template stored as written, its chain to its module a derived walk | §8.4, §8.6 |
| generics, const generics | one specialisation per tuple of type and const arguments (P3.3, third class); a length is the value an expression evaluates to at an instantiation | §8.1, §3.8 |
| value inputs, results, named expressions | an instance is placed where it is written, with its own path, params and streams; its result is a named value that the placer may read any number of times, each read the same value (P5.4); an instance fused into its placer keeps its path and branch currents | §8.2, §8.3 |
| functions and closures | the partial evaluator of P3: a call whose signature has an elaboration-value type is specialised once per tuple of its type and const arguments and the leaf sets of its elaboration-value arguments, and the specialisation is memoised and called; every other call is a residual call | §3, §3.9 |

> **Note (informative).** An implementation may inline a call, a value input or an instance into its placer. Inlining is a
> choice of the plan, not a fact of the language: no rule of the specification depends on it, and a known value is never
> substituted outside a required evaluation (P3.3, P3.10). The sentence "functions and closures | inlining" and the
> sentence "their instances are hoisted to the module" of the previous text were descriptions of one implementation and are
> removed. [EVAL-03, CALL-03; P3.4, P5.3, CD-11]

---

## C.1.2 The lowering table

SC-8 is one pass over the table, against the code and `GAPS.md`. A row keeps a status only when `GAPS.md` lists the refusal; the
six rows that said "gap (G.6)" are:

| Row | Before | After |
| --- | --- | --- |
| a carrier whose nature implements `Resolve` | gap (G.6) | no status: it runs. `Tran` on nets of a `Resolve<Driven>` nature is elaborated and run, and `piperine-parity`'s `source_carriers` holds the resolved drives; the four `resolved-nets` rows of `GAPS.md` are closed |
| `let` and value inputs | inlined at each read; their instances hoisted to the module; gap (G.6) | an instance with its own path whose result is a named value (P5.4), fused or not by the plan; no status |
| switch branch | gap (G.6) | no status: it runs. `source_behavior`'s `switch` target holds a branch that changes kind at the step after the instant (`a_switch_changes_kind_at_the_step_after_the_instant`) |
| `limit(x, f, seed)` | gap for user `f` (G.6) | no status: a user `f` is a closure that the evaluator specialises (P2.3) |
| `at`, `cross` | landing is a gap (G.6) | no status: `source_execution`'s `landings` target holds a landing that is located again and fires (`a_crossing_whose_landing_does_not_cross_is_located_again_and_fires`) |
| event times as integer ticks (§15) | gap (G.6) | no status: the event queue holds integer ticks and `buck_closed_loop` counts them |

The status "the periodic small-signal and noise linearization is not implemented (G.6, G.37)" of the row "analyses the host
builds" in C.2 stays, because `GAPS.md` lists it. [SC-8, X2]

The text cited two names that are not in the code: `Stage::jump` (C.2, the restart row; it is removed) and the target `source_nets` (C.2.3; the target is `source_carriers`, module `nets`). Both are corrected in place. Notes 1 to 7 under the table
stay, with note 5, which was missing from the numbering, left out and the list renumbered 1 to 6.

---

## C.2 Reference implementation

### The table, one row added and one row corrected

**The jump row**: the parenthesis "(`Stage::jump`, `TrBdf2::jump_coefficients`: `(1/h, 0, −1/h)`)" in the row "restart (§15.2)"
reads "(`TrBdf2::jump_coefficients`: `(1/h, 0, −1/h)`)". The type `Stage` has no function `jump`; the coefficients are
`TrBdf2::jump_coefficients` and the second stage of the step that reads a delivered jump is run as backward Euler over the whole
step. [SC-8]

**The row added**, after the row "integer width limit":

| Part V guarantee | Piperine algorithm | Status |
| --- | --- | --- |
| a required evaluation ends (§1.2, P3.8) | three limits, held in one `EvaluationLimits { steps, specialisations, instance_depth }`. A **step** is one call of a function or one iteration of a loop inside a required evaluation; the **step limit** bounds the steps of one required evaluation, and the **specialisation limit** bounds the specialisations of one function; passing either is `E0106`, naming the evaluation or the function. The **instance depth** bounds the nesting of instances; passing it is `E0341`. A recursion that makes no structure (in `analog` or elsewhere) is a residual recursive function and is not bounded by these limits; one that makes structure and whose depth is not `const` is `E0126`. The call depth of C.2.1 bounds a chain of environments (P2.2). A panic in a required evaluation is `E0104`, in a run `E0105` | |

[EVAL-07 AC 1 to 3; P3.8, CODE-01]

### The temperature rows (SC-28; moved here from the index draft by T21)

The row "temperature" of C.2 and the row "`temperature`" of C.2.1 read, in their default cell: "none: the model reads `None` and
chooses; the recommended fallback is `AMBIENT_TEMPERATURE` (300.15 K, 27 degrees C), `temperature().unwrap_or(AMBIENT_TEMPERATURE)`"
in place of "300.15 K", as §23's option table does (Part VIII draft, entry 8). Text only; lands in phase 0. [TEXT-01; SC-28]

### C.2.1 Defaults in one place

Seven rows are added, and the existing rows stay.

| Quantity | Default | Guarantee it serves |
| --- | --- | --- |
| steps in one required evaluation | 2^24 (16 777 216); the next step is `E0106` | §1.2, P3.8 |
| specialisations of one function | 1 024; the next is `E0106` | P3.8 |
| instance depth | 1 024; the next nesting is `E0341` | §8.2, P3.8 |
| iterations of Newton's method in one solve | 500; the run key is none. The next iteration ends the solve with `E0505` at an operating point and `E0508` in a step | §16 step 4, §17.1 |
| minimum time step | 1 fs; the run key is `dt_min` | §17.2 |
| maximum time step | the stop time divided by 100; the run key is `max_step`, read by a transient request | §17.2 |
| budget of transient steps | 2 000 000 attempts; the run key is `max_steps`. A transient that spends it stops and says where it was | §17.2 |

The row "default `ttol` of `cross`" gains its run key (`ttol`). The four rows from "Newton" to "budget" are the numbers the Book
gives as defaults and the code uses, which the table did not list (CD-119); the Book is no longer the only source of them. [CD-119, H16]

### C.2.3 Conformance set, per item what runs

The paragraph "The standard library and the galleries are parsed and resolved by the POM front end, and nothing is executed: no
module is type-checked, elaborated or run (Appendix G.38)" is replaced by:

> The standard library and the galleries are parsed and resolved by the POM front end, type-checked and elaborated; each item
> below says what runs and names the test that holds it. The ledger `per_item.tsv` of `piperine-language`'s `spec_structure`
> target lists one row per item and a guard checks that the test exists. [PROOF-03 AC 4; SC-8, X2, T444]

| Item | Exercises | What runs | Held by |
| --- | --- | --- | --- |
| `transition` (§22.2.11) | `after` in a definition, `at` re-arming, `is_static()` seeding, tie order (§12.1.2) | **Runs**: the stdlib module is hoisted into the buck's switch and the gate driver | `buck_power` of `piperine-parity` (`the_gate_driver_delays_and_interlocks`, `the_power_switch_ramps_its_conductance_in_switching_time`) |
| `zi_nd` (§22.2.12) | `settle` commits, a switch branch selected by the environment, `delay` in small-signal | **Runs** the transient form (`zi_nd::<1, 1>` over a difference equation) and refuses an unpaired pole | `source_stdlib` of `piperine-parity` (`the_zi_family_follows_its_difference_equation`, `an_unpaired_zi_pole_is_refused`) |
| `inertial` (§22.5.8) | `at` re-armed by a carrier, generic results | **Runs**, and refuses a type with no `Default` (`E0187`) | `source_stdlib` (`inertial_delays_and_swallows_short_pulses`, `inertial_at_a_type_without_default_is_refused`) |
| `Tran` on nets of a `Resolve<Driven>` nature (§22.3.7) | relaxation of loops among resolved drives (§8.2.3) | **Runs**: the compiler elaborates and runs it | `source_carriers` of `piperine-parity` (`nets.rs`: `tran_drives_each_side_with_the_others_of_the_other`; `resolved.rs` for the drives) |
| the trace of §15.1 | microstep order: the instants, the applied values, the reactions, in the solve-then-react order of §15.1 and `index.md` §0.5 | **Runs from source** | `trace_15_1::proof03_ac3_trace_15_1_runs_source_records_list` of `piperine-solver`'s `protocol` target (T440) |

The row for `zi_nd` states what the test holds and no more: the small-signal `delay` form is held by the periodic
small-signal row of "analyses the host builds" (C.2), which `GAPS.md` lists as not implemented (G.6, G.37), so it is not a
claim of this table. [PROOF-03, SC-8, X2]

### C.2.4 Where elaboration and a run may differ in the last bit (new)

A result at elaboration must equal the result of the same expression in a run, bit for bit (P3.10). `f64` goes through the
`float_row` path of the other float formats, which calls the platform's routines, the same ones the generated code calls, so on
one machine equality is the expected case. Only `f16` and `f128` are correctly rounded. A known `f64` is never substituted
outside a required evaluation, so a mismatch can touch only const contexts. Three exposures remain, named here:

1. **`powi`**: the specification gives its result within one unit in the last place (H.2 rule 6), and the precision of the
   routine is unspecified, so two builds of the platform library may differ.
2. **A cached device library reused under another `libm`**: the cache of C.2 is keyed by the hash of the generated source, the
   runtime, the ABI and the compiler, not by the system's math library, so a library built under one `libm` and loaded under
   another gives the run the other's last bit, while a const context computed now gives this one's.
3. **The compiler folding a literal argument**: `rustc` may compute `x.sin()` of a literal at compile time with its own routine,
   which can differ from the platform's.

[EVAL-09; CD-72]
