# Conformance scan: contradictions inside the specification

Places where two statements of the specification disagree (`docs/spec/`, `docs/abi/`, and the Book where it exposes one), found by the scan of 2026-12-10. For each, the entry says which side the code follows. Informative text that the code has outrun (Appendix C, Appendix G) is included, since a reader meets it as a contradiction. Nothing here is fixed.

## Index

| # | Contradiction | Recommendation | Owner |
| --- | --- | --- | --- |
| SC-1 | §15.1 still traces the pre-MD-62 order (the located crossing at microstep 2); §0.5 row 11 still says `analog` is solved again after each microstep | (a); reopen X1 until done. | spec-closure (reopen GAPS X1) |
| SC-2 | §3.3.4 and §8.1.17 / H.8 disagree on what starts with `Default` | (a), the code's reading. | spec-closure |
| SC-3 | §19 rule 2 still has the simulator log a loop that does not settle; §8.2.3 stops the run with `E0511` | (a). | spec-closure |
| SC-4 | the `E08xx` table against its own rules and §0.3 | (a). | spec-closure |
| SC-5 | Appendix G entries the Parts no longer agree with | (a); close G.21's second option and G.68 against the sections that decide them. | spec-closure |
| SC-6 | index.md statements the Parts contradict | (a). | spec-closure |
| SC-7 | a `finish` record whose `finish` field is false cannot be written | (a). | spec-closure |
| SC-8 | Appendix C is stale in its status column, one cited name and C.2.3 | (a), with X2. | spec-closure (GAPS X2) + front-end-scaling for the `let` rows |
| SC-9 | a port or signal named `gnd` shadows the reference node; Part II says no declaration can define it, §14 rule 1 says item level | (a): a local `gnd` that is not ground has no honest use. | spec-closure |
| SC-10 | the `struct_field` production of §7 lacks the initial value rule 10 gives | copy the Appendix B production into §7. | spec-closure |
| SC-11 | §8 rule 6 "A module has no `impl`" against §3.1.4 | (a). | spec-closure |
| SC-12 | `multiplicity()` in a param default: `E0321` by §8.5.5, `E0323` by §8.1.21 | (b). | spec-closure |
| SC-13 | a `+>` at the top level of a `digital` block meets two error rows | (a). | spec-closure |
| SC-14 | raw pointers: `E0101` by §1, `E0900` by Appendix B.3.6 | add "(a raw-pointer type is `E0900`, B.3.6)" to the `E0101` row. | spec-closure |
| SC-15 | `Logic::at(k)` out of range: rule says panic, definition gives X | (a) unless a wrong index should be loud; then (b) in both spec and std. | spec-closure |
| SC-16 | `every(t0, 0.0)`: the table promises the §15 error, §13 rule 4 gives one firing | (a). | spec-closure |
| SC-17 | `transition` rule 7 against rule 10 | (a). | spec-closure |
| SC-18 | §14 says every function of its table is declared in `std::core`; two are not | (a). | spec-closure |
| SC-19 | `0b1a` is `E0900` in A.2 rule 5 and `E0902` in A.6; the code and its test say `E0902` | (a), the cheapest consistent one. | spec-closure |
| SC-20 | the A.1 example of `r#out` is refused by `piperine check` | (a). | spec-closure |
| SC-21 | places where two parts of the grammar disagree (the code follows one of them) | amend the productions: add `'..' IDENT` to `args`; drop `generic_args?` after `path` in `struct_expr`, `template`, `callee`; `impl_block` over `type`;... | spec-closure |
| SC-22 | F.5 says both that the step arriving at `t` reads the change and that the first step after `t` does | (a). | spec-closure |
| SC-23 | F.3 traces a `Dram1T1C` behavior that no Part gives; with the spec's text the cell's node floats | (a). | spec-closure |
| SC-24 | D.1 "Failure modes": two equal times do not fail in general | (a), after gal-2. | spec-closure |
| SC-25 | E.1 "a register of any `Repr` type", but the gallery generics cannot take `u8` or `bool` | (b) for `Dff` (it already has `reset: T`), (a) for the others. | spec-closure |
| SC-26 | `PartialOrd` "derived, or written": §1.3.10/§1.5.5 allow a written impl, H.10 rule 5 and the binary order only a derived one | (a), the cheapest consistent one (it is what runs). | spec-closure |
| SC-27 | `let a: u8 = 300;` is `E0909` by §1 rule 7 and the binary; the `E0909` row of A.6 does not cover it | (a). | spec-closure |
| SC-28 | the default temperature: "27 by default" / "300.15 K" against "`None` when the run sets none" | (a). | spec-closure |
| SC-29 | `Analysis` has four variants (§11.1.1, §22.8.1, Book) or five (§16.3) | §16.3: "`Analysis` has four variants (§11.1); the equilibrium solve is `is_static()`". | spec-closure |
| SC-30 | `simparam`: "this specification names no session parameter" against `multiplicity` | §14.4.6: "names one, `multiplicity` (§8.5.2)"; fix the §22.2.3 citation. | spec-closure |
| SC-31 | a device type without reactions: `react` "answers FAULT" (ABI §2.3) or "continues" (Annex E) | §2.3: "at code the solver never calls". | spec-closure (ABI text) |

Divergences that carry a contradiction as well (full entry in `divergences.md`):

