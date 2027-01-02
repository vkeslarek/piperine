# GAPS.md — what does not work yet

**Full audit 2026-11-17** of the implementation at `54139be1` against `docs/spec/` (Parts I–VIII,
Appendices A–H), section by section. It replaces the incremental file written after `msl-digital`,
`msl-cli` and `long-run`; every entry of that file that still holds is kept here, re-verified.

This file lists **known gaps**: what is missing, wrong or unproven today. Planned work and its
order live in `ROADMAP.md` ("Order of work"); this file says what a user hits *now*. Remove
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

**Counts.** 5 silent, 1 broken, 6 loud, 0 spec holes, 29 solver and performance points, 6 host gaps, 0 unproven. An entry
leaves this file in the commit that closes it; the decision and the test that closed it are in `.specs/STATE.md` and the feature's folder.

| Section | Ids |
| ------- | --- |
| §2 Broken | B3 |
| §3 Silent (read this first) | L120, H27, H28, V44, H29 |
| §4 Loud | L12, L33, L121, L122, L125, L126; §4.9: what `std::spice` does not provide |
| §5 Spec holes and disagreements | none |
| §6 Solver, numerics, performance | V13, V16, V17, V18, V20, V21, V22, V23, V24, V25, V31, V32, V33, V34, V35, V36, V37, V38, V39, V40, V41, V43, V45, V46, V47, V48, V49, V50, V51 |
| §7 Host surface | H15, H22, H23, H24, H25, H26 |
| §8 Unproven | none |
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
| digital and mixed-signal | `examples/buck` whole, closed loop at 0.8 V (`buck_closed_loop`, `buck_long`), scenarios S1 to S10 (`buck_scenarios`) |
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

---

## 3. Silent — accepted, then wrong or ignored

S3, the check of a generic module's body, closed by `generics` phase C (T60 to T71): `Types::check_model` types every generic module once at its definition and a placement of one is typed and lowered per instance.

| Id | Gap | Owner |
| -- | --- | ----- |
| L120 | `Bsim3SoiDd` with a floating body at `vbs` near 0: the body rests at -0.086 V where ngspice-47 has -0.0004 V, and the gate capacitance is 2.1 percent low. ngspice clamps `vbs` at 0 and keeps the slope of the junctions through the clamp; MSL has no function that declares its own partials. The twin `ac_accumulation` of `soi/bsim3_soi_dd` is not compared under the contract: its points that differ are held to both numbers in `recorded_deviations.tsv` (deviation SOIDD-1). | `spice-models` |
| H27 | `pss` does not solve for the history of a `delay` or of a `convolve` nor for the queue of commits: an orbit found is refused with `E0513`, naming the instance, or the net and its driver, unless each history and the queue at the start of the period, moved by it, are those at its end, with nothing left of a change that shrinks geometrically, as the reflections of a line on a high load do, by what the second period tells of its rate (a matched lossless line was off by 0.289 V in silence). **The check sees one rate, over two periods, and what it misses is silent**: a history with two rates whose parts nearly cancel (0.99 and 0.8 a period, at one `tstab` of the seven tried around it: 7.7 % off), one that settles while it swings (0.99 a period, turning by 0.1 rad: 1.7 %), or one that keeps more than about 0.999 of itself each period, whose change is taken for none. The remedy is a longer `tstab`, or a `transient`. So a line runs only once a `tstab` has reached a past that repeats, a `convolve` only while its input has not moved since the operating point, and a commit pending from the warm-up stays refused. The cure is a shooting that solves for the history and the queue as it does for the unknowns. (§16.3, size M) | `pss-improvements`, the feature on periodic states that comes after the release |
| H28 | **Silent, in two cases left.** (1) `pss` takes the start state for the orbit when the first period moves it by less than 1e-6, since it has no Jacobian yet to tell how far the orbit is: 1 uF behind 10 Mohm, fed by a mean of 6 V from a start at 1 V, moves by 5e-7 V a period and is given as 1 V. No `tstab` short of the time constant cures it. (2) Beside a state so large that the rounding of its value reaches the others through the Jacobian, a small unknown is held to that rounding and not to its own size: 1 nF charged by 5 nA over 1e15 ohm, beside a node of 1e9 V, is 0.3 % off its 5e6 V. And a true orbit that shooting does not reach is refused, never given wrong: a clamp thousands of periods of growth away, 1 kH with a leak of 1e7 periods, 1 nF charged by 15 nA over 1e15 ohm. The cure is the Jacobian at the start state, taken along the slow states without a shot for each unknown. (§16.3, size S) | `pss-improvements` |
| V44 | **Silent.** A delayed loop whose motion is under what caps the step dies: a `delay` caps the step only while its value moves over the last delay by more than `trtol` x `reltol` of the farthest it has been from its operating point, or of its magnitude where that is less, plus `reltol` of Newton's own tolerance for it (§14.6.6), and a longer step reads the delay inside itself. An oscillator seeded under 1 nV plus a millionth of its level (48 uV at 48 V) dies with no diagnostic at the default largest step; so does one on a level the node went to after the operating point, as behind a supply that ramped up, that starts under 0.7 % of the way there, however far it would swing: behind a 48 V ramp a loop of 0.5 V was seen to die and one of 1 V to live. A bound on the step (`max_step` at most the delay) keeps it. Without the floor a node at rest is capped by its rounding noise for the whole run Probe: 1 pF, 1 Mohm, `v(x) +> (1e-9 * (-now() / 1u).exp() - 5.0 * delay(a, 1u)).tanh();` | `analog-optimization`, size S |
| H29 | **Silent.** Two gradient limits. (1) The derivative of an edge read through a `delay` can be off by up to some 9 % at default tolerances (-1.187e-9 s/V for -1.094e-9), and is within 1 % at `reltol` 1e-5 with 10 ps steps. (2) A gradient search is local: where the objective turns flat on its way it says `converged`. | `gradients`, 0.6.0 |

