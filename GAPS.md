# GAPS.md — what does not work yet

**Full audit 2026-11-17** of the implementation at `54139be1` against `docs/spec/` (Parts I–VIII,
Appendices A–H), section by section. It replaces the incremental file written after `msl-digital`,
`msl-cli` and `long-run`; every entry of that file that still holds is kept here, re-verified.

This file lists **known gaps**: what is missing, wrong or unproven today. Planned work and its
order live in `ROADMAP.md` ("Queue after ir-rust"); this file says what a user hits *now*. Remove
an entry in the commit that closes it.

**Ranking**, most serious first: **silent** (accepted, then wrong or ignored) › **broken** (does
not build or run) › **loud** (refused with a diagnostic) › **spec hole** (the spec does not say, or
says something the code does not do) › **unproven** (works, nothing falsifies it). The section
numbers are the previous file's, so *Broken* is §2 and
*Silent* §3.

**Evidence.** `probe` means a lone `.msl` file run on 2026-11-17 with
`piperine run <file> --analysis op|transient`; the repro is given inline where
it is short. A diagnostic is quoted as the binary prints it. `P0001` is the code of "not supported
yet"; `P0002` of a plain type mismatch.

**Size hints.** S: days, one crate. M: one feature of 10 to 25 tasks. L: several features, or a
change of the IR or the ABI.

**Counts.** 0 silent, 2 broken, 22 loud (L1 to L97 less the seven `analog-operators` rows (L43, L44, L45, L47, L49, L60, and L72, which it found and closed), the nine `msl-fixes`, the one `host-ii`, the two `unknown-semantics`, the nine `analog-structure`, the three `unknown-semantics-events` (L51, L52, L53), the four `params-and-io` (L20, L28, L39, L57) and the eleven `composite-values` rows (L1, L2, L3, L5, L6, L10, L13, L16, L24, L63, L66), the four `resolved-nets` rows (L21, L22, L23, L71) the three `explicit-unknowns` rows (L64, L65, L68) and L25 (`resolved-nets-bundles`) closed, S8 closed by `explicit-unknowns` phase A, L4, L7, L8 and L9 closed by `generics` phases A and B, L30, L31, L69 and L70 closed by `generics` phase C, L29, L32, L78, L79 and L80 closed by `generics` phase D, L40, L77, L88 and L89 closed by `generics` phase E, L81 and L82 closed by `nested-reach`, L90 and L91 never rows, L97 closed by `spec-closure` T65 (`sm09_ac2_initial_value_written_generation_reads_both_loop`), in six tables) plus
7 backend and diagnostic notes, 9 spec holes or disagreements, 13 solver and performance points,
17 host gaps, 8 unproven.