- CD-27: an inherent `impl` is accepted in a crate that does not declare the type, and on the built-in types
- CD-32: `= value` on an `in` port: §8.1.7 forbids it, §23.1 rule 9 uses it, the code accepts it on every `in` port and ignores it below the top
- CD-64: `ddx`, `ac_stim` and `bound_step` are refused in a body `let`, a value input and a `fn`; the spec says three things
- CD-70: `zi_nd` with an empty `den` (the spec's own example) is refused, twice over
- CD-71: const generics are not inferred from the arrays of the param block
- CD-76: the range `..` is refused, and `Range<T>` has no `T` for it
- CD-87: `E0311` is raised for a value input only

## Entries

### SC-1: §15.1 still traces the pre-MD-62 order (the located crossing at microstep 2); §0.5 row 11 still says `analog` is solved again after each microstep

- **Finding**: `p5-8`, also reported as `bk1-2` (the spec's own §15.1 trace fires the located crossing at (10 ns, 2), against the §15 event table ((t, 0)))
- **Owner of the fix**: spec-closure (reopen GAPS X1)
- **Class**: SC
- **Spec**: §15 event table (`part_v_execution.md:115`): "`cross(e)`, located at `t` | `(t, 0)`, after the solve of step 1"; §17.3 rule 4 (`:737-738`). Against §15.1 (`:220-223`): `clk.rise()` at `(10 ns, 0)`, "the crossing" at `(10 ns, 2)`, `above_th` applied at `(10 ns, 3)`, "At `(10 ns, 3)` nothing is pending at microstep 4" (`:227-228`); and `q.changed()` at `(10 ns, 1)` though `q <- d` commits the value `q` already holds. Also `docs/spec/index.md:204` (§0.5 row 11): "`analog` is solved before the first, and again after each one that changes what it reads", against §15 step 3.4 (`:99-101`): "A change made at `t` is not read by a solve at `t`".
- **Code**: follows the event table: `Protocol::attempt_step` fires the crossings at `(t_c, 0)` before the instant runs (`protocol/transient.rs:568-573`).
- **Evidence**: `crates/piperine-digital-solver/tests/engine/instant.rs:113-168` (`the_traced_instant_of_section_15_1`) asserts `Fire cross` at microstep 0 beside `ff.rise`, `above` and `d` changing at microstep 1, no `q` change, and `out.microsteps == 2`.
- **Severity**: wording only (the outcome, `q` takes the old `d`, is the same).
- **Confidence**: high.
- **Known overlap**: GAPS X1 is recorded as closed by `fix/idtmod-wrap`; these two places were missed.
- **Options**: (a) rewrite the §15.1 table to two microsteps (crossing and `clk.rise()` both at `(10 ns, 0)`, `q` unchanged, `above_th` and `d` at `(10 ns, 1)`) and §0.5 row 11 to "solved once before the first; a change is read by the next step (an operating point solves again)"; (b) leave.
- **Recommendation**: (a); reopen X1 until done.

### SC-2: §3.3.4 and §8.1.17 / H.8 disagree on what starts with `Default`

- **Finding**: `p1b-14`, also reported as `gal-8` (section 3.3.4 and section 8.1.17 disagree on a param with no default)
- **Owner of the fix**: spec-closure
- **Class**: SC
- **Spec**: (1) §3.3.4 `:1257`: "A carrier, a drive and a param start with a value ... or `Default::default()` of the type", and the `E0187` row "a carrier, a drive or a param with no initial value whose type does not implement `Default`"; against §8.1.17 (`part_iii_structure.md:181`): "A param with no default and a type other than `Option<T>` is required" (`E0319`). (2) §3.3.4: "a tuple, an array or a struct whose parts all implement `Default`, implement it"; against H.8 rule 4 (`appendix_h_library.md:225`): a struct has it only by `#[derive(Default)]`.
- **Code**: follows §8.1.17 and H.8. `e02.msl`: params `p2: (Option<u8>, Option<u8>)`, `p3: S` (all-`Option` struct), `p4: [Option<u8>; 2]` with no default -> `E0319 Top leaves the required param p2 unbound` (x3), `p1: Option<f64>` is fine; `e03.msl`: `p1: f64;` -> `E0319`, never `E0187`. `e07.msl`: `#[derive(Repr)] struct R { a: Option<u8> }  signal r: Bit<R>;` -> `E0187 r has no initial value and its type struct R does not implement Default`.
- **Severity**: wording (two places to align); a param of type `Logic<N>` or a tuple of `Option`s is the observable case.
- **Confidence**: medium.
- **Known overlap**: none found.
- **Options**: (a) §3.3.4 drops "and a param" and says "a struct that derives it"; (b) §8.1.17 becomes "a type that does not implement `Default`".
- **Recommendation**: (a), the code's reading.

### SC-3: §19 rule 2 still has the simulator log a loop that does not settle; §8.2.3 stops the run with `E0511`

- **Finding**: `p6-6`
- **Owner of the fix**: spec-closure
- **Class**: SC
- **Spec**: §19 rule 2 (`part_vi_io.md:66-68`) "The simulator's own records go to the `log` stream ... Those records are: a loop that does not settle (§8.2.3) and a host `force`", repeated by §22.6.1 rule 5; against §8.2.3 step 4 (`part_iii_structure.md:404`) "the run stops with `E0511`" and G.72's table ("a loop of resolved drives that does not settle is not an error" removed, `E0511`).
- **Code**: follows §8.2.3 (`E0511`, a run error); no simulator-written `log` record exists (the `force` one is H19).
- **Evidence**: the three spec places quoted.
- **Severity**: wording only. **Confidence**: high. **Known overlap**: none found.
- **Options**: (a) drop the loop from rule 2 (the only simulator record left is `force`); (b) say the record is written before the run stops.
- **Recommendation**: (a).

### SC-4: the `E08xx` table against its own rules and §0.3

- **Finding**: `p6-7`
- **Owner of the fix**: spec-closure
- **Class**: SC
- **Spec** (four places):
  1. `where` on a `set`: §23.1 rule 6 and the `E0802` row, and Part III's table (`part_iii_structure.md:231`), say `E0802`; the composite-leaf Resolution (`part_viii_host.md:131`) says "a false one is `E0317`" (Part III's elaboration code). §0.2: "a condition has one code".
  2. Part VIII header: "This part owns `E08xx`. Their phase is *host*"; the `E0811` row says phase elaboration.
  3. `E0802` row: "A `set` gives a value of the wrong type"; rule 13 uses `E0802` for a host *drive* of a port that holds no `Logic<N>`.
  4. §0.3 clause 3 and the Part VIII header: a host-phase condition refuses one operation "and the analysis continues"; `E0810` "A run starts ..." refuses the run itself, and rule 9's `E0187` (Part I, phase elaboration) is raised when the analysis is asked, depending on what the host drove.
- **Code**: follows each text as written: a scalar `set` failing `where` is `E0802` (`probes/p6/m1.msl --param Bench.r1.r=-3`), a composite leaf is `E0317` (`h5.msl --param Top.p.x=5`), `E0811` is an elaboration diagnostic with a span (`h4.msl`), a drive of a wrong type is `E0802` (`session/host.rs` `drive`).
- **Severity**: wording only. **Confidence**: high (1, 2), medium (3, 4). **Known overlap**: none found.
- **Options**: (a) one code for a `where` refused at a host `set` (`E0802`), `E0317` kept for elaboration; say "`E0811` is of phase elaboration" in the header; widen the `E0802` row to "a `set` or a drive"; (b) keep the codes and state the exceptions.
- **Recommendation**: (a).

### SC-5: Appendix G entries the Parts no longer agree with

- **Finding**: `p6-8`
- **Owner of the fix**: spec-closure
- **Class**: SC
- **Spec** (each pair read in this revision):
  1. G.39 (`appendix_g_scope.md:299`) "58 mixed-signal constructs" against B.1 (`appendix_b_grammar.md:11`) "**60**" (row 59 `alias`, row 60 `convolve`).
  2. G.21 is **Open** with the option "a core `convolve(x, h, tmax)`: one more core primitive; changes the count of Appendix B.1"; §14.14 and B.1 row 60 already define `convolve` as a core module.
  3. Closed S4: the namespaces of `std` are nine; §22's table (`part_vii_stdlib.md:18-36`) has sixteen (`logic`, `traits`, `core`, `sequences`, `option`, `numbers`, `spice` added).
  4. Closed S2: "every item the language can express has a body; the five ... stay `extern \"intrinsic\"`" against §0.11 S4, S5, S11 and §22.6 to §22.12 (`emit`, `finish`, `check`, `include_str`, the 75 methods, the core functions and modules are intrinsic). G.72 says `logic` and `matches_bits` "are library source (`std/logic.msl`)"; S2 and §22.1 (`part_vii_stdlib.md:497`) have them intrinsic (`std/values.msl:14,16`).
  5. G.23: "a third built-in `!` form (Appendix A.1)" against A.1 rule 4 "no `!` form" (§0.11 S1, S3).
  6. D3 cites "A.1 rule 7" and D15 "A.1 rule 6": A.1 has rules 1-6 and 8; raw identifiers are rule 5 (A.7 cites it so), the core names rule 8.
  7. G.68 is **Open** because "the POM has no type checking"; §14.4 gives `analysis(a)` an `Analysis` parameter and the checker refuses `analysis(Tran)` (probe `g68.msl`: `P0001: `analysis` of something other than a variant of `Analysis` is not supported yet`, form `AnalysisOfSomethingOtherThanAnAnalysisVariant`). The code refuses a form the spec forbids under the code of "not supported yet".
  8. G.64 and G.69 name "G.46" as a standing exception to §0.1.1; G.46 is closed with G.72. The Summary rows "G.45-G.48 Flagged" and "G.49-G.63 Resolved provisionally" include the closed G.45, G.46, G.55, G.57 and the superseded G.54; "G.40-G.44, D1-D17 (one table)" omits P1-P6, S1-S5, V1-V7 of that table. G.33 asks "whether `Static` is true", a name §0.11 S7 removed.
  9. Implementation statements: G.6 lists switch branches, value inputs and results, resolved natures and the model of unknowns as not provided; G.72 says the `Resolve` trait waits for `resolved-nets` (GAPS L21); G.38 says nothing is type-checked or run. GAPS §1 and its L21 to L25 say they run.
  10. Retired codes: G.71 and G.72 name six; the Parts also retire `E0456` (`part_iv_behavior.md:914`) and `E0701` (`part_vii_stdlib.md:481`), which Appendix G does not record.
- **Severity**: wording only. **Confidence**: high (1-6, 8, 10), medium (7, 9).
- **Known overlap**: GAPS X2 covers the G.38 sentence of item 9 only.
- **Options**: (a) one editing pass over Appendix G; (b) leave it and add a note that G is historical.
- **Recommendation**: (a); close G.21's second option and G.68 against the sections that decide them.

### SC-6: index.md statements the Parts contradict

- **Finding**: `p6-9`
- **Owner of the fix**: spec-closure
- **Class**: SC
- **Spec**:
  1. §0.2 (`index.md:34`) "Appendices are lettered A-H" against §0.8, which lists Appendix I (normative).
  2. §0.2 (`index.md:84`) "a gap in a sequence is a retired code": the tables number by decade (190 codes; `E0607`-`E0609`, `E0102`...`E0179` and so on were never codes), while Appendix G names six retired codes and the Parts two more.
  3. §0.2 "owned by the part that states the rule. Another part's table lists that condition as a row keyed by the owning section": `E0511` has its code-keyed row in Part III (`part_iii_structure.md:448`) and the section-keyed row in Part V (`part_v_execution.md:209`), the reverse of its prefix.
  4. §0.9 rows with no defining occurrence in the section cited: "implicit param" (§8.5.1 says "An instance has no implicit params"; G.54 superseded), "effective multiplicity" (§8.5.3 does not define it; used in §22.13 rule 11), "convolution, kernel, second integral" (§14.14 has no bold term), "uncertainty, absence, `Logic`, `Option`, initial value" (§3.3 has rule headings only). Bold terms with no row: "host source", "absent" (§23.1), "origin" (§21 rule 11).
  5. §0.5 row 6 covers "`m`, `dtemp`" under module; §8.5.1 makes them ordinary names.
  6. §0.10 row 28 and §1.5.10: lookup is "the type's own `impl`s, then Appendix H, then the traits"; §0.11 S4 says the Appendix H methods are inherent `impl`s of `std` "found by the ordinary method lookup".
- **Severity**: wording only. **Confidence**: high (1, 3, 4, 5), medium (2, 6). **Known overlap**: none found.
- **Options**: (a) edit §0.2, §0.5, §0.9, §0.10; (b) none.
- **Recommendation**: (a).

### SC-7: a `finish` record whose `finish` field is false cannot be written

- **Finding**: `p6-10`
- **Owner of the fix**: spec-closure
- **Class**: SC
- **Spec**: §19 Resolution (`part_vi_io.md:95`) "A `finish` record ends the analysis when its `finish` field is true; otherwise it is recorded and the analysis goes on. The same holds for `fatal()`" against §19 rule 15 and §22.6.2 rule 3 ("`finish` writes the field `finish: true`") and rule 14 (an `emit` to `sim` is `E0603`).
- **Code**: `finish(failed, msg)` has no such parameter (`std/io.msl:15`); the host test `a_false_finish_field_does_not_end_the_run` builds the record by hand and says so.
- **Severity**: wording only. **Confidence**: high. **Known overlap**: none found.
- **Options**: (a) delete the Resolution; (b) give `finish` a parameter.
- **Recommendation**: (a).

### SC-8: Appendix C is stale in its status column, one cited name and C.2.3

- **Finding**: `p5-10`
- **Owner of the fix**: spec-closure (GAPS X2) + front-end-scaling for the `let` rows
- **Class**: SC (informative text against the code and against G.38 / GAPS)
- **Spec / Code**:
  - C.1.2 status "gap (G.6)" on rows that run today: a `Resolve` nature (`appendix_c_implementation.md:33`; runs, `piperine-parity/tests/source_carriers/resolved.rs`), switch branch (`:41`; `source_behavior/switch.rs`), `limit` with a user `f` (`:43`; the twins' `Diode` passes a closure), "`at`, `cross` ... landing is a gap" (`:46`; `device_locate`, `protocol_crossings.rs:146`), "event times as integer ticks ... gap" (`:47`; `DigitalTick(i64)`). The `let` rows (`:22`, `:38`) are `front-end-scaling`'s, not counted.
  - C.2 restart row (`:78`) cites `Stage::jump`; no such item exists. The code has `JumpPosition::Reads` and `TrBdf2::jump_coefficients` (`crates/piperine-analog-solver/src/device/ddt.rs:49`, `math/integration.rs:117`). Every other cited name exists (`Protocol::transient`, `AnalogSide::attempt`/`deliver`, `TransientSolver::assess_step`, `run_whole_instant`, `Restart::Integrator`/`IntegratorSmall`, `StepKind::ReadsJump`, `TimePointRule::Declared`, `NoDamping`, `NodeDamping`, `NewtonStrategy`, `jump_lte`, `device_deliver`, `TrBdf2::stage_coefficients`, `sets_just_applied`, `History::current_back`, `HOST_RESTART_FRACTION`, `propose_time_step`, `floor_accepts`).
  - C.2.2 item 4 and C.2 say `E0508` at the floor; fine. C.1 speaks of "AIR v2"; the code's name is the IR (`piperine-ir`).
  - C.2.3 (`:121`): "nothing is executed: no module is type-checked, elaborated or run (Appendix G.38)" while G.38 is Closed and the same table marks `Tran` as running. Today `transition` (`tests/book/solver.rs`), `zi_nd` (`source_values/aggregates.rs:656`), `inertial` (`source_stdlib/standard_library_generic.rs`) and `Tran` (`source_carriers/nets.rs`) run from source; the §15.1 trace is held at the engine only (`instant.rs:113`).
- **Evidence**: greps and the tests named above; every C.2.1 default was compared with the code and matches (see the tsv).
- **Severity**: wording only.
- **Confidence**: high for the names and defaults; medium for "runs" of `zi_nd`/`inertial` (tests found by name, not run here).
- **Known overlap**: GAPS X2 (C.2.3; its own text, "`zi_nd`, `inertial` and `Tran` are refused", is stale too); G.6.
- **Options**: (a) one pass over C.1.2's status column, the `Stage::jump` name and C.2.3, and the G.6 table; (b) leave to `spec-closure`.
- **Recommendation**: (a), with X2.

### SC-9: a port or signal named `gnd` shadows the reference node; Part II says no declaration can define it, §14 rule 1 says item level

- **Finding**: `p2-4`
- **Owner of the fix**: spec-closure
- **Class**: SC (and AF under the Part II wording)
- **Spec**: §6 Resolution (`part_ii_carriers.md:438`): "`gnd`, `Nature` and `str` are core names: the language provides
  them and no declaration in the language can define them (`E0457`, §14 rule 1)". §14 rule 1
  (`part_iv_behavior.md:775`): "a model MUST NOT redefine them at item level (`E0457`)".
- **Code**: `crates/piperine-language/src/pom/resolve/scopes.rs:98-109` raises `E0457` for namespace items only; module
  members are not looked at.
- **Evidence** (`g2.msl`):
  ```
  module Inner(gnd: Electrical, a: Electrical) {}
  analog for Inner { i(a, gnd) +> v(a, gnd) - 1.0; }
  module Top() { signal e: Electrical; signal f: Electrical; let r = Inner(f, e); }
  analog for Top { i(f) +> v(f) - 5.0; }
  ```
  `ok`; op gives `Top.e 6.000000e0`, `Top.f 5.000000e0`: inside `Inner`, `gnd` is the port. `g1.msl`
  (`signal gnd: Electrical;` in `Top`) is accepted and prints a floating node `Top.gnd 5.000000e0`; `k13.msl` likewise.
- **Severity**: wording, with a trap (`v(a, gnd)` no longer equals `v(a)`). **Confidence**: medium.
- **Known overlap**: index.md S16 (kept `E0457` for the three names); none for members.
- **Options**: (a) `E0457` for any declaration named `gnd` (port, signal, `let`, param); (b) reword Part II to "no item".
- **Recommendation**: (a): a local `gnd` that is not ground has no honest use.

### SC-10: the `struct_field` production of §7 lacks the initial value rule 10 gives

- **Finding**: `p2-12`
- **Owner of the fix**: spec-closure
- **Class**: SC (wording)
- **Spec**: `part_ii_carriers.md:526`: `struct_field ::= attrs 'pub'? dir? IDENT ':' ( type | sigtype )`; §7 rule 10
  allows `out valid: Bit = false`; `appendix_b_grammar.md:192` has `( '=' expr )?`.
- **Severity**: wording only. **Confidence**: high. **Known overlap**: none.
- **Recommendation**: copy the Appendix B production into §7.

### SC-11: §8 rule 6 "A module has no `impl`" against §3.1.4

- **Finding**: `p3-14`
- **Owner of the fix**: spec-closure
- **Class**: SC. **Confidence**: high.
- **Spec**: §8 rule 6 (part_iii_structure.md:62) against §3.1.4 "A module type takes `impl Tr for M { … }` and
  an inherent `impl M { … }`" (part_i_values.md:1071) and §8.4.5 "`impl Mosfet for`".
- **Code**: follows §3.1.4. **Evidence**: `c05.msl` `module G(p: Electrical) { } impl G { fn f() -> f64 { 1.0 } }`: `ok`.
- **Severity**: wording only. **Known overlap**: none found.
- **Options**: (a) reword rule 6 ("a module's blocks are not an `impl`; what they share is a named expression");
  (b) none. **Recommendation**: (a).

### SC-12: `multiplicity()` in a param default: `E0321` by §8.5.5, `E0323` by §8.1.21

- **Finding**: `p3-15`
- **Owner of the fix**: spec-closure
- **Class**: SC. **Confidence**: medium.
- **Spec**: §8.5.5 "`multiplicity()` there is `E0321`" (line 739) against §8.1.21 "The environment functions of
  §14.4 MUST NOT appear in a const context" (`E0323`), with §8.5.2 defining `multiplicity()` as
  `simparam("multiplicity")`.
- **Code/Evidence**: `b05b.msl` `t: f64 = multiplicity().unwrap_or(1.0);`: `E0321 ... it reads a call that is
  not a function` (elaborate); `b05f.msl` `t: f64 = simparam("gmin").unwrap_or(1.0);`: `E0323 simparam is an
  environment function` (typeck). The code does what each sentence says; the message of the first is wrong
  (`multiplicity` is a function).
- **Severity**: wording only. **Known overlap**: none found.
- **Options**: (a) §8.5.5 says `E0323` and typeck sees through a function that reads the environment; (b) keep
  and fix the message. **Recommendation**: (b).

### SC-13: a `+>` at the top level of a `digital` block meets two error rows

- **Finding**: `p4-9`
- **Owner of the fix**: spec-closure
- **Class**: SC (wording)
- **Spec**: E0404 row (:95): "`+>` in `digital` or a reaction"; E0434 row (:462): "a statement outside a reaction in
  a `digital` block (§12 rule 2)".
- **Code**: `crates/piperine-language/src/msl/parser/msl.rs:499` reports `E0434` for any bare statement of a
  `digital` block; `E0404` for `+>` inside a reaction.
- **Evidence**: probe `a8`, line `digital for M { i(a) +> 1.0; on init() { i(a) +> 1.0; ... } let k = 1; }`:
  the first `+>` is `E0434 a statement outside a reaction in a `digital` block`, the one in the reaction is `E0404`.
- **Severity**: wording only.
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) E0404 row: "`+>` in a reaction" (a bare statement of `digital` is `E0434`).
- **Recommendation**: (a).

### SC-14: raw pointers: `E0101` by §1, `E0900` by Appendix B.3.6

- **Finding**: `p1a-16`
- **Owner of the fix**: spec-closure
- **Class**: SC
- **Spec**: §1 rule 2 leaves out "references and pointers of every kind" and the `E0101` row says "a
  reference or a pointer in a type" (`part_i_values.md:41-42, 140`); Appendix B.3.6 row "raw-pointer types
  (`*const T`, `*mut T`) | `E0900`" (`appendix_b_grammar.md:338`).
- **Code**: follows B.3.6 (`msl/parser/tokens.rs:51`). `[g18]` `fn f(a: *const u8)` -> `E0900 raw-pointer
  types are not part of the language`.
- **Severity**: wording only. **Confidence**: medium (the `E0101` row's list in parentheses has no `*const`).
- **Recommendation**: add "(a raw-pointer type is `E0900`, B.3.6)" to the `E0101` row.

### SC-15: `Logic::at(k)` out of range: rule says panic, definition gives X

- **Finding**: `s1-7`
- **Owner of the fix**: spec-closure
- **Class**: SC
- **Spec**: §22.1.1 rule 3 "An out-of-range `k` is a panic (§1 rule 11)" (part_vii_stdlib.md:259) against the definition `let b = (self.binary >> k) & 1; ..` (lines 232-246) with part_i_values.md:574 "a shift by the width or more gives the mathematical result"; §22 rule 4 makes the definition normative.
- **Code**: `std/logic.msl:51-66`, the definition.
- **Evidence**: `e8.msl`: `signal l4: Bit<Logic<4>>;` and `let a = l4.at(7); emit("at", ok: a == LogicState::X);`, `piperine run e8.msl --analysis op`: `@0.000000e0 Bench at ok=true`, no panic.
- **Severity**: wording only (or a silent X for a wrong index, if the rule is the intent).
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) drop the sentence from rule 3 ("an out-of-range `k` gives X"); (b) add a check to the definition (`if k >= N { panic }`; needs a panic form in MSL).
- **Recommendation**: (a) unless a wrong index should be loud; then (b) in both spec and std.

### SC-16: `every(t0, 0.0)`: the table promises the §15 error, §13 rule 4 gives one firing

- **Finding**: `s1-8`
- **Owner of the fix**: spec-closure
- **Class**: SC
- **Spec**: §22.1.7 table "`period == 0`: re-arms at the current time each microstep; the instant never goes quiet, which is the error of §15" (part_vii_stdlib.md:610) and rule 2 "Each firing commits `k`, which re-arms the `at`" against §13 rule 4 "`at` fires once for each value of its argument ... re-armed when the carriers and params in the argument change its value" (part_iv_behavior.md:601-604): with `period == 0` the value does not change.
- **Code**: follows §13.
- **Evidence**: `p0.msl`: `module Bench() { signal n: Bit<u8> = 0; } digital for Bench { on every(1u, 0.0) { n <- n + 1; } }`, `piperine run p0.msl --analysis transient --stop 3e-6`: ends clean with `Bench.n 1`, `Bench.every$0.k 1`.
- **Severity**: wording only.
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) change the table row to "fires once at `t0`" (as `period < 0`); (b) make a re-arm follow any commit of a carrier the argument reads (then the row holds, and a design error becomes loud).
- **Recommendation**: (a).