---

## 4. Loud — refused, though the spec allows it

Every entry is a diagnostic at type check or elaboration unless it says otherwise. The refusals
are tables with no wildcard arm: `types/unsupported.rs`, `elaboration/unlowered.rs`,
`types/catalogue.rs` (`F64_METHODS`, `INTEGER_METHODS`, `CORE_ROWS`). The diagnostic column
quotes the text after `P0001:` unless another code is shown.

### 4.1 Values (Part I §1–§3, Appendix H)

| # | Refused | Spec | Diagnostic (probe) | Size |
| - | ------- | ---- | ------------------ | ---- |
| L12 | `extern "C" fn`, `#[derivative]`, owner `foreign-models` | §3 rules 2, 10, 11 | `extern function` | M |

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
| L33 | `extern "osdi"` modules, owner `foreign-models` | §8.5.7–§8.5.16 | `extern "osdi" module` | L |
| L126 | a write, or a `dc` sweep, of a param that the value of another placement's param reads: `let second = Leaf(a) { r: first.r * 2.0 };` makes `first.r` structural, though it selects no structure; owner `live-param-defaults`. A value given when the session opens is taken | §8.1.2, §9 rule 4 | `E0803`: "`Top.first.r` is read by `Top`: another placement's param is worked out from it" | S |

Works, by probe: `where` at elaboration and on a set (`E0317`, `E0802`), `E0312`, `E0314`,
`E0316`, `E0320`, `E0330`, `E0335` to `E0339`, `E0343`, `E0457`, definitions with and without
`after`, an expression at an `in` port, a result module without state, a body `let` shared by
blocks.

### 4.4 Analog (Part IV §11, §14)

| # | Refused | Spec | Diagnostic (probe) | Size |
| - | ------- | ---- | ------------------ | ---- |
| L122 | a call of `delay`, `convolve`, `limit`, `ac_stim` or `bound_step` written in a closure that is called through its value (the limiter of a `limit`, the kernel of a `convolve`), owner `user`; bound to a name outside the closure and read in it, it runs | §14 rules 3a, 5 | `P0001`: "a call of `delay` in a closure that is called through its value" | S |
| L125 | an operand of a module with a result that a placed child places, read by the parent (`r.h.x` with `pub let h = H(i(p));`), where the operand reads a flow the child contributes to or an `inflow()`, owner `user`; the flow is of the child's body, which gives its parents its `let`s and no operand. Bound to a `pub let` of the child, it runs | §8.2.8, §11 rule 1 | `E0353`, `is read where no sum and no unknown of the code holds it` | S |

Works, by probe: `ddt` of a flow and of a potential (capacitor, inductor, coupled inductors),
`limit` with a closure and a seed, `ac_stim` with a phase, `temperature()`, `gmin()`,
`source_scale()`, `now()`, `is_static()`, an `if` *expression* on a probe, `E0415`.

### 4.5 Digital and events (Part IV §12–§13)

| # | Refused | Spec | Diagnostic (probe) | Size |
| - | ------- | ---- | ------------------ | ---- |
| L121 | a commit at run-time indexes that choose among more than 4096 elements of one value (`v[k] <- x` for `v: Bit<[u8; 8192]>`; an array of carriers has no such bound), owner `user` | §12.1.7 | `P0001`: "a commit at a run-time index that chooses among 8192 elements of a value" | S |