| Section | Ids |
| ------- | --- |
| §2 Broken | B3, B4 |
| §3 Silent (read this first) | none (S3 closed by `generics` phase C; S6 and S8 closed by `explicit-unknowns`) |
| §4 Loud | L1–L101, L104, L105, L107, L108, L112 (L112 opened by `spec-closure` T736, owner its T737; L108 opened by the `spec-closure` round 1 fix, owner its T291; L104 opened by `spec-closure` T56, owner its T310; L105 opened by the `spec-closure` round 2 fix, owner its T310; L102 closed by `spec-closure` T55; §4.9: what `std::spice` does not provide; L103 opened by `spice-models` T87 and closed by `spec-closure` (the convolution site keeps the locals its input binds), L102 by its T86 (owner its T150), L101 by its T18 (owner its T149), all before phase 10; L101 closed by `spec-closure` T115 (an inlined placement reads a param value over its placer's params in place); L100 opened by `spice-models` T14 and closed by its T154; L99 opened by `spice-models` T3 and closed by its T6; L98 found by `code-clarity` T115 and closed by its T117; L94, L95, L96 and L97 found by the `nested-reach` verification, owner `spec-closure` (L97 closed by its T65); L81 and L82 closed by `nested-reach` (L81 found by the `generics` phase D fix round 2, L82 by its fix round 10); L92 and L93 found by the `generics` phase E round 2 verification, owner `spec-closure`; L90 and L91 never rows; L40, L77, L88 and L89 closed by `generics` phase E (L88 found by the `generics` phase D round 14 verification; L89, a param of an array of templates, found by its T119 and closed by T121); L83 to L87 found by the `generics` phase D fix round 14, owners `spec-closure` (L83), `generics` (L84), `closures` (L85, with `spec-closure` for its code, and L86) and `params-and-io` (L87); L21, L22, L23 and L71 closed by `resolved-nets`, L25 by `resolved-nets-bundles`; L82 found by the `generics` phase D fix round 10, owner `spec-closure`; L78, L79 and L80 found by the `generics` phase D verification and fix round 1, L78, L79 and L80 closed by its fix round 2, which found L81, owner `spec-closure`; L76 and L77 found by the `generics` phase C round 4 fix, owners `spec-closure` and `generics` phase E (T118); L75 found by the `unknown-semantics-events` closing round, owner `spec-closure`; L73 and L74 found by the `analog-operators` closing round, owner `spec-closure` (L74 closed by `spec-closure` T90: a `fn` the symbolic run has no reading of is left to the differentiator; L73 closed by its T86: the flow of a branch without a potential contribution is a local that every contribution adds to); L43, L44, L45, L47, L49, L60 and L72 closed by `analog-operators` (L72 found by it); L64 and L65 closed by `explicit-unknowns`; L13 closed by `composite-values` phase D; L11, L14, L15, L17, L18, L19, L20, L28, L39, L41, L57, L46, L48, L54, L55, L56, L26, L27, L34–L38, L42, L50, L5, L6, L10, L1, L2, L3, L16, L66, L51, L53, L22, L23 closed; L4, L7, L8 and L9 closed by `generics` phases A and B; L64 to L66 found by `composite-values`; L68 split from L58 and closed by `explicit-unknowns` phase B) |
| §5 Spec holes and disagreements | G1–G5 (the buck's; G6 closed by `explicit-unknowns`), X2 (X1 closed by `fix/idtmod-wrap`; X6 decided by `generics`; X3, X4, X7, X8, X9 decided by `host-ii`; X5 closed by `params-and-io`) |
| §6 Solver, numerics, performance | V13, V16, V17, V18, V20–V25, V31–V33 (V19 and the four rows of the compact model, V27 to V30, closed by `front-end-scaling`; V12 closed by `transient-performance`) |
| §7 Host surface | H1–H20 (H11 closed by `root-e2e`, H12 by `params-and-io`; H20 found by the `spec-closure` phase 1a fix) |
| §8 Unproven | U1–U11 (U5, U10 closed by `root-e2e`, U7 by `analog-operators`) |
| §9 Coverage by spec part | — |
| §10 Reference lists, changed entries, clusters | — |
| §11 The Book against the binary | one row per Book block or claim the binary refuses, does not meet, never raises or the spec disputes |

---

## 1. What runs today

| Path | State |
| ---- | ----- |
| lex, parse, print, format | the whole grammar of Appendix B; every stdlib module, gallery model, spec fence and `examples/buck` (`msl_corpus`, `msl_format`: 277 sources) |
| POM, name and member resolution | complete over the same corpus (`pom_*`); crates, packages, path and git dependencies, the lockfile (`piperine-project`) |
| type check and elaboration | a **subset**: `bool`, `UInt<N>`/`Int<N>` up to 64 bits, `f64`, structs, tuples, arrays and enums with or without a payload (value types; `#[derive(Repr)]` on the ones a carrier holds), `Option` and its methods (H.3), plain functions, continuous natures with a flow, `Bit<T>` of a scalar, an enum, a struct, a tuple, an array or an `Option`, modules with `f64`/`bool` params and `where`, definitions with `after`, an `analog` block whose contributions sit under `if`/`match` (switch branches), `ddt` anywhere, modules with a result, a value input or a node (hoisted), feedback through them, `inst.name`, `p.inflow()`, a body `let` as a param value, an initial value over params, `changed` and `prev` of a param, reactions with `if`/`match`/`if let`, `at`, `cross`, `changed`, `prev`. Everything else is `P0001` by name (§4) |
| the compiled design | IR → Rust → `rustc` → device library: everything the checker accepts; the one path a design runs |
| analyses from a host | `op`, `dc` (one sweep), `ac`, `transient`; compared with ngspice for the 7 twins |
| digital and mixed-signal | `examples/buck` whole, closed loop at 0.8 V (`buck_closed_loop`, `buck_long`), scenarios S2 to S10 (`buck_scenarios`) |
| stdlib that runs | `since`, `idt`, `idtmod`, `zi_*`, `laplace_*`, `noise_table`, `Stable`, `Setup`, `Hold`, `MinPulse`, `inertial`, `TribufDelayed`, `Short`, `cast`, `same`, `rise`, `fall`, `init`, `every`, `settle`, `vt`, `pnjlim`, `fetlim`, `deltalim`, `limexp`, `above`, `last_crossing`, `transition`, `normal`, `D2A`, `A2D`, `Never`, `State`, `log`, `require`, `cover`, `target`, the six constants. About 30 of the 75 names of the §22 index |
| command line and host library | `check`, `build`, `run`, `test`, `new`, `clean`, `fmt`; tables, record lines, CSV, JSON Lines, SVG; `--param` before a run; a transient keeps rows, not steps: `piperine run startup` in `examples/buck` prints the whole 600 µs start |

---

## 2. Broken — does not build or run

### B3. No language server — size M, deferred

- `piperine-lang-server` and the VS Code extension targeted the deleted front end and were removed
  by `code-clarity` (user, 2026-11-25, Q1). The `lang-server` feature rebuilds it on the POM's
  reflection (`ROADMAP.md`). User, 2026-11-16: "O lang-server é o menos importante, vai ficar para
  bem depois." `piperine check` gives the same diagnostics meanwhile. The `lang-server` feature covers `alias`
  (`spice-models`): parsing it, completing the param names of its block, and go-to-definition on an alias head.

### B4. No Python host — size L

- Delivered in part by `python-host` (current host): the `piperine` Python package
  (`crates/piperine-python`, a PyO3/maturin extension with a pure-Python facade) opens a project or a
  lone file, runs a `Session`, sets params and drives top inputs, and returns typed tables, records,
  verdicts and typed failures; `piperine py init` creates a project venv. The Python host is held to
  the Rust host's typed tables value for value (the seven twins), not to the CLI's text; CSV and SVG
  are Python-side presentation, with no byte-parity claim.
- Left with `host-iii`: `force` and `release`, waits for an event, `run_until`, a read at an
  instant, continued transients, interrupting a run. `examples/buck/README.md`'s Python scenarios
  and the sketches of §23 that need them stay deferred. No Python test discovery was added and the
  solver is unchanged.

---

## 3. Silent — accepted, then wrong or ignored

S3, the check of a generic module's body, closed by `generics` phase C (T60 to T71): `Types::check_model` types every generic module once at its definition and a placement of one is typed and lowered per instance.

---

## 4. Loud — refused, though the spec allows it

Every entry is a diagnostic at type check or elaboration unless it says otherwise. The refusals
are tables with no wildcard arm: `types/unsupported.rs`, `elaboration/unlowered.rs`,
`types/catalogue.rs` (`F64_METHODS`, `INTEGER_METHODS`, `CORE_ROWS`). The diagnostic column
quotes the text after `P0001:` unless another code is shown.

### 4.1 Values (Part I §1–§3, Appendix H)

| # | Refused | Spec | Diagnostic (probe) | Size |
| - | ------- | ---- | ------------------ | ---- |
| L12 | `extern "C" fn`, `#[derivative]` | §3 rules 2, 10, 11 | `extern function` | M |
| L83 | a call whose callee names a declaration that is no function, module, struct, variant or local: an `enum`'s name called, `E(1.0)`. Owner `spec-closure` (Part III's `callee` admits the path and §1.5 gives calling such a name no code; `E0180` is the likely reading) (found by the `generics` phase D fix round 14) | §1.5.10, §3.2 | `P0001`: "call of this declaration" | S |
| L84 | a deferred `let` of a function type, `let f; f = h; f(1.0)`, and a call of one no path assigned, `let f; f(1.0)` (which §1.7.5 makes `E0183`). `let f = h;` and a `let` of a closure run. Owner `generics` (found by the phase D fix round 14) | §1.7.5, §1.2.10 | `P0001`: "a deferred `let` of a type with no zero in the IR"; "a call of a value whose type is unknown" | S |
| L85 | a closure that captures where a function pointer `fn(..) -> R` is expected: `apply(\|y\| y * k, 1.0)` for `fn apply(f: fn(f64) -> f64, x: f64)` with `k` a local. A closure that captures nothing coerces to one, and a capturing closure held by a `let` and called runs. A language rule stated as a refusal: owner `closures`, with `spec-closure` to give it a code (found by the `generics` phase D fix round 14) | §1.2.10, §1.5.14 | `P0001`: "a closure that captures where a function pointer `fn(..) -> R` is expected (only a closure that captures nothing coerces to one)" | S |
| L86 | a function whose parameter or result is an `Option` used as a value: `let f = h;` or `apply(h)` for `fn h(x: Option<f64>) -> f64` or `fn h(x: f64) -> Option<f64>`. A function of other types used as a value runs. Owner `closures` (found by the `generics` phase D fix round 14; the lowering's own refusal, "a function with an `Option` parameter or result used as a value", sits behind the two the probe meets) | §1.2.10 | `P0001`: "a name whose type is not a value type"; "an expression the type checker gave no value type"; "a function with an `Option` parameter or result used as a value" | S |
| L92 | a param of type `Option<Option<T>>` read as a value: `c: Option<Option<f64>> = Some(None)` with `c.unwrap_or(None).unwrap_or(2.0)` or `match c { Some(Some(v)) => v, _ => 2.0 }`, in a module with a result or without one; the param declared and left unread elaborates, and an `Option` of any other payload runs as a param (`generics` phase E fix round 1). Owner `spec-closure` (found by the `generics` phase E round 2 verification; the ids L90 and L91, named in phase E's Handoff for gaps that became S9 and were fixed in place, were never rows) | §3.2.3, §3.2.10 | `P0001`: "this form of an `Option` value"; "an `Option` whose payload has no value in the IR" | S |
| L93 | a param of type `str`: `c: str = "hi"`, in a module with a result or without one. Owner `spec-closure` (found by the `generics` phase E round 2 verification; pinned in `elab_entry.rs` as the generic `P0001` example) | §8.1 | `P0001`: "param of type `str`" | S |

### 4.2 Carriers (Part II §4–§7)

| # | Refused | Spec | Diagnostic (probe) | Size |
| - | ------- | ---- | ------------------ | ---- |

Works, by probe: continuous natures with their own access names (`State` runs; `Thermal` and a
project's nature pass the checker), `potential`/`flow`, a flow probe of a potential branch, a
held node (`= 0.7` holds through a transient's operating point and is free in `op`), `prev()`
before and after the first change, `E0150`, `E0210`, `E0220`, `E0221`, `E0222`, `E0241`, `E0250`,
`E0251`, `E0310`.

### 4.3 Structure (Part III §8–§9)

| # | Refused | Spec | Diagnostic (probe) | Size |
| - | ------- | ---- | ------------------ | ---- |
| L33 | `extern` modules: `"osdi"`, `"cosim"`, `#[link]` | §8.5.7–§8.5.16 | `extern module` | L |
| L76 | an item (a node, a carrier, a `let`) declared in a generation `if` that only some iterations of the `for` around it elaborate: the array it makes would have elements that do not exist, which neither the IR's arrays of nodes and carriers nor a value array holds. An item of an `if` every iteration takes, or of an `if` outside every `for`, runs; so do definitions and placements in such an arm (not named arrays). Owner `spec-closure` (found by the `generics` phase C round 4 fix; a decision on what a gap reads is the spec's first) | §8.2.23, §8.2.24 | `P0001`: "an item declared in a generation `if` that not every iteration of the `for` around it elaborates (a generated array with gaps)" | S |
| L87 | a value input of module type, `module Top(cell: Cell)`, and the placement through it, `cell(a)`: a param of module type runs (§8.4.1). Owner `params-and-io` (its design named the placement through one; found again by the `generics` phase D fix round 14, which removed the cascade that followed it) | §8.1.4, §8.1.13, §8.4.1 | `P0001`: "value input port of type `module ..`" | S |
| L94 | a node or a carrier declared in generation of a module a parent reads through: `module GenNode(a: Electrical) { for j in 0..2 { pub signal s: Electrical; } pub let c0 = Cell(a); }` with `v(p.c0.sn)` in the parent, at one level or at any depth. The number of nodes the module's body has of its own is known to the module's own lowering only, so no reach can name the slot of a reached node after them; the read is one `P0001`. Owner `spec-closure` (found by the `nested-reach` verification; named in its Out of Scope; pinned in `elab_nested_reach.rs`) | §8.2.8 | `P0001`: "a node declared in generation of a module a parent reads through" | M |
| L95 | a placement of a module that is not hoisted (one with neither a result nor a value input) inside a hoisted placer (a module with a result, or one with a value input that is inlined, §8.3): `module Placer(p: Electrical) -> f64 { let r1 = Resistor { r: 1k }(p, gnd); v(p) }` placed as `let x = Placer(a);`, and the read through one, `module HW(x: f64) -> f64 { signal n: Electrical; pub let w = Level2(n); x }` with `v(h.w.c0.sn)`; and the same plain module placed inside a behavior block, as a statement or bound by a `let` (`analog for Placer { Resistor { r: 1k }(p, gnd); }`), which §8.3.4 and §10 rule 9 make an anonymous instance while the instance tree holds the placements of a module body only (`P0001`: "a placement inside a behavior block of a module with neither a result nor a value input", pinned in `elab_structure/refused_placements.rs`, `a_plain_module_placed_inside_an_analog_block_is_p0001_by_name`). A hoisted module has no body of its own, so its placements are inlined into the body that places it, and one that is not hoisted needs a body inside a frame; the placer's placement is refused, whether or not anything reads through it. The same plain module in a placer that keeps its instance is an instance (`i(x.r1)`, §8.3). Owner `spec-closure` T310, which makes every placement an instance, so the plain module is an instance under the placer's own (the reach through it is GEN-02, T325) (found by the `nested-reach` verification; refused before it, `hoist.rs`; pinned in `elab_nested_reach.rs` and in `crates/piperine-api/tests/session/value_input_instances.rs`, `a_plain_module_placed_in_a_placer_with_a_result_is_p0001_by_name`) | §8.2.8, §8.3, §10 rule 9 | `P0001`: "a hoisted module that holds a placement of a module that is not hoisted"; "a placement inside a behavior block of a module with neither a result nor a value input" | M |
| L96 | a node of a hoisted placement (a module with a result or a value input) read through a child: `module HN(x: f64) -> f64 { pub signal n: Electrical; x }` placed in `module MidH(a: Electrical) { pub let h = HN(1.0); }`, with `v(r.h.n)` in the parent of `MidH` (depth 2, and the same at depth 3). The hoisted module's node is a node the child's body gained (`hoist.rs`), not one of the child's own, so no reached slot of the child names it; the read is one `P0001`. Owner `spec-closure` (found by the `nested-reach` fix round 2; pinned in `elab_nested_reach.rs`) | §8.2.8 | `P0001`: "a name of a child that is not one of its nodes, as a node" | M |
| L104 | the instance of an inlined placement of a module that has a result or takes a value input: `hoist.rs` inlines into the placer every placement of a module with a result (`let l = Load(a);` with `Load(p: Electrical) -> f64`), and every placement of a module with a value input written inside a behavior block, in a placer that has a result or a value input, or whose value input reads what the placer computes (a probe, a carrier or a result: `BehavioralVoltageSource {}(y, gnd, 2.0 * v(vin, mid))`). Each is inlined into its placer, its nodes named under its name, so the host's `i(b1)`, `b1.<param>` and `--print l.r` name no instance. A placement of a module with no result whose value inputs are param values keeps its instance (§8.3). A placement of a module with neither a result nor a value input is never inlined: it is an instance wherever its placer keeps one (`i(x.r1)`), and in an inlined placer it is `P0001` (L95). A body `let` whose value places a module with a result, bound to the placement (`let l = Load(d);`, `let l = (Load(d));`) or inside an expression (`let viaload = 2.0 * Load(d);`), holds a value of such an inlined placement, so it is not listed, and the host's `--print x.l` and `--print x.viaload` are refused by name, `P0001`: "`Top.x.viaload` is a `let` whose value places the module `Load` (bound to the placement or inside an expression)". Owner `spec-closure` T310, which makes every placement an instance (the behavioural sources take a closure in T481; opened by `spec-closure` T56; pinned in `crates/piperine-api/tests/session/value_input_instances.rs`, `a_placement_of_a_module_with_a_result_is_inlined_and_its_param_is_e0801` (the placement of a device that lists a value type is `E0324` since T522, `a_device_that_lists_a_value_type_is_e0324`, and its sensing form returns with T481), and in `crates/piperine-api/tests/session/operating_point_lets.rs`, `sm03_ac2_a_body_let_that_places_a_module_with_a_result_is_p0001_naming_the_module` and `sm03_ac2_a_body_let_bound_to_a_placement_of_a_module_with_a_result_is_p0001_naming_the_module`) | §8.3, §21 rule 5 | `E0801`: "no instance of that path"; for the body `let`, `P0001`: "`Top.x.viaload` is a `let` whose value places the module `Load` (bound to the placement or inside an expression)" | M |
| L105 | a body `let` whose value places a primitive and no module (`let late = 2.0 * delay(v(d), 1n);`, `let q = ddt(..)`; one that places a module with a result is L104): its operating-point variable would add a site (a delay's history, a `ddt`'s state) to every design that never reads it, and an addend-only `ddt` `let` has no site by §8.2.25, so it is not listed; the host's `--print x.late` is refused by name, `P0001`. Owner `spec-closure` T310, where a `let` that places a primitive is an instance with its own path whose result is read at the solution (found by the round 2 verification, R2-4; pinned in `crates/piperine-api/tests/session/operating_point_lets.rs`, `sm03_ac2_a_body_let_that_places_a_delay_is_p0001_by_name_never_names_nothing`) | §21 rule 5 | `P0001`: "`Top.x.late` is a `let` whose value places a primitive" | S |
| L107 | the flow of a branch the module gives no potential contribution is the sum of every contribution to it, wherever the read stands: each block of the `analog` code puts the statements that add to it before the statements that read it; a `trace` or an `emit` is never moved across another one, so a read in a trace that must follow an add made in a later trace is refused by name, `P0001`: "a trace that reads the flow of a branch without a potential contribution, before a later trace whose statement adds to it" (owner `spec-closure` T440, which writes the trace from source; found by T86's flow sum) | §11 rule 1, §14.2.3 | `P0001`: "a trace that reads the flow of a branch without a potential contribution, before a later trace whose statement adds to it" | M |
| L108 | the flow of a branch the module gives no potential contribution, read in the input of a primitive (`ddt`, `delay`, `limit`, `noise`, `convolve`, `last_accepted`), is the sum of the contributions as code that stands alone reads them; a contribution to the branch whose right side binds a local (a `for` or `loop` that yields a value, a block of the right side that a replay cannot hold) does not lower there, and the read is refused by name. Owner `spec-closure` T291 (the inputs lower in the scope of the block, so no local is out of reach; found by the round 1 fix of the phase 2 verification, V2-3) | §11 rule 1, §14.2.3 | `P0001`: "the flow of a branch is read in the input of a primitive, and a contribution to it binds a local that input has nowhere to hold" | M |
| L109 | the value a `loop` gives by `break`, read where code stands alone (a `ddx`, a site input): `m = loop { n += 1; if n > 2 { break v(a) * v(a); } }` then `ddx(m, v(a))`, and a `let` bound to such a `loop`. The replay after a loop does not carry break values yet, so the read is refused by name; `main` read 0 whatever the break value. Owner `spec-closure` T506 (phase 6d: the replay carries break values, then the refusal goes) (found by the phase 2 verification V23R11) | §1.7, §11 rule 12, Part IV §14.2 | `P0001`: "the break value of a `loop` read by a `ddx`" | M |
| L111 | whether an `Option` is given (the `max` of a `delay`), read through a form the presence probe does not follow yet: a local of an `analog` block or a reaction whose values differ by the flow (`let lm = Some(1u); if k { lm = None; }`), one changed by a compound assignment, one that reads itself, the payload a caller gives a value input read where it decides, a value input no caller settles. The probe reads a local through its value and the plain values assigned to it, not through the flow that reaches the read, so such a presence is refused by name, never said to read the run (`E0452`). Owner `spec-closure` T660 (phase 6g: the probe follows the flow of a local's assignments) (found by the v6a-check verification round 6, R6-2) | §8.1.2, §14.6.2 | `P0001`: "whether an `Option` is given, read through {}" | M |
| L112 | a parent's read of a child's `analog` `let` (`inst.analog.name`, §8.2.8) is computed by the reader from the part of the child's block the `let` depends on, so what that part cannot do twice or name in another body is refused: a value that reads a branch flow or `inflow()` (the reader's own branch there), one that places a module, a noise source or an `ac_stim` (the reader would place a second one), one whose computation binds a local read where code stands alone (a `ddt` state, a `ddx` value, an operating-point variable), and a child placed through a callable param. Owner `spec-closure` T737 (found by T736) | §8.2.8, §10 rule 7, §11 rule 6, §21 rule 5 | `P0001`: "a parent's read of the `analog` `let` `q` in code that stands alone, whose computation binds a local that code has nowhere to hold", "a parent's read of the `analog` `let` `q`, whose value places a module, a noise source or an `ac_stim`, which the reader would place a second time", "a parent's read of the `analog` `let` `q`, whose value reads a branch flow or `inflow()`, which in the reader is the flow of the reader's own branch", "a parent's read of an `analog` `let` of a child placed through a callable param" | M |
| L112 | a function or a closure that holds `ac_stim` or `bound_step` used as a value: stored in a tuple, an array or a struct, chosen by an `if`, returned, or handed to a function that does not call it where its body can be expanded. Its sites belong to the `analog` block of the caller, so it is no function of the IR: a call of it, and an argument a function calls, are expanded where they stand; any other use is refused by name (`spec-closure` 6i fix round 1, T730). Owner `spec-closure` T730 (no task of a later phase carries a function value that holds a site; the orchestrator names one) | §14.2.1, §1.5.14 | `P0001`: "a function or a closure that holds `ac_stim` or `bound_step` used as a value other than in a call of it or as the argument of a function" | S |

Works, by probe: `where` at elaboration and on a set (`E0317`, `E0802`), `E0312`, `E0314`,
`E0316`, `E0320`, `E0330`, `E0335` to `E0339`, `E0343`, `E0457`, definitions with and without
`after`, an expression at an `in` port, a result module without state, a body `let` shared by
blocks.

### 4.4 Analog (Part IV §11, §14)

| # | Refused | Spec | Diagnostic (probe) | Size |
| - | ------- | ---- | ------------------ | ---- |
| L75 | a function that returns `Event` whose body has a form the inliner cannot run: a `match` arm with a guard of its own or a name bound by its pattern, an `if let`, a `while` or `loop`, a `break`, a `continue` or a `return` with no value, a `let` of a pattern that is no name, and an expression statement that is no assignment, `if`, `match` or `for`. What runs: `let`s and assignments, a `for` over constant bounds, an `if` or a `match` that folds (the branch it takes) or is decided at the instant (each branch's event guarded by the choice), a `return`, a call of another event function, a recursion that folds. A `fn` that calls `emit` is `E0601` in an event position (§19 rule 10, the effect *emits*), by the spec and not a gap. Owner `spec-closure` | §3, §13 rule 7 | `P0001`: "a `match` arm with a guard in a function that returns an `Event`"; "a `match` arm whose pattern binds a name"; "an `if let` in a function that returns an `Event`"; "a `while`, `loop`, `break`, `continue` or `return` with no value"; "a `let` of a pattern that is no name in a `fn` that returns an `Event`"; "a statement that is no `let`, assignment, `if`, `match` or `for`" | M |

Works, by probe: `ddt` of a flow and of a potential (capacitor, inductor, coupled inductors),
`limit` with a closure and a seed, `ac_stim` with a phase, `temperature()`, `gmin()`,
`source_scale()`, `now()`, `is_static()`, an `if` *expression* on a probe, `E0415`.

### 4.5 Digital and events (Part IV §12–§13)

| # | Refused | Spec | Diagnostic (probe) | Size |
| - | ------- | ---- | ------------------ | ---- |

Works, by probe: commits with and without `after`, transport per statement (a pulse from two
commits), `at(0.0)` at `(0, 1)` and a negative `at` never, `every`, `cross` located within 0.1 ps
of `RC·ln 2`, `changed`, `rise`, `fall`, an event named by a body `let`, `a.rise() || b.rise()` as
a head, a reaction that probes, `E0430`, `E0432`, `E0433`, `E0442`, `E0443`, `E0501` naming the
carrier, wrapping arithmetic, an integer division by zero as a fault naming the operation.

### 4.6 Output, input, stdlib (Parts VI–VII)

| # | Refused | Spec | Size |
| - | ------- | ---- | ---- |
| L58 | Stdlib refused with the form it is built on: `AckWithin` (a `u32` param), `limvds` as a function value (L9). The generics group runs since `generics` phase E | §22 | by its group |
| L59 | the closure of `map`, `and_then` or `then` when it is not a literal; an `expect` message that is not a string literal | H.3 | `P0001` naming the form | S |
| L61 | sweeping or setting a key param after `Session::open`: a param that fixes the structure (a selector, an initial value, a reached param) is folded into the body at elaboration, so a `dc` sweep of it, or a `set` of it between open and the run, needs one elaboration per value. Today `E0803` refuses both naming the param; the before-run request param (`--param`) works (owner `sweeps-montecarlo-optimization`; found by `analog-structure` verification F1) | §23.1 rule 7, §8.1.2 | `E0803` | M |
| L62 | a `switch` branch between two floating nodes with an undriven control panics in faer (`attempt to subtract with overflow`, `faer.rs:47`) instead of a named solver error (owner `spec-closure`; found by the `analog-structure` fix round) | §11 (switch branches), §15 | a switch between two floating nodes whose control no source drives | S |

### 4.7 The compiled design

- **Two closure values compared with `==` pass `Ir::check` and fail in `rustc`** (found by `interpreter-removal` T8): a
  hand-built IR that compares two closures makes the transpiler print `a == b` over `Rc<closure>`, and `rustc` refuses it
  (E0369); the run stops with "a transpiler defect" and not with a named `Unsupported`. Not reachable from source: the
  checker refuses `==` and `!=` of function values and closures by name (`P0001`: "comparison of values that are neither
  `f64`, `bool` nor an integer is not supported yet"), and a struct or tuple holding one is `E0180` (probed 2026-12-10 on a
  lone file with `piperine check`). Only an IR built by hand reaches it. Owner `ir-rust`: `Ir::check` or the transpiler
  names the refusal.
- **`ir-rust` refuses** `UInt<N>`/`Int<N>` with N outside 1..=64 by name; the ABI's leaves end at
  64 bits.
- **A DC sweep's points deliver no records**, so a `dc` run of a design with a record stream is `P0010`
  before anything compiles; `piperine test` counts it `FAIL <name> (did not run)`.

### 4.8 Diagnostics that are loud and say too little

- **67 of the spec's 187 error codes are raised nowhere in the source** (list in §10). Most belong to
  a refused construct; `E0105` does not.

| ID | Gap | Where | Size |
| -- | --- | ----- | ---- |
| D3 | An error code the spec names that no source raises, for a construct the compiler does implement: the checker stops the model with another code (`E0333` is `P0002`, a type mismatch), `params-and-io`'s PI-13 keeps the code listed | `docs/spec/part_iii_structure.md`, §10 | S |

### 4.9 Not provided by `std::spice` (`spice-models`)

What `spice-models` does not write, each by name, with the statement that it is not provided and its owner. `models/excluded.md` is the page of record for the six devices and the 81 code models; `spice::excluded` (`piperine-repository-guards`) holds every name of it against this section.

**Devices (D6): not provided.** A CIDER device solves drift-diffusion on a mesh and is a solver, not a compact model; `ndev` is a socket to an external simulator, which MSL reaches with `extern "cosim"`. No follow-up is planned.

| Not provided | Kind | What it is | Owner |
| --- | --- | --- | --- |
| `numd` | device | 1D numerical junction diode (CIDER); not provided (D6) | none, excluded by design |
| `numd2` | device | 2D numerical junction diode (CIDER); not provided (D6) | none, excluded by design |
| `nbjt` | device | 1D numerical bipolar transistor (CIDER); not provided (D6) | none, excluded by design |
| `nbjt2` | device | 2D numerical bipolar transistor (CIDER); not provided (D6) | none, excluded by design |
| `numos` | device | 2D numerical MOS transistor (CIDER); not provided (D6) | none, excluded by design |
| `ndev` | device | socket to an external device simulator; not provided (D6) | none, excluded by design |

**XSPICE code models (D7): 81, not provided.** A behavioural block library, not device physics; MSL writes the same blocks as modules. No follow-up is planned.

| Not provided | Kind | What it is | Owner |
| --- | --- | --- | --- |
| `astate` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `climit` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_dt` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `delay` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `divide` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `filesource` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `gain` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `hyst` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `ilimit` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `int` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `limit` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `mult` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `multi_input_pwl` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `oneshot` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `ota` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `pwl` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `pwlts` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `sine` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `slew` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `square` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `summer` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `s_xfer` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `triangle` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `xfer` | code model of `analog` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `adc_bridge` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `bidi_bridge` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `dac_bridge` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_and` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_buffer` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_cosim` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_dff` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_dlatch` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_fdiv` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_genlut` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_inverter` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_jkff` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_lut` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_nand` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_nor` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_open_c` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_open_e` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_or` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_osc` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_process` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_pulldown` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_pullup` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_pwm` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_ram` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_source` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_srff` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_srlatch` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_state` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_tff` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_tristate` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_xnor` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_xor` | code model of `digital` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `spice2poly` | code model of `spice2poly` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `table2d` | code model of `table` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `table3d` | code model of `table` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `cpline` | code model of `tlines` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `cpmlin` | code model of `tlines` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `mlin` | code model of `tlines` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `msopen` | code model of `tlines` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `tline` | code model of `tlines` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `aswitch` | code model of `xtradev` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `capacitoric` | code model of `xtradev` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `cmeter` | code model of `xtradev` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `core` | code model of `xtradev` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `inductoric` | code model of `xtradev` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `lcouple` | code model of `xtradev` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `lmeter` | code model of `xtradev` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `memristor` | code model of `xtradev` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `potentiometer` | code model of `xtradev` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `pswitch` | code model of `xtradev` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `seegen` | code model of `xtradev` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `sidiode` | code model of `xtradev` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `zener` | code model of `xtradev` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `d_to_real` | code model of `xtraevt` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `real_delay` | code model of `xtraevt` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `real_gain` | code model of `xtraevt` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |
| `real_to_v` | code model of `xtraevt` | XSPICE code model of ngspice-47; not provided (D7) | none, excluded by design |

**Parameters refused by name (design §3.9).**

| Parameters | Devices | Why | Owner |
| --- | --- | --- | --- |
| `distof1`, `distof2` (id `distortion`) | `vsrc`, `isrc` | MSL has no `.disto` (§16.3); distortion is measured from a transient | none, by the language's design |
| `portnum`, `z0`, `pwr`, `freq`, `phase` (id `port-analysis`) | `vsrc` | ports of an S-parameter analysis belong to the host | the host surface (§16.3, §23.1) |
| `external`, `snd` (id `host-drive`) | `vsrc`, `isrc` | a host drive (§23.1) | the host surface |

**Capability N3 (design §8, risk R5), closed by `spice-models` phase 9 (T84 to T88).** `convolve` (Part IV §14.14, the `CONVOLUTION` operator of ABI §6) convolves the accepted history with a kernel the model gives by its second integral, its steady gain and its response, on the compiled backend (the interpreter refuses it by name, MD-92); it equals an RC filter in transient, DC and AC and a pure delay for a kernel zero before a lag. What stays open for the lossy lines is theirs: `ltra` and `txl` themselves (phase 10).

---

## 5. Spec holes and disagreements

Each has a provisional rule or a note so work is not blocked; the spec sentence is still owed.
G1 to G5 are the buck's (`examples/buck/GAPS.md`; G6, unknown integers per value, closed with S6 by `explicit-unknowns`). The spec's own open list is Appendix G
(`G.1` to `G.68`, about 30 open) and is not repeated here.

- **QC3 — an array of carriers as a function parameter.** §3 rule 7 makes a nature or bundle parameter a handle and is silent on an array of them; it is `P0001` "an array of carriers as a function parameter" and the spec sentence is owed (owner `user`).
- **G4 — `f64 as u10` outside the range.** §1 rule 1 says "truncates or extends, as in Rust".
  Provisional: saturate, NaN → 0 (probe: `5000.7 as u10` is 1023).
- **G5 — shift by N or more bits.** No rule. Provisional: the mathematical result truncated to N
  bits (probe: `1u8 << 9` is 0). A negative amount panics in compiled code (a fault, F-B9).
- **G1 — no fixed-point type; G2 — no ranged integer.** Language proposals of the buck.
- **X2 — Appendix C.2.3 and G.38 say "nothing is executed".** Of the conformance set,
  `transition` runs; `zi_nd`, `inertial` and `Tran` are refused; the §15.1 trace has no test from
  source.
---

## 6. Solver, numerics and performance

From the solver internals review (artifact `TEV6Hqo6d3QRi1ssZtJTW5`), the `solver-abi-integration`
verification, and this audit. The hygiene points V1 to V11, V14 and V15 closed in `solver-hygiene`;
what remains is speed (V13) and the periodic linearization (V16); V12, the buck stepping at every digital edge, closed in `transient-performance`. V19, the front end's quadratic compile time, closed by `front-end-scaling`: every stage of an open is linear from 1 000 to 1 000 000 elements (`GATE FS-P5.1`, worst ratio 1.23 of 1.5 at 100 000, T32; `GATE FS-P6.3` 1.06 cold and 1.16 warm for `grid` at 1 000 000, T38), 100 000 elements open cold in at most 13.7 s (30 s allowed) and `grid1000000` in 15.1 s, `flops1000000` in 86 s (`front-end-scaling/gains.md`); the memory of a 1 000 000 open is held at 16 GiB on the 24 GB laptop, its return to 5 GiB is `front-end-memory` (`ROADMAP.md`) and the generated case at that size `fusion-widening`'s (V20). The four rows of the compact model (900 params, an `analog` block of 3 000 `let`s), closed by `front-end-scaling` phase 7 (`GATE FS-P7.1` to `FS-P7.5`, T54): the generated block as one generic function `rustc` could not build in 17 GB (V27, now printed in functions of at most 1 196 lines: `rustc` 39.3 s of processor time and 840 MiB at 3 000 `let`s), a body `let` lowered again at every read (V28, now once per function), `Locator::origin` counting lines from the start of the file (V29, `LineTable`) and the printer spelling every local again for each local (V30, now once): the front end, plan and print take 0.98 s and 98 MiB at 3 000 `let`s, each stage linear (ratios 1.10, 0.98, 1.02 and 0.38 for the compile). V26, `GATE DP-P3.3 dpwm` failing in the run of record of `digital-performance` (a fused commit longer than 16 bytes allocated twice a cycle), closed in `digital-performance` (`SpareBytes`; `digital-performance/diagnosis.md` "The run of record (T67)"). V27, two faults of one evaluation of a fused run reported in another instance's name than the per-instance run's (a function left out fed by an earlier definition of the failed unit, and two definitions of one unit that the order unfused runs otherwise), closed in `digital-performance` (`UnfusedReplay`: the failed evaluation replayed in the order unfused, each definition alone through the unit's `replay` pin; `digital-performance/review.md` R11).

The solver's default transient result keeps every accepted step, with its re-entry state (N2):
about 58 KB a step, which is 25 GB over the buck's whole start. That is the default by design;
`Reentry::LastStep` is the opt-out. A host run through `piperine-api` does not pay it:
it records only the signals it prints, on the print grid as the steps arrive, and keeps its last
step only (60 001 rows peak at about 11 MiB).

| # | Point | Evidence | Size |
| - | ----- | -------- | ---- |
| V13 | No surrogate or averaged model for runs longer than a start | ROADMAP 3c | L |
| V16 | The periodic small-signal and periodic noise linearization is not implemented | C.2, G.37 | L |
| V17 | The bench case `flops10000_horizon` and its gate `GATE DP-P2.9` (one `HORIZON`-reading device beside 10 000 MSL flops, at most 1.2x the cost per flop of `flops10000`) are not written: a hand-written device cannot be put beside an MSL design until external modules link properly. Owner `device-plugins` (user decision D7, 2026-12-07; no `CircuitExtension`, no temporary seam). The optimization itself, `HORIZON` re-calls only its readers, is `digital-performance` T16, held by a solver-level test with fixture devices | `digital-performance/spec.md` DP-P2 AC 9, R16 | S |
| V18 | A table with a composite column (a struct, tuple or array cell) is not written as the run goes: its CSV header is derived from the rows (`Table::expanded`), so `table_file` and `--csv` write such a table whole at the run's end and keep its rows in memory until then. A table of scalar columns streams. Owner `digital-performance` follow-up (T70) | `digital-performance/spec.md` DP-P1 AC 8 | S |
| V20 | The first cut of fusion leaves these on the event engine, each named in the fusion report (`FusionExclusion`): an analog part, a definition or commit with `after`, a read of `HORIZON`, a resolved net, a timer or `settle` event, an array of carriers, a `simparam`, a param with a `where`, a carrier nothing writes, a carrier also written outside its domain, a false loop, a combinational instance between two domains, a form the fused printer refuses. An array of carriers left out costs memory at scale: `genflops1000000` (one `for` placing 1 000 000 flops on an array signal) binds one device per flop, 9.2 kB per element, a 13.6 GB group peak (`front-end-scaling/profile-1m.md`); its 1 000 000 gates (FS-P6) are this owner's | design.md §8.1, T60; `front-end-scaling` spec A18 | L (owner: `fusion-widening`, after v1) |
| V21 | A domain that is not closed runs its later passes through the engine (the in-call loop of a closed domain only); and a whole run is unfused when the host asks (`RequestOptions::fusion`), under the `Declared` time-point rule, and when a `settle` event is present | design.md §8.5, §10, T56 | L (owner: `fusion-widening`, after v1) |
| V22 | A host write to a fused member net that the unit keeps in `derived`, or in a register slot whose `PREVIOUS` it keeps, is refused by name; the per-instance run takes it. Workaround: run with fusion set to Members | design.md §8.8 T51 | L (owner: `fusion-widening`, after v1) |
| V23 | A sink that reads everything (`SinkInterest::Everything`) on a fused `Session::circuit()` run is refused by name, since the commits of a fused member are not observed as the unfused run observes them; a selected interest is served. Workaround: run with fusion set to Members | T60 | L (owner: `fusion-widening`, after v1) |
| V24 | Small fused domains are slower than the event engine: `counter64` runs 2 135 ns per cycle fused against 1 652 unfused (T76), `fsm` 2 576 against 1 692, `sparse10000` 2 170 against 1 812; a one-member domain pays the oscillator's calls on the engine and the unit's own (`evaluate`, `events`, `react`) and its per-pass bookkeeping, which cost more than the member's own call did. Neither mode of a domain changes this (`Tracked` is 1 % to 14 % slower on the small cases). The fix is a `TooSmall` threshold that leaves a tiny domain unfused | `digital-performance/diagnosis.md` "DP-P5 measured", "DP-P6 measured" | M (owner: `fusion-widening`, after v1) |
| V25 | A run has a fixed setup and teardown cost: about 50 ms at 10 000 instances on the event engine (about 5 us per instance), of which the drop of the bound solver is 61 %; about 10 ms to 15 ms at 10 000 instances on the fused path (T67). The bench times the cycle window and prints the two apart (`PRINT run <case> setup_ms= teardown_ms=`) | `digital-performance/diagnosis.md` "The cycle window" | M (owner: `fusion-widening`, after v1) |
| V31 | The build costs about 0.32 s of `rustc` per distinct module definition: `modules1000` (1 000 leaf modules, each defined once and placed once) prints 6.8 MB of source and builds in 320.9 s on one core, its front end, plan and print in 0.78 s; `modules10000` (about 68 MB of source) is killed at 13 GiB in the build. An instance of one definition costs 0.0005 s (`flops`). Measured only (`COMPILE_BENCH=modules`), no gate | `front-end-scaling/gains.md` "The costs the feature leaves (T40)" | M (owner: `front-end-memory`) |
| V32 | The analog compile grows with the instances where a digital one does not: `ladder` prints about 113 bytes of source per resistor (147 kB at 1 000, 1.17 MB at 10 000), so `rustc` adds 1.1 ms per resistor, and the bind is super-linear (0.052 s at 1 000, 0.984 s at 10 000 resistors: twice the cost per element in the upper decade). Measured only (`COMPILE_BENCH=ladder`), no gate | `front-end-scaling/gains.md` "The costs the feature leaves (T40)" | M (owner: `front-end-memory`) |
| V33 | The fused run of `flops10000` was about 7 % slower than at `digital-performance` T23 after `front-end-scaling` T31, alone on the machine (211 573 against 196 130 ns per cycle), with the same unit code; re-measured in T40 under a concurrent build, the spread of either tree (21 % and 72 %) is larger than the residual, so it is neither confirmed nor cleared | `front-end-scaling/profile-100k.md` site 3, `gains.md` T31 and T40 | S (owner: `fusion-widening`, after v1) |

---

## 7. Host surface (Part VIII, §21)

`piperine-solver` still has noise, transfer function, pole-zero, S-parameters, sensitivity,
adjoint and PSS (`circuit/circuit.rs:111` to `:172`); the host exposes four analyses.

| # | Missing | Spec | Size |
| - | ------- | ---- | ---- |
| H1 | **No host sequences from the command line**, and from the library only what a Rust host does: `Session::drive` of a top `in` port and `Session::set_at` (a param set at a time) are delivered, and the command line takes neither (decision X8: a bench in MSL is its stimulus), and Python is B4. Left: `force` and `release`, a wait for an event, a read at an instant. The buck's scenarios S2 to S10 run on the Rust host (`buck-scenarios`) | §23.1 rules 1–4, 8, 11 | L |
| H2 | Analyses beyond `op`, `dc`, `ac`, `transient`, `tf`, `pz`, `sens`, `pss` (delivered by `host-ii`) and `noise` (delivered by `analog-operators` B1 to B3: `analysis = "noise"` with `output`, `input` and the sweep, per-source totals, the library report; a `noise()`, `white_noise` and `flicker_noise` source in a design, B6): S-parameters, Fourier and distortion, more than one sweep axis | §11.1, §16.3 | M each, on the device ABI |
| H3 | Session options: `reltol`, `abstol`, `vntol`, `trtol`, `temp`, `resolution`, `maxrounds`, `maxmicro`, `max_steps` and `nodeset` are run keys (delivered). `tnom` is no run key: it is a per-instance model param (user decision 2026-11-23, `analog-operators` T45). Left: `ttol` (each `cross` carries its own default) | §23 table | S |
| H4 | Metadata: `piperine info` and `Session::metadata` list params, ports and streams (delivered), `--print Top.r1.r` reads a param back, and `--print Top.g.id` reads an operating-point variable (every named `let` of a type with `Repr`, §21 rules 5 and 6; delivered by `spec-closure` T53). Left: the public items and sites (owner `spec-closure` T325); the flow of a branch that is not a potential source in `transient`, `ac`, `pss` and `sens` (H14) | §21 table, rule 6 | S |
| H5 | A `set` of a param that has no device pin and that nothing derives from (`--param Top.r=..` where `r` is read by nobody): `E0802: .. no PARAM pin r; the instance declares no writable parameters`. A param a child derives from is no longer in this case: a `set` recomputes it through the generated function (`host-ii`, MD-69) | §23.1 rule 6 | S |
| H6 | Continued transients, and an analysis at a transient's last instant: both need a solver mechanism that does not exist (a transient the host can resume) | §16.4 | M |
| H7 | Monte Carlo, optimization, objectives and constraints from `target`s, bounds from `where` | §23.1 rule 5, §23.2 | L |
| H8 | Gradients: gradient params, `∂(record)/∂p`, saltation, `E0807` to `E0809`. The solver's `adjoint` and `sens` are not reached from MSL. A param bound by an `alias` is an ordinary param of its instance (§21 rule 11): `gradients` proves `∂(record)/∂p` on it with the others (`spice-models`, T7) | §21 rule 7, §23.3 | L |
| H9 | Host error codes: `E0804` (drive of a carrier that is no top `in` port), `E0805` (late subscription) and `E0806` (past time) are delivered. `E0803` (timed `set` of a structural param) is checked and is reachable by a param an array length reads (structural since composite-values phase C, QC2: marked by the IR's `structural`); generation in a module body is still `P0001` | §23.1 | with L-generation |
| H10 | Command line: `add`, `remove`, `tree`, `update`, `--locked`, `--offline`, plugin scripts, a REPL, ngspice raw output, a terminal or PNG plot | — | S each |
| H13 | Stale repository documents: the first 270 lines of `ROADMAP.md` (PHDL, a Python bench, Cranelift), the `STATE.md` handoff below `solver-restructure`, `SPEC_DEVIATIONS.md`, `CLEANUP_PLAN.md`, `docs/audit/`, `docs/reference/` and `VAMS-LRM-2-4.md` are deleted (2026-11-20) | — | S |
| H14 | A flow term `i(<instance>)` of an instance with no potential branch prints in `op` and `dc` only; `transient`, `ac`, `pss` and `sens` refuse it (`E0801`/`P0010`) because `StepView` carries no device term, so a transient table cannot show it. Needs a `StepView` read of `Assembly::term_value`. Owner: `host-analyses` | §21 | S |
| H15 | `pss` of a design whose `transition` holds an absolute time (`ramp.t0`, a `D2A` driven by a discrete clock) never closes its digital periodicity (`digital state is not periodic at T`), so a D2A-driven design cannot shoot; the `pss_rc` twin drives the source from `now()` instead. Any digital state that grows with time breaks it too (the stdlib `every` counter rises +2 per period). Needs time-like state marked through lang, IR, plan, transpile and solver; a `now()`-computed edge also lacks a breakpoint, so it needs a step cap. Owner: `periodic-small-signal` (user, 2026-11-18) | §16.3 | M |
| H16 | No run key or flag for the transient's minimum step (`dt_min`, ngspice's `delmin`): `piperine run` always runs the default floor, so a design that needs ngspice's `delmin=1n` (the `tran_corner` twin) is run through the library (`Session::circuit` into `transient`). Owner: `host-analyses` | §23 table | S |
| H17 | A `--stream <name>` that is also the name of a signal fails after the run prints: `error: cannot decode a value of type bool: 24 bytes where its layout holds 2` (the record layout of the stream is read with the signal's). Owner: `host-analyses` | §19 | S |
| H18 | A root file whose stem is a keyword (`module.msl`, `analog.msl`, `extern.msl`) is `E0171`: the crate takes the stem as its name, so the file must be renamed; the message says the crate would be named `module_`. Owner: `cli-packages` | §3.5 | S |
| H19 | The owner's `force` and `release` overlay on a net: specified (`docs/spec/` Part VIII; the device ABI's P8), implemented nowhere (no `force` in `piperine-solver`, `piperine-digital-solver` or `piperine-api`; the only `release` is the checkpoint's). By its specification no device takes part, so the device ABI is not involved. Under the project's rule that code follows the specification this is a defect, accepted knowingly until the feature is scheduled (`device-abi-simplification` decision 7). Owner: the host surface (`host-iii`) | Part VIII | M |
| H20 | An operating-point variable (§21 rule 5) whose `let` reads a carrier that holds an array (`let first = bus[0];` at the top level of a body): the variable is written by the body's `operating_point` function, an analog function, and an analog function reads no array pin (ABI §7.3, condition 3), so the device library does not carry it. Every other named `let` of a type with `Repr` is read by path. Found by the `spec-closure` phase 1a fix (V-4); owner `spec-closure` T338 (an array of carriers; its What names both halves of the row) | §21 rule 5, ABI §7.3 | `P0001`: "`Top.x.first` is a `let` whose value reads an array carrier: its operating-point variable is written by an analog function, which reads no array" | S |

---

## 8. Unproven

- **U1. Parity covers 23 small circuits** (`tests/e2e/twins/*.msl` less the shared `devices.msl`: a divider, a
  current source, four diode circuits, `ac_rc`, `tran_rc`, `tran_dq`, `tran_jump`, `tran_corner`, `tran_floor`,
  `uic_rc`, `tf_divider`, `pz_lowpass`, `sens_divider`, `pss_rc`, `temp_res`, `tnom_res`, `delay_tline`, and the
  noise twins `noise_rc`, `noise_switch`, `noise_diode`). 43 of the 66 `.cir` fixtures have no MSL twin: BJT, JFET,
  MOS 1 to 3, the MOS and JFET noise netlists, distortion, homotopy, the URC lines. Two twins (`diode_iv`,
  `tran_rc`) sit near the tolerance floor.
- **U2. No second implementation of digital or mixed-signal behavior.** It is tested against the spec's own
  expected values, `examples/buck/SPEC.md` and the event engine for a fused run.
- **U3. The buck's scenarios S2 to S10 run on the Rust host** (`buck-scenarios`:
  `tests/buck_scenarios.rs` over `tests/e2e/buck/`). Only S1 at 3.3 V and S1b stay unrun: the start is
  proven at one operating point (0.8 V, Vin 12 V, 6.6 Ω, 600 µs by `buck_long`), and each 3.3 V
  scenario run checks its own start only as a precondition.
- **U4. The galleries (Appendices D, E, F: 18 fences) are parsed and resolved only**
  (`std_galleries`); none is type-checked, elaborated or run. Most use a refused form.
- **U6. Rules of Part V with no test that names them**: record order within a microstep (§19
  rule 8), the tick rounding of T2 to T4, `E0502`, the round bound `E0506`, crossings between
  sweep points (§16.1.2), a rejected step leaving no record (§19 rule 7).
- **U8. AC from MSL is proven on one RC.** Nothing checks an AC run of a design with a digital
  part (§16.1.4) or a DC sweep that crosses a threshold (§16.1.2).
- **U9. One implementation of every function.** The interpreter and the bit-for-bit comparison with it were
  removed by `interpreter-removal`; ngspice parity, the partials verifier, closed forms and goldens hold the
  compiled path. Owner `conformance`.
- **U11. `analysis(Analysis::Noise)` is proven in the solver and from source.** The noise analysis's operating point carries
  the `NOISE` flag (`piperine-solver/tests/environment.rs`) and `source_noise` runs a design that reads it through a
  noise run from source (`analysis_noise_is_true_and_ac_stim_zero_in_a_noise_run`).

---

## 9. Coverage by spec part

A rough share of the normative constructs of each part that run end to end from `.msl`. "Parses"
does not count.

| Part | Runs | Biggest holes |
| ---- | ---- | ------------- |
| I §1–§2 values, `Repr` | 60 % | generic enums; `let mut`, assignment, patterns, structs, tuples, arrays and payload enums run |
| I §3–§3.3 functions, calls, uncertainty and absence | 70 % | generic functions, `impl`, traits and handles, then loops, recursion, closures, function values, arrays, composites and the level reads run |
| I §3.4–§3.6 files, crates, packages | 100 % | nothing: the check of an unreached generic module (S3) closed (generics phase C) |
| II §4–§5 natures, discrete carriers | 40 % | `Resolve`, arrays, user discrete natures, initial values by `Default` run (`explicit-unknowns` phase A) |
| II §6 nodes, probes | 90 % | signal-flow; an array of nodes inside a hoisted module runs (`laplace_nd`) |
| II §7 bundles | 95 % | bundles, `flip`, literals, `impl` on a bundle, generic bundles and arrays of bundles run (`resolved-nets-bundles`); a bundle is no value, by design (`E0264`) |
| III §8–§8.2 modules, ports, params, the body | 90 % | generic modules and generation (the body and a `digital` block, and the body of a hoisted module, phase E) run: placements, nodes, carriers, definitions, hoisted placements and `let`s in generation; not an item only some iterations make (L76); arrays of carriers and nodes as ports and signals run |
| III §8.3 instances in expressions | 90 % | `Water` and the stdlib items of §22 run (`generics` phase E) |
| III §8.4–§8.5 templates, run settings (`temperature()`, `multiplicity()`), extern | 85 % | templates (of generic modules too), placement through a template or a binning function, `Fn(P)` bounds, `inst.name` through a template, the run settings `temperature()` and `multiplicity()` run, and `inst.name` reads a node, a carrier, a param and a `let` through children of children at any depth; left: `extern` modules (L33) |
| IV §10–§11 analog | 80 % | an ideal-step `slew` (L60) |
| IV §12–§13 digital, events | 70 % | the forms L75 lists; arrays of carriers, element and field commits run (composite-values phase C) |
| IV §14 core primitives | 85 % | `others`, `include_str` |
| V §15–§18 execution | 60 % | digital-only runs, error naming |
| VI §19–§21 output, input, metadata | 45 % | files, host metadata |
| VII §22 stdlib | 60 % (about 45 of 75 names; `normal` runs, and the generics group since `generics` phase E) | `AckWithin` and `limvds` as a function value (L58); the nets of §22.3 run: `Strength`, `Driven`, `Tribuf`, `Pullup`, `Pulldown`, `Keeper`, `Tran`, `Tgate`, `Bidir` |
| VIII §23 host | 15 % | host actions, options, Monte Carlo, optimization, gradients |
| A lexical, B grammar | 100 % parsed | the placement matrix B.2 is enforced for the subset only |
| C reference implementation | defaults in place | the C.2 text is stale (X2); 1 of the 5 conformance items runs |
| D, E, F galleries | 0 % proven | U4 |
| H inherited library | 100 % (75 of 75 method rows) | none: H.5 to H.7 run |

---

## 10. Reference lists

**Error codes of the spec that no source file mentions (11 of 193).** A code counts as mentioned when it is spelled
outside a comment in `crates/*/src` (a literal, or an enum variant's `as_str`); `E0375` left the spec with the implicit params (generics phase D, T94), `E0702` left the list when T45 raised it, and `E0203` and `E0225` when `resolved-nets` raised them, and `E0458` when `spice-models` T87 raised it. `E0440` is retired (T182, amendment A1): `!` on an `Event` and `bool && Event` outside a guard and a reaction body are `E0180` naming the missing impl. `E0444` (a `cross` tolerance later than `param`, §13 rule 21) is written by spec-closure T205, named by the position table (`types/stage/positions.rs`, row 17) and raised by T228; `E0122` left the spec when spec-closure T213 retired it. `E0503`, `E0504`, `E0505`, `E0507` and `E0508` are
raised: they are the variants of `RunCode` (`piperine-analog-solver/src/error.rs`). `E0803` to `E0806` are raised
by `session.rs` and `host.rs`; `E0701` is retired (T55): the width mismatch of `cast` is the `E0127` of its `where`, raised by the elaborator.
`E0123 E0124 E0189
E0371 E0372 E0373 E0374
E0440 E0807 E0808 E0809`

**Entries of the previous file that changed.**

- "A derived child param is not re-derived … no host can `set` yet": the second half stopped
  being true with `msl-cli` (`--param`, `dc --sweep`). It was S2, closed by `host-ii` (a `set` recomputes the derived params, MD-69).
- "An MSL local named like an MSL function makes the generated Rust fail to compile": the type
  checker stops it first (`types/call.rs:54`, there since `295b5ab8`); closed by `params-and-io` as `E0180` (L20).
- `examples/buck/GAPS.md` G3 (a method on a carrier left unresolved) was already closed by
  `msl-digital`: it is a `P0001` naming the method (L15, since closed).
- Every other entry is kept: B3, B4, §4.7, G1 to G5, the solver points (now V1 to V11), U1 to
  U3.

**Clusters one feature would close.** Sizes are rough; the order is the user's.

| Cluster | Closes | Size |
| ------- | ------ | ---- |
| `set` and params | H5, H4 | M |
| Analog structure (delivered, MD-71) | nothing open (L40 closed by `generics` phase E: the stdlib `idt` and `Water` run) | S |
| Analog operators (delivered, MD-82) | L43, L44, L45, L47, L49, L60, H2 (`Noise`), U7, L72 | M to L |
| Composite values | phase C closed L24 (arrays of carriers, MD-79); phase D (number widths) follows | L |
| Generics and generation (delivered, phases A to E: L4, L7, L8, L9, L29, L30, L31, L32, L40, L77, L88, L89, X6; S3 closed) | nothing open (L89, a param of an array of templates, closed by phase E T121) | S |
| Resolved nets and bundles (delivered) | nothing open (L25, bundles, closed by `resolved-nets-bundles`; the nets of §22.3 run) | L |
| Unknown semantics (delivered) | nothing open (L18 and L19 closed by `unknown-semantics`; L51, L52 and L53 by `unknown-semantics-events`; S6, S8 and G6 closed by `explicit-unknowns`; its phase B delivered `Logic<N>`, `logic` and `matches_bits`, L68) | L |
| Host II (delivered in part by `host-ii`) | H1, H3, H6, H9; B4 (Python) is closed for the current host by `python-host`, the rest with `host-iii` | L |
| Speed | V13, V16, PSS on the device ABI | L |
| Foreign models | L12, L33 | L |
| Language server | B3 | M, deferred |
| Documents | X2, H13 (X1 closed by `fix/idtmod-wrap`) | S |

---

## 11. The Book against the binary

One row per block or sentence of the Book that the binary refuses (`refused`), does not meet
(`diverges`), never raises (`unraised`) or that the spec contradicts (`disputed`), under the id of the
gap above that explains it. `Book` is the row's id in `tests/book/inventory.tsv`; `tests/book/inventory_guard.rs`
holds this section equal to the inventory. A faulty model the Book teaches (the worked `SampleHold` of
chapter 14) is refused by design and has no row. `Owner` is the feature that closes the row: `root-e2e`
for a `diverges` row until its Phase 9 fix, `user` for a `disputed` one.

| Book | Gap | Owner | Today |
| ---- | --- | ----- | ----- |

Three observations the root tests made are no Book row, so they are not above: they are entries of §7,
each with its owner. A run has no key or flag for `dt_min` (H16, `host-analyses`); a `--stream` named like
a signal fails decoding (H17, `host-analyses`); a root file stem that is a keyword is `E0171` (H18,
`cli-packages`).