### SC-17: `transition` rule 7 against rule 10

- **Finding**: `s1-9`
- **Owner of the fix**: spec-closure
- **Class**: SC
- **Spec**: §22.2.11 rule 7 "`xd` starts at `0.0`, so the first value of `x` arrives `td` later, with a ramp from `0.0`" against rule 10 "In an equilibrium solve the result is the input. The first edge leaves from there with no ramp" (part_vii_stdlib.md:1161, 1164). The definition seeds `y0`, `y1` with `x` under `is_static()`, so when `xd` first changes the target equals the output and `dt` is 0.
- **Code**: `std/analog.msl:256-287`, the definition.
- **Evidence**: `tr.msl`: `signal lvl: Bit<f64> = 3.0; analog for Bench { v(o6) +> transition(lvl, 1u, 1u, 2u); }` with `lvl <- 5.0` at 4 us and `lvl <- 1.0` at 5.5 us; `piperine run tr.msl --analysis transient --stop 10e-6 --print-step 0.5e-6 --print Bench.o6`: 3.0 from 0 through 5 us (no ramp from 0.0 at `td`), 4.0 at 5.5 us, 5.0 at 6 us, then down over 2 us to 1.0 at 8.5 us.
- **Severity**: wording only.
- **Confidence**: medium (rule 7 may be meant as a statement about `xd` alone).
- **Known overlap**: none found.
- **Options**: (a) reword rule 7: "`xd` starts at `0.0` and takes the first value of `x` `td` later; the output is already there (rule 10), so no ramp starts"; (b) leave.
- **Recommendation**: (a).