Works, by probe: commits with and without `after`, transport per statement (a pulse from two
commits), `at(0.0)` at `(0, 1)` and a negative `at` never, `every`, `cross` located within 0.1 ps
of `RC·ln 2`, `changed`, `rise`, `fall`, an event named by a body `let`, `a.rise() || b.rise()` as
a head, a reaction that probes, `E0430`, `E0432`, `E0433`, `E0188`, `E0443`, `E0501` naming the
carrier, wrapping arithmetic, an integer division by zero as a fault naming the operation.

### 4.6 Output, input, stdlib (Parts VI–VII)

| # | Refused | Spec | Size |
| - | ------- | ---- | ---- |

### 4.7 The compiled design

- **Two closure values compared with `==` pass `Ir::check` and fail in `rustc`** (found by `interpreter-removal` T8): a
  hand-built IR that compares two closures makes the transpiler print `a == b` over `Rc<closure>`, and `rustc` refuses it
  (E0369); the run stops with "a transpiler defect" and not with a named `Unsupported`. Not reachable from source: the
  checker refuses `==` and `!=` of function values and closures by name (`P0001`: "comparison of values that are neither
  `f64`, `bool` nor an integer is not supported yet"), and a struct or tuple holding one is `E0180` (probed 2026-12-10 on a
  lone file with `piperine check`). Only an IR built by hand reaches it. Owner `ir-rust`: `Ir::check` or the transpiler
  names the refusal.

### 4.8 Diagnostics that are loud and say too little

- The error codes of the spec that no source file mentions are listed in §10; each belongs to a construct another feature owns or
  is retired.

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
| `portnum`, `z0`, `pwr`, `freq`, `phase` (id `port-analysis`) | `vsrc` | ports of an S-parameter analysis belong to the host: a run of `analysis = "sp"` names them (`ports`, `z0`), and each port ties its node to `gnd` through its `z0`, at the operating point too | the host surface (§16.3, §23.1) |
| `external`, `snd` (id `host-drive`) | `vsrc`, `isrc` | a host drive (§23.1) | the host surface |

**Capability N3 (design §8, risk R5), closed by `spice-models` phase 9 (T84 to T88).** `convolve` (Part IV §14.14, the `CONVOLUTION` operator of ABI §6) convolves the accepted history with a kernel the model gives by its second integral, its steady gain and its response, on the compiled backend (the interpreter refuses it by name, MD-92); it equals an RC filter in transient, DC and AC and a pure delay for a kernel zero before a lag. What stays open for the lossy lines is theirs: `ltra` and `txl` themselves (phase 10).

---

## 5. Spec holes and disagreements