### SC-18: §14 says every function of its table is declared in `std::core`; two are not

- **Finding**: `s2-15`
- **Owner of the fix**: spec-closure
- **Class**: SC
- **Spec**: `part_iv_behavior.md:764`: "Each `fn` and each module of the table is declared in `std::core`"; the table holds `emit(…)` (row 14.11, "`std` function") and `include_str(…)`. §22.9.2 declares `emit` in the records namespace and §22.6.4 declares `include_str` with the file functions; `crates/piperine-language/std/records.msl` and `io.msl` hold them, and the list that follows in §14 does not name either.
- **Severity**: wording only. **Confidence**: high. **Known overlap**: none found.
- **Options**: (a) "Each `fn` and each module of the table but `emit` and `include_str` (§22.9, §22.6.4) ...". **Recommendation**: (a).

### SC-19: `0b1a` is `E0900` in A.2 rule 5 and `E0902` in A.6; the code and its test say `E0902`

- **Finding**: `ab-6`
- **Owner of the fix**: spec-closure

**Class**: SC
**Spec**: A.2 rule 5 "in `0b1a` it is an unknown suffix (`E0900`)" (`appendix_a_lexical.md:149-150`)
against A.6 `E0902` "a malformed SI literal: a suffix ... on a non-decimal literal"
(`appendix_a_lexical.md:229`).
**Code**: `msl/lexer.rs:1039-1040`: a non-decimal literal followed by an SI letter is `E0902`.
**Evidence**: `l1/bin_a.msl` (`fn f() -> f64 { 0b1a }`): `E0902 malformed SI literal `0b1a`: a
non-decimal literal takes no SI suffix`. The test `tests/msl/lexer.rs:111-118`
(`malformed_si_literal_reports_e0902`) pins `"0b1a"` and `"0x10m"` as `E0902`.
**Severity**: wrong diagnostic under one of the two readings. **Confidence**: high.
**Known overlap**: none found.
**Options**: (a) amend rule 5 to `E0902`; (b) make `0b1a` `E0900` and keep `E0902` for nothing
non-decimal (then the A.6 clause is dead).
**Recommendation**: (a), the cheapest consistent one.

### SC-20: the A.1 example of `r#out` is refused by `piperine check`

- **Finding**: `ab-12`
- **Owner of the fix**: spec-closure

**Class**: SC
**Spec**: A.1 fence (`appendix_a_lexical.md:84-90`, class `rust`): `nature Bit { value: bool }
module Gate() { signal r#out: Bit; let y = r#out; }` against section 3.3.4 "`bool`, `UInt<N>`,
`Int<N>`, `Float<N>` and `str` do not implement `Default`" and its `E0187`
(`part_i_values.md:1257-1268`).
**Evidence**: `ok.msl` (the fence plus one `fn`): `E0187 `out` has no initial value and its type `bool`
does not implement `Default`: a carrier has a value from (0, 0) on (§3.3.4)`. The corpus test
`tests/msl/corpus.rs:24` (`every_valid_spec_block_parses_clean`) only parses the fence.
**Severity**: wording only (the example). **Confidence**: high.
**Known overlap**: none found.
**Options**: (a) write `signal r#out: Bit = false;` in the fence. **Recommendation**: (a).

### SC-21: places where two parts of the grammar disagree (the code follows one of them)

- **Finding**: `ab-13`
- **Owner of the fix**: spec-closure

**Class**: SC (six small ones)
- (a) `argument ::= expr | IDENT ':' expr | '..' IDENT` (B.3.2) against `args ::= '(' ( expr ',' )* (
  IDENT ':' expr ',' )* ')'` (B.3.7), which has no `..IDENT`. Also `..x + 1` is a `range_expr`, so
  `g(..x + 1)` has a derivation, and the code reads `..x` as the forward first:
  `g2/dv_arg_range_to.msl` is `E0900` (`parser/expression.rs:365-376`).