None. The spec's own open list is Appendix G and is not repeated here; it also holds the answers to the buck's questions (`examples/buck/GAPS.md`).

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
| V13 | No surrogate or averaged model for runs longer than a start. Owner `surrogate-models` | ROADMAP 3c | L |
| V16 | The periodic small-signal and periodic noise linearization is not implemented. Owner `periodic-small-signal` | C.2, G.37 | L |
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
| V34 | A transient with a charge of tens of coulombs beside a voltage source ended in `E0508` or did not end: the flows of the sources moved by the rounding of `q / h` from one iteration to the next. Repaired in the Newton solve: each iterate is solved a second time with the same factors for what it leaves of the equations, every row of it summed with compensation, and depends on the stamps alone, so an iteration one node needs does not move another; no tolerance moved. The change touches every transient, so it waits for the user's word before the merge (**PARA REVISÃO**, question 70). In the ten transients sampled of ten other matrices the worst fraction of the bound is unchanged to three digits | `piperine_analog_solver` `charges_of_coulombs_beside_voltage_sources_settle_at_every_step`; `walk_matrix jfet/jfet 1/1 reported_charges` | M (owner: `spice-models`) |
| V35 | A placement that writes thousands of params still takes about twice the time of the same module with its defaults in `piperine check` (development build): 40 000 params 5.7 s against 2.6 s, 10 000 params 0.8 s against 0.5 s. The search of each name from the first param on, which made it 49 s, is gone (release 0.5.1); what is left is not profiled to one cause. A generated netlist writes such a list, an author does not | `release-051` M6 | S (owner: `front-end-memory`) |
| V36 | A stage of an ordinary transient step (one with a step behind it and no jump between) judges a row by the sum of its linearized stamps, not by the largest flow §17.1 rule 2 names, so beside a steep slope it can accept a point whose row is off by up to the whole of its flows. Equilibrium solves, the first step of a run, the step that reads a jump and the zero-width solve are strict. After ten iterations such a stage is judged by its flows, so one accepted within ten is what is left: none was found in 120 circuits whose source jumps untold (a select on `now()` across a self-heated diode). Before that bound they were accepted near -300 K: `main` does the same on the diode with no inner node; with an inner node `main` rounds a full cancellation (`id + (d id/d t)(-100)`) to noise, throws the node to -6553.6 V and cycles to `E0508`, which is why it failed by name where this branch's compensated solve reached the wrong point. The strict rule in every stage costs Newton iterations with the same steps: buck closed loop +50 %, buck with gradients +46 %, mos6 ring +77 %, BSIM4 cell +35 %, mos2 inverter +14 %, vbic diffpair +99 %, coupled line +0 %. The repair is written: each flow stamps as one contribution, the scale of a row is the largest sum of one contribution, and a stage asks for it by `row_scale: RowScale::Flows` in `solve_stage` | `steep_junction` (equilibrium); `iteration_bench` | S (owner: `analog-optimization`) |
| V37 | Four self-heated diode operating points that `main` solves end in `E0505` or `E0507` after every stage of the plan (of 160 circuits `main` solves 116 and the branch 142, with no wrong point). The circuit: a source `dc` through a resistor `r` to a diode with a series resistance `rs` to an inner node `j`, `i(j) = 1e-14 (k/300)^3 (exp(v(j)/(8.617e-5 k)) - 1)`, `k = 300 + temp(t)`, heating a thermal node through `temp(t)/rt`. `(exponent clamped at 80, rs, dc, r, rt)`: (yes, 0.1, 2, 1, 5) `E0505`; (no, 0.1, 12, 1, 200) `E0507`; (no, 10, 5, 1, 200) `E0505`; (no, 10, 12, 1, 200) `E0505`. The last three are also the starts of transients that end so. Three of the four fail too with the stamp scale on this branch, so they come from the path the solve takes, which is not identified. A self-heated bipolar with its exponents clamped at 80, which `main` solves, ends in `E0503`: the transistor of the verifier's sweep (`is` 1e-15, `bf` 100, `eg` 1.12; 0.946859 V through 5.65596 ohm to the collector, 4.90677 V through 13.7393 ohm to the base, 3.13977 K/W). A few other self-heated bipolars end in `E0503`, and two sources of a steep `tanh` in `E0507`, where `main` solves some of them | the program above, `piperine run --analysis op` | M (owner: `analog-optimization`) |
| V38 | A local is named by its number alone (`Expression::Local(u32)`, `Statement::Let`), and a body has several tables of them (the `analog` block, the drives and events, each reaction, a history site, a function). Nothing stops code from keying, renaming or printing a number under another table than its own: the written partials and the gradient walk of the event heads did, both repaired where the tables met. A local known by its table and its number, with types that do not mix, would make such a mix not compile; no wrong value is known today | about 300 uses of `Local` in `piperine-ir`, `piperine-plan`, `piperine-transpile` and `piperine-language` | L (owner: `analog-optimization`) |
| V39 | An operand that reads a `let` the `analog` block assigns is refused `P0004` where the code that reads the operand runs outside the block (§8.1.13, §8.3.13): the rate of a `slew`, the times of a `transition`, the argument of an `idtmod`, and a module whose reaction or explicit node reads it. A first repair (branch `sc-assigned-let`) lowered the block again up to the read. Proven by trace: that second lowering leaves out the contribution that places the operator, so its `for` is no longer unrolled, the point (statement and iteration) is never met, and it gave the value of another point in silence. It is taken out. A repair must unroll every loop around the point as the block does, and a point not met must be a loud error. Two forms in an `if` arm are refused worse: an `idt` whose `ic` is an assigned `let` ends in `E0414` where `main` runs it and gives 1.0, and a `delay` whose time is a `let` passed to its module in such an arm is refused `P0001` by name. A future repair must test a block in straight-line code too, which the removed one got wrong with no loop: `let w = 1.0; w = 2.0; v(x) +> G({ w }); w = 5.0;` gave 5 for 2. A module placed in an arm chosen by the solution that hands its delay time on to a module of its own, or delays in its own `analog` block, still ends in "the IR fails check()" with no code when the time is a `let` (21 of 47 forms tried; `module Late(x: f64, k: f64) -> f64 { signal y: Electrical; signal o: Electrical; v(o) }` with `v(o) +> delay(y, k);`, placed as `r = Late(v(a), q);` in the arm) | `P0001`: "a `delay` whose time is a `let` passed to its module in an arm chosen while the analysis runs (GAPS V39)". And `let acc = 1.0; acc = acc + v(a, gnd); v(o, gnd) +> slew(v(a, gnd), acc, acc);` is refused; `idt`: `module Vs(p: Electrical) {} analog for Vs { v(p) +> 1.0; } module M(a: Electrical, x: Electrical) {} analog for M { let r = 0.0; let q = 0.0; for k in 0..2 { q += 0.5; } if v(a) > 0.8 { r = idt(v(a), q); } v(x) +> r; } module Top() { signal a: Electrical; signal x: Electrical; let s = Vs(a); let m = M(a, x); }`; `delay`: `module DL(x: f64, k: f64) -> f64 { signal y: Electrical; delay(y, k) } analog for DL { v(y) +> x; }` placed in the same arm as `r = DL(v(a), q);` after `q = 1.0e-6;` | M (owner: `analog-optimization`) |
| V40 | Eight coupled lossy lines (`CoupledTransmissionLines::<8>` with a resistance) elaborate and print about 54 MB of source, which `rustc` does not build: it passes 6 GB of memory and did not end in 25 minutes. The build is not refused by name; it ends when the memory does. Four lines build. Lossless and distortionless modes are not concerned. The test `eight_lines_with_a_coupled_loss_are_set_up_within_the_step_limit` cannot pass on a machine of 24 GB and is an opt-in measurement, not a stage of the gate | the placement of `EightLines::scaled` in `crates/piperine-parity/tests/parity/spice/line.rs` | L (owner: `analog-optimization`) |
| V41 | `Bsim3SoiDd` with every param of the card moved (`full_card_transfer`, seven transistors with floating bodies): the operating point ends in `E0505` after every stage of the plan. ngspice-47 solves it only with true gmin stepping (1173 iterations; its dynamic gmin fails). Given ngspice's body voltages as nodesets the library converges to ngspice's currents, so the equations are right and the search is what is missing. Held by `soi::the_searches_the_library_does_not_finish_are_refused_by_name` | `analog-optimization`, item solver-search |
| V43 | The truncation estimate of a transient is second order in the step on a method whose own error is third: `TrBdf2::state_lte` takes each `ddt` state's `q_{n+1}` against the line through `q_n` and `q_{n+γ}`, `(1−γ)/2·h²·q''`, so the step goes as `reltol^1/2` and at a tight `reltol` a run takes many times ngspice's steps. HV1 ring, 1 ns, steps at `reltol` 1e-9, 1e-8, 1e-7, 1e-6: 13 203, 4 176, 1 319, 433; at a fixed step of 40, 20, 10 fs the estimate is 2.16e-22, 5.4e-23, 1.35e-23 C (HV2: 2.20e-22, 5.50e-23, 1.37e-23). The `ring_oscillator` cells of `hisim_hv1` and `hisim_hv2` failed at the 2 000 000 step budget at `reltol` 1e-9 (ngspice: 70 000 and 136 000 points) and run at 1e-6 on both sides. The step control is not changed without the user's decision. | `TrBdf2::state_lte` (`piperine-analog-solver/src/math/integration.rs`); the `ring_oscillator` cells of `tests/spice/hisim/hisim_hv1` and `hisim_hv2` | M (owner: `analog-optimization`) |
| V45 | A library is built again when a body the design declares itself, or places from the edited file, is written at another line or in a file of another name, though no behaviour changed: the positions of its pins, fault sites and traces, and the top's own name where the top has a body that runs, are in the code and in the table file the code brings in (`include_bytes!`), so they are in the key. A library shared across them would have to read its tables when it is loaded, from a copy of its own for each design (one file loaded twice is one image, and two designs of one process would read the same tables). A comment, a value the code does not hold, and the names of a top and file that declare no body build nothing | `release-051` C1 and C3 | M (owner: `module-libraries`) |
| V46 | A run of a design with a device the analog side computes with (a continuous pin) counts the time of a tick as the product `tick * 1e-15`, one bit off the nearest number for half of all ticks: its `now()`, records, rows and crossings are told so, so that a mixed run still says 5.000000000000001e-7 for 500 ns. A run of a design the discrete side holds alone takes the nearest number. Times a host asks for and records of extern code are the nearest number in both. Past 2^50 ticks (1.1 s at 1 fs) the numbers are half a tick apart and more, so the count of a time told may round to another tick within the spacing of doubles at that time (1 fs to about 9 s, 14 fs at 100 s): a time read from a run and given back as a stop may be that far off, as in 0.5.0. A rounding of that count that undid it was measured and moved the steps of runs with analog devices, so the run counts as 0.5.0 did; a print row and an instant are compared in seconds, within a few units of the last place (`PrintGrid::takes`). Dividing on the analog side was measured (0.5.1) and is not a change of the last bit: every step size is a difference of these times, and the adaptive run takes other steps. Listings of the Book moved by 1e-16 to 1e-5, the record of its buck loop by 2e-5 of the output, a gradient near zero from 2.55e-5 to 1.97e-5, and the optimizations took other paths (V47); dividing for the `now()` of the digital side alone, which the analog operators read, the fast-mode buck took 10697 steps for 10715 | `DigitalPlan::time_of` and `ProtocolOptions::step_seconds` against `TickResolution::seconds_of` | M (owner: `analog-optimization`) |
| V47 | The stop test of an optimization is fragile: a change of one bit of the times of the runs, which moves no result past its tolerance, takes `test tune` of the Book's startup design from `converged` after 416 candidates to `max_iterations` after 484, with `tracking` 0.722 for 0.670; `quick`, `wide` and `slow` end after other numbers of candidates | the Book's optimization chapter, run with the analog side's times divided | M (owner: `analog-optimization`) |
| V48 | In a design with a device the analog side computes with, a timer is armed by the difference `x - now()` of the two numbers, not at the tick nearest `x` (§15 T2), so that past about 1.1 s an `at(x)` or an edge of `every` may fall on a tick beside the nearest one: of the first 24 edges of `every(t0, 1.7u)` beside an RC, 1 at `t0 = 2.0`, 12 at 2.3 and 8 at 4.50359 are one tick off. Arming at the nearest tick moves such runs (the corner of a `transition` too: one of the pinned analog runs moves at 4.50359 s), so it was done for the designs the discrete side holds alone (0.5.1) | `TimerClock::delay` (`runtime/commits.rs`) | S (owner: `analog-optimization`) |
| V49 | **`VdmosSelfHeating`, rare.** The channel law of `Vdmos` has a second solution no transistor has past `1 / lambda` in reverse, where `1 + lambda * vds` is not above 0 and the channel current is reversed. The isothermal `Vdmos` landed on it in ordinary circuits because the limiting of its voltages kept one memory for each direction of the channel; it keeps one for both now, and on the grids measured (P and N channel high and low sides) every operating point is the right one. `VdmosSelfHeating` still reaches it at rare points (2 of 528 measured; 12 A, gate 4.4 V, `lambda = 0.2`), as ngspice does at a neighbouring point; the module warns once an instance there. Near thermal runaway a run may end in an error. A `lambda` whose inverse is past the part's rated voltage avoids it. | `release-051`, size S |
| V50 | In a design the discrete side holds alone a continued run may show an edge one print row later than one go does: an edge whose time is a later number than an earlier stop, by no more than four units in the last place, is not due at that stop, and the row told there keeps its value, while one go takes the edge into that row. It happens often (at 20 s `every(0.1, 0.1)` has its edge at `20.000000000000004`): with `every(0.1, 0.1)` at 43 of 159 stops from 1.2 to 100 s (44 in 0.5.0), and with nine other periods at 21 of 123 stops (19 in 0.5.0). Periods of 0.01, 0.02, 0.05, 0.2 and 0.007 s are affected, by up to 15 ticks, and of 0.3 s (28 edges for 29 at a stop of 8.7 s; by calculation also at 10.2, 11.7 and 13.2 s). 0.5.0 does the same. A told row is not rewritten. Also, a delay past 2^53 ticks (about 9 s) that no number of seconds rounds to is armed with the one before, so that such an edge may come early by less than the spacing of the numbers (14 fs at 100 s) | `PrintGrid::takes`, `TimerClock::delay` | S (owner: `analog-optimization`) |
| V51 | **Limit sites inside a mode branch.** These `std` models keep one limiting memory for each side of a branch on the sign of `vds` (the channel's mode, or the side a junction hangs on), where the C source of ngspice keeps one per voltage from one iterate to the next. A site not run comes back with the value it held when the mode was left, or with 0. By reading, their channel laws take `abs(vds)` in the swapped frame and their junction laws are monotone, so none has the false root that `Vdmos` had: the cost is iterations, a continuation stage or a run that fails, not a wrong answer. Not run. Sites, under `crates/piperine-language/std/spice/`: `mosfet/mos1.msl` 483, 489, 501, 507; `mosfet/mos2.msl` 814, 820, 832, 838; `mosfet/mos6.msl` 535, 541, 553, 559; `bsim/bsim1.msl` 610, 616, 630, 636; `bsim/bsim2.msl` 892, 898, 912, 918; `bsim/bsim3.msl` 2370, 2376, 2385, 2391; `hisim/hisim_hv1.msl` 2656, 2662, 2674, 2677, 2685, 2687, 2693, 2699; `hisim/hisim_hv2.msl` 5781, 5787, 5802, 5804, 5815, 5817, 5820, 5827; `soi/soi3.msl` 1148, 1150, 1162, 1165, 1171, 1178; `soi/bsim3_soi_fd.msl` 2127, 2133 (body only); `soi/bsim4_soi.msl` 5275, 5277, 5292, 5298, 5311, 5317 (junctions only). | `release-060`, size M |

---

## 7. Host surface (Part VIII, §21)

The host runs ten analyses: `op`, `dc`, `ac`, `transient`, `tf`, `pz`, `sens`, `pss`, `noise` and `sp`.

| # | Missing | Spec | Size |
| - | ------- | ---- | ---- |
| H15 | `pss` of a design whose `transition` holds an absolute time (`ramp.t0`, a `D2A` driven by a discrete clock) never closes its digital periodicity (`digital state is not periodic at T`), so a D2A-driven design cannot shoot; the `pss_rc` twin drives the source from `now()` instead. Any digital state that grows with time breaks it too (the stdlib `every` counter rises +2 per period). Needs time-like state marked through lang, IR, plan, transpile and solver; a `now()`-computed edge also lacks a breakpoint, so it needs a step cap. Owner: `periodic-small-signal` (user, 2026-11-18) | §16.3 | M |
| H22 | A gradient through a reaction is a difference of the reaction along the motion of its reads (§23.3.4a), exact to about 1e-10, and no derivative the device states: ABI 1.0 carries no sensitivity lane of a commit. A reaction that carries `IRREVERSIBLE` cannot be called again, so one that writes a real carrier has no gradient (`P0010`). Owner: ABI 1.1 | §23.3.4 | M |
| H23 | No gradient through an `extern "osdi"` instance: a run that asks for one is refused with `E0809` naming the instance (and the model itself does not run yet, L33). Owner: `foreign-models` | §23.3.6, §8.5 | M |
| H24 | A clamp, a corner or a jump within about 1e-7 of the size of a node that a param moves by less than its rounding may be told as one the node stands on: the entry is `P0010`, though the node's own side has a slope. Never a wrong number. The steps of the difference go down to 2.4e-10 of the size. Owner: ABI 1.1 (H22), whose stated derivatives need no difference | §23.3.4a | S |
| H25 | A reaction that commits under an `if` whose level lies within about 1e-6 of the size of such a node (`if v(drain) > 1.5 - 1u { a <- .. }` at 1.5 V) is in doubt: `E0808`, though no change of the param reaches the level. The same `if` as a value of an `emit` has its derivative at 1e-6 and 1e-7. Never a wrong number. Owner: ABI 1.1 (H22) | §23.3 | S |
| H26 | A derivative refuses with `E0459` some code that runs straight on, although the function is known: a tuple whose part is given again after it holds a nested tuple, a function kept in an `Option` or in an array, and a write in an arm that returns. Never a wrong number. Owner: `spec-closure` review | §17.1 | S |

---

## 8. Unproven

None. There is one implementation of every function and of the digital and mixed-signal behaviour, by design (MD-92): what
holds it is ngspice parity, the partials verifier, closed forms, the spec's own expected values and the goldens.

---

## 9. Coverage by spec part

Every rule of the specification has a row in a table of `crates/piperine-conformance/ledger/`, and each row a proof that runs or
an entry of this file. The numbers are the ledger's: the test `ledger::gaps_shares_equal_the_ledger` prints the rows to write here
when they change. `refusable` rules have a proof that a program is accepted and one that a program is refused, `value` rules a proof of
the value they give, a `code` a program that raises it, and a `definition` cites the rules that carry its meaning.

| Table | Items | By class | Behind a gap |
| ----- | ----- | -------- | ------------ |
| `appendices` | 243 | 31 definition, 115 refusable, 97 value | 1 |
| `behavior` | 193 | 25 definition, 69 refusable, 99 value | 1 |
| `carriers` | 100 | 9 definition, 46 refusable, 45 value | 0 |
| `codes` | 192 | 192 code | 2 |
| `execution` | 173 | 2 code, 7 definition, 39 refusable, 125 value | 6 |
| `library_1` | 172 | 25 definition, 31 refusable, 116 value | 1 |
| `library_2` | 208 | 5 definition, 52 refusable, 151 value | 1 |
| `structure` | 161 | 41 definition, 81 refusable, 39 value | 1 |
| `values_1` | 149 | 7 definition, 80 refusable, 62 value | 0 |
| `values_2` | 141 | 15 definition, 89 refusable, 37 value | 4 |

`values_1` is §1 and §2, `values_2` §3, `carriers` §4 to §7, `structure` §8 and §9, `behavior` §11 to §14, `execution` §15 to §21,
`library_1` §22 and its first sections, `library_2` the rest of §22 and §23, `appendices` the appendices, and `codes` the diagnostics. The gaps a table cites are its `gap:` proofs.

---

## 10. Reference lists

**Error codes of the spec that no source file mentions (2 of 189).** A code counts as mentioned when it is spelled
outside a comment in `crates/*/src` (a literal, or an enum variant's `as_str`); `E0375` left the spec with the implicit params (generics phase D, T94), `E0702` left the list when T45 raised it, and `E0203` and `E0225` when `resolved-nets` raised them, and `E0458` when `spice-models` T87 raised it, and `E0371`, `E0372`, `E0373` and `E0374` when `mcu-cosim` raised them (the ABI string, the `#[link]` and its library, the match with the descriptor and the ports of an extern module). `E0440` is retired (T182, amendment A1) and has no row in the specification's tables: `!` on an `Event` and `bool && Event` outside a guard and a reaction body are `E0180` naming the missing impl. `E0444` (a `cross` tolerance later than `param`, §13 rule 21) is written by spec-closure T205, named by the position table (`types/stage/positions.rs`, row 5) and raised by T228; `E0122` left the spec when spec-closure T213 retired it. `E0503`, `E0504`, `E0505`, `E0507` and `E0508` are
raised: they are the variants of `RunCode` (`piperine-analog-solver/src/error.rs`). `E0803` to `E0806` are raised
by `session.rs` and `host.rs`; `E0701` is retired (T55): the width mismatch of `cast` is the `E0127` of its `where`, raised by the elaborator.
`E0123 E0124`

**Entries of the previous file that changed.**

- "A derived child param is not re-derived … no host can `set` yet": the second half stopped
  being true with `msl-cli` (`--param`, `dc --sweep`). It was S2, closed by `host-ii` (a `set` recomputes the derived params, MD-69).
- "An MSL local named like an MSL function makes the generated Rust fail to compile": the type
  checker stops it first (`types/call.rs:54`, there since `295b5ab8`); closed by `params-and-io` as `E0180` (L20).
- `examples/buck/GAPS.md` G3 (a method on a carrier left unresolved) was already closed by
  `msl-digital`: it is a `P0001` naming the method (L15, since closed).

**Clusters one feature would close.** Sizes are rough; the order is the user's.

| Cluster | Closes | Size |
| ------- | ------ | ---- |
| Analog structure (delivered, MD-71) | nothing open (L40 closed by `generics` phase E: the stdlib `idt` and `Water` run) | S |
| Analog operators (delivered, MD-82) | L43, L44, L45, L47, L49, L60, H2 (`Noise`), U7, L72 | M to L |
| Composite values | phase C closed L24 (arrays of carriers, MD-79); phase D (number widths) follows | L |
| Generics and generation (delivered, phases A to E: L4, L7, L8, L9, L29, L30, L31, L32, L40, L77, L88, L89, X6; S3 closed) | nothing open (L89, a param of an array of templates, closed by phase E T121) | S |
| Resolved nets and bundles (delivered) | nothing open (L25, bundles, closed by `resolved-nets-bundles`; the nets of §22.3 run) | L |
| Unknown semantics (delivered) | nothing open (L18 and L19 closed by `unknown-semantics`; L51, L52 and L53 by `unknown-semantics-events`; S6, S8 and G6 closed by `explicit-unknowns`; its phase B delivered `Logic<N>`, `logic` and `matches_bits`, L68) | L |
| Host II and III (delivered by `host-ii`, `python-host` and `host-iii`) | nothing open (H1, H6, H19 and B4 closed) | L |
| Speed | V13, V16, PSS on the device ABI | L |
| Foreign models | L12, L33 (`extern "osdi"`; `extern "cosim"` delivered by `mcu-cosim`) | L |
| Language server | B3 | M, deferred |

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