- (b) `struct_expr`, `template` and `callee` are `path generic_args?`, which derives `S<u8> { a: 1 }`
  and `R<u8>(a, b)`; reading rule 2 says an expression path takes its arguments after `::`. Code:
  `E0900` for both (`g7/struct_generic_noturbo.msl`, `g7/instance_generic_noturbo.msl`), the `::<u8>`
  forms parse.
- (c) `impl_block ::= 'impl' generics? path generic_args? ( 'for' path generic_args? )?` against
  section 3.1.9 "`impl Trait for Type` is accepted for a value type": `impl A for (u8, u8) { }` and
  `impl A for [u8; 2] { }` pass (`g3/impl_tuple_type.msl`, `g3/impl_array_type.msl`).
- (d) `module_item ::= ... 'let' pat '=' expr ';'` against `stmt ::= 'let' pat1`: `module M() { let 1
  | 2 = 1; }` is `E0900` (`g4/mod_item_let_orpat.msl`): the code parses `pat1` in both.
- (e) B.3 has no start production: nothing says a file is `item*` with leading inner doc comments
  (A.9 rule 5 gives them a meaning "at the top of a file"). Code: inner docs at the top only, `E0900`
  elsewhere (`l2/inner_doc_mid.msl`, `g6/doc_inner_in_mod.msl`).
- (f) A.1 Resolution: a reserved word "(`unsafe`, `async`, `await`, `dyn`, ...) ... where no
  production accepts it is a parse error (`E0903`)" against section 1 `E0101` "`unsafe`, `async`,
  `dyn`". Code: `E0101` for all four, `await` included (`v/v_await.msl`, `l3/kw_dyn.msl`,
  `l3/kw_unsafe_block.msl`, `l3/kw_path.msl`); `await` is in neither `E0101` list.
**Severity**: wording only. **Confidence**: high for (a)-(d), (f); (e) is an omission.
**Known overlap**: none found.
**Recommendation**: amend the productions: add `'..' IDENT` to `args`; drop `generic_args?` after
`path` in `struct_expr`, `template`, `callee`; `impl_block` over `type`; `pat1` in `module_item`; add
`file ::= INNER_DOC* item*`; name `await` in the `E0101` row and narrow the A.1 Resolution.

### SC-22: F.5 says both that the step arriving at `t` reads the change and that the first step after `t` does

- **Finding**: `gal-4`
- **Owner of the fix**: spec-closure
- **Class**: SC
- **Spec**: `appendix_f_gallery_mixed.md:553`: "At that instant the step that arrives at `t` reads `close` (section 15.2). It is a TR-BDF2 step ... nothing moved before `t`" and `:568`: "No solve of its own | ... the step to `t` is the solve that reads it (section 15.2)". Against F.5's own rows `:551` ("The commit applies after the step to `t` is solved; the first step after `t` reads `close`") and `:569` ("The step to `t` is an ordinary step ...; the step after it reads the change"), and against section 15.2, `part_v_execution.md:244-250`: "The step that arrives at `t` solves on the left value ... and reads no change ... The first step after `t` reads all of them."
- **Code**: follows section 15.2.
- **Evidence**: `run b_F5.msl --analysis transient --stop 2e-9 --print-step 0.125e-9 --print sc.a --print sc.b --print close`: the row at `1.000000e-9` is `1.000000e0 0.000000e0 true`; the next row is `2.500000e-1 2.500000e-1`.
- **Severity**: wording only (informative appendix), but section 15.2 rule 2 points at F.5 as its example.
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) rewrite the paragraph at :553 and the row at :568 as "the first step after `t`", with the stage equations stated for that step (from the charges at `t`); (b) leave.
- **Recommendation**: (a).

### SC-23: F.3 traces a `Dram1T1C` behavior that no Part gives; with the spec's text the cell's node floats

- **Finding**: `gal-5`
- **Owner of the fix**: spec-closure
- **Class**: SC (a gallery trace with no model text behind it)
- **Spec**: `appendix_f_gallery_mixed.md:325-337` ("the access branch has `g = 0`", "Each `sn` is held at 0 V, and its leak agrees", "`Dc` | Solvable: every node has a resistive path (`rleak`, `roff`)") against section 8.4, `part_iii_structure.md:689-694`, which declares `Dram1T1C` (params `cs`, `ron`, `rleak`, node `sn`) and gives no `analog` block anywhere in `docs/spec/` (grep `for Dram1T1C`: no hit).
- **Code**: n/a; the fixture `crates/piperine-language/tests/fixtures/gallery/Dram1T1C.msl` is the declaration only.
- **Evidence**: `b_F3.msl` before any added body, `run --analysis op`: `error: the op analysis failed: Newton: E0503: the Jacobian is singular (SymbolicSingular { index: 4 }): node of Top.d.bank.cells[0][0].sn`. With the body the walkthrough implies appended (`i(c.bl, sn) +> if c.wl { v(c.bl, sn) / ron } else { 0.0 }; i(sn) +> ddt(cs * v(sn)) + v(sn) / rleak;`) the op solves and the transient gives the gallery's numbers: `bl` 0.5 -> 0.3846 V (= 0.5 - 0.5*30/130), time constant about 0.116 ns, `q[0]` false.
- **Severity**: wording only / missing model text.
- **Confidence**: high that the spec has no body; medium that the body I wrote is the one intended.
- **Known overlap**: none found.
- **Options**: (a) add the `analog for Dram1T1C` block to section 8.4 (or to F.3) and to the fixture; (b) say in F.3 that the body is assumed and state it.
- **Recommendation**: (a).

### SC-24: D.1 "Failure modes": two equal times do not fail in general

- **Finding**: `gal-6`
- **Owner of the fix**: spec-closure
- **Class**: SC (the gallery's claim against the Parts it cites)
- **Spec**: `appendix_d_gallery_analog.md:79`: "Two equal times make `t1 - t0` zero. The resulting non-finite value fails the solve (section 17.1)."
- **Code**: n/a.
- **Evidence**: by the Parts, equal times at corners `k` and `k + 1` with `k >= 1` fire two `at` reactions in one microstep; the later in source order wins (section 12.1.2), `seg` goes from `k - 1` to `k + 1`, and the zero-length segment is never evaluated: `run b_D1.msl --analysis transient --stop 4e-9 --print-step 1e-9 --param 's.points[2].0=1e-9'` runs (1.0 at 1 ns, then 0.5). Only the first pair can reach `0/0` (segment 0 at `now() == t0 == t1`), and today even that does not fail because of gal-2. With both first times at 0 the op gives `o = 1.0` (`--param 's.points[1].0=0.0'`).
- **Severity**: wording only.
- **Confidence**: medium (my reading of section 12.1.2 for generated reactions; the probe agrees).
- **Known overlap**: none.
- **Options**: (a) reword: "the first two times equal give `0/0` at that time, which fails the solve; a later equal pair skips a segment"; (b) add `where` text or a `require` to the model.
- **Recommendation**: (a), after gal-2.

### SC-25: E.1 "a register of any `Repr` type", but the gallery generics cannot take `u8` or `bool`

- **Finding**: `gal-7`
- **Owner of the fix**: spec-closure
- **Class**: SC
- **Spec**: `appendix_e_gallery_digital.md:23`: "A register of any `Repr` type" over `module Dff<T: Repr + Default>`; section 3.3.4, `part_i_values.md:1267`: "`bool`, `UInt<N>`, `Int<N>`, `Float<N>` and `str` do not implement `Default`". The same bound is on `DLatch` (E.2), `Delay` (E.3) and `Slice` (E.6).
- **Code**: follows section 3.3.4.
- **Evidence**: `Dff::<u8>(clk, rst_n, d, q) { reset: 9 }` under `check`: `E0187 x u8 does not satisfy the bound Default of T in Dff (section 3.8.7)`; the same for `DLatch::<u8>`, `Delay::<u8, 3>`, `Slice::<u8>` (first run of `b_E1`, `b_E2`, `b_E3`, `b_E6`). With `Option<u8>` (E.1-E.3) or `Logic<8>` (E.6) they run.
- **Severity**: wording only, but the four generic gallery models exclude the commonest payloads.
- **Confidence**: high.
- **Known overlap**: STATE.md:1790 ("No primitive numeric type implements `Default`") is the decision; the galleries were not revisited after it.
- **Options**: (a) reword E.1's purpose ("of any `Repr` type that has a `Default`") and add a line on how a `u8` register is written (`out q: Bit<T> = reset`, dropping the `Default` bound); (b) change the fences to carry the initial value from a param so the bound goes away.
- **Recommendation**: (b) for `Dff` (it already has `reset: T`), (a) for the others.

### SC-26: `PartialOrd` "derived, or written": §1.3.10/§1.5.5 allow a written impl, H.10 rule 5 and the binary order only a derived one

- **Finding**: `bk1-6`
- **Owner of the fix**: spec-closure
- **Class**: SC (the Book repeats both sides)
- **Spec**: §1.3.10, part_i_values.md:315: the comparison operators apply "only when it implements `PartialEq` or
  `PartialOrd`, derived or written"; §1.5.5 (:487) "when it derives or implements the trait"; against H.10 rule 5,
  appendix_h_library.md:277: "The arithmetic and ordering operators have no trait: they apply to the types §1.5 lists
  and, for ordering, to a derived `PartialOrd`"; §22.7 (part_vii_stdlib.md:2229) declares `pub trait PartialOrd:
  PartialEq {}` with no function, so a written impl has nothing to say what `<` means.
- **Book**: content.html:1288 "PartialOrd | <, <=, >, >= ... | derived, or written" against :1297 "Arithmetic and
  ordering have no trait; they belong to the numbers and to a derived PartialOrd".
- **Evidence**: probe `g2.msl` (a struct with a written `impl PartialEq` and `impl PartialOrd for S {}`, then
  `x < y`), `check` prints "E0180 x mismatched types: expected `a type that derives `PartialOrd``, found `struct `S```".
  Side observation, probe `g1.msl`: `#[derive(PartialEq)]` plus `impl PartialOrd for S {}` is refused with
  "E0187 ... `S` does not implement the supertrait `PartialEq` (§3.7.3)": a derived `PartialEq` is not seen by the
  supertrait check (a spec-vs-code point for whoever owns §3.7.3).
- **Severity**: wording only in the Book; a real contradiction in the spec. **Confidence**: high.
- **Known overlap**: none found (GAPS, Appendix G grep `PartialOrd`).
- **Options**: (a) §1.3.10/§1.5.5 say "a derived `PartialOrd`", the Book row says "derived"; (b) give `PartialOrd`
  a function and let a written impl order.
- **Recommendation**: (a), the cheapest consistent one (it is what runs).

### SC-27: `let a: u8 = 300;` is `E0909` by §1 rule 7 and the binary; the `E0909` row of A.6 does not cover it

- **Finding**: `bk1-15`
- **Owner of the fix**: spec-closure
- **Class**: SC (low; the Book and the binary follow §1 rule 7)
- **Spec**: §1 rule 7, part_i_values.md:58-60: "A literal out of its type's range is `E0909` (A.2 rule 8)" against
  A.2 rule 8 (appendix_a_lexical.md:154) and the A.6 row: "an integer literal that exceeds its suffix type or,
  without a suffix, 128 bits | parse": an unsuffixed `300` typed `u8` by its position is neither, and its type is not
  known at parse.
- **Book**: content.html:582 "A literal too large for its type is the error E0909", :791 "E0909 | let a: u8 = 300;".
- **Evidence**: probe `a1.msl` (`let a: u8 = 300;`) -> "E0909 x `300` is out of range: an integer literal beyond the
  range of `u8`"; `a2.msl` (`300u8`) the same.
- **Severity**: wording only (spec table). **Confidence**: medium. **Known overlap**: G D12 restates the A.6 wording.
- **Options**: (a) A.6 and A.2 rule 8 add "or the integer type its position gives it (§1.4.2), found at elaboration".
- **Recommendation**: (a).

### SC-28: the default temperature: "27 by default" / "300.15 K" against "`None` when the run sets none"

- **Finding**: `bk2-13`
- **Owner of the fix**: spec-closure
- **Class**: SC (exposed by the Book)
- **Spec**: §8.5.2 "`temperature()` ... is `Some(t)` ... when the run sets its temperature (`temp`) and `None`
  otherwise"; §14.4 table the same. Against §23 options table "analysis temperature | `temperature()` (§14) |
  Appendix C.2", C.2 row "temperature | `temperature` 300.15 K" and C.2.1 "`temperature` | 300.15 K | §14".
- **Book**: content.html:7645 "`temp` ... The temperature of the run, in degrees Celsius; 27 by default"; 12042
  default column "27", then "an `Option` that is `None` when you give no `temp`".
- **Evidence**: `p/temp.msl` (`on init() { emit("t", k: temperature().unwrap_or(-1.0)); }`):
  `piperine run p/temp.msl --analysis op` prints `@0.000000e0 Top t k=-1.000000e0`; with `--temp 27` it prints
  `k=3.001500e2`. So there is no default temperature a model can read; 300.15 K exists only as
  `AMBIENT_TEMPERATURE` and as `Tolerances::default().temperature` (tolerances.rs:82, with `temperature_given: false`).
- **Severity**: wording only. **Confidence**: high. **Known overlap**: none found.
- **Options**: (a) §23 table and C.2/C.2.1: "none; a model's fallback is `AMBIENT_TEMPERATURE`"; Book 7645 and the
  12042 default cell: "none (models fall back to 27 °C)". **Recommendation**: (a).

### SC-29: `Analysis` has four variants (§11.1.1, §22.8.1, Book) or five (§16.3)

- **Finding**: `bk2-14`
- **Owner of the fix**: spec-closure
- **Class**: SC
- **Spec**: §16.3 (part_v_execution.md:541): "`Analysis` has five variants (§11.1): four kinds of run and one kind
  of solve a model can tell apart." Against §11.1.1 "a closed enum of `std::core` with four variants ... A solve is
  not an analysis" and §22.8.1 (`Dc, Transient, Ac, Noise`), rule 5 "`Static` is no analysis".
- **Book**: content.html:7105 lists the four.
- **Evidence**: the quotes. **Severity**: wording only. **Confidence**: high. **Known overlap**: none found.
- **Recommendation**: §16.3: "`Analysis` has four variants (§11.1); the equilibrium solve is `is_static()`".

### SC-30: `simparam`: "this specification names no session parameter" against `multiplicity`

- **Finding**: `bk2-15`
- **Owner of the fix**: spec-closure
- **Class**: SC (minor)
- **Spec**: §14.4.6 "This specification names no session parameter of `simparam`. The names are the host's
  (G.66)." Against §8.5.2/§8.5.4 and §22.2.2 rule 3: "`multiplicity()` ... is `simparam("multiplicity")`: `Some(m)`
  when the run sets the session parameter `multiplicity`". Also §8.5.2 cites "§22.2.3" for `multiplicity`; it is
  §22.2.2.
- **Book**: content.html:6936, 6879 (follows §22.2.2).
- **Evidence**: the quotes. **Severity**: wording only. **Confidence**: medium (§14.4.6 can be read as "the core
  names none"). **Recommendation**: §14.4.6: "names one, `multiplicity` (§8.5.2)"; fix the §22.2.3 citation.

### SC-31: a device type without reactions: `react` "answers FAULT" (ABI §2.3) or "continues" (Annex E)

- **Finding**: `bk2-21`
- **Owner of the fix**: spec-closure (ABI text)
- **Class**: SC inside `docs/abi` (exposed by the Book, harmless)
- **ABI**: §2.3 "A device type that has no function, or no reaction, points the entry at code that returns
  `FAULT`"; Annex E (annex_e_rust_authoring.md:91) "`react(reaction, frame)` runs a reaction and, by default,
  continues".
- **Book**: 10122 "points `react` at code that answers FAULT"; 10951 "The trait supplies a version that
  continues".
- **Code**: `crates/piperine-abi/src/device.rs:72-74` default `react` returns `Ok(ReactionOutcome::Continue)`;
  the caller never reaches it (`caller.rs:347` refuses an index past `reactions`).
- **Severity**: wording only. **Confidence**: medium. **Recommendation**: §2.3: "at code the solver never calls".
