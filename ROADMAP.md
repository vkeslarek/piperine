# ROADMAP.md — Piperine

**Rewritten 2026-11-21.** Forward-looking only: what is in development, what waits and in what
order. Delivery history lives in git, `.specs/STATE.md` and each feature's `verification.md`;
open defects live in `GAPS.md`.

Rules that hold for every item: **fail loud** (what the toolchain cannot do is a named error,
never a silent no-op); **code follows the spec** (a divergence is a defect, not a documented
state); **ngspice parity first** (twins under the single `ToleranceContract`; tolerances are
never retuned).

---

## North star

Piperine is one language and one toolchain for mixed-signal design: MSL describes the circuit
— analog, digital and the boundary between them — and the same project checks, builds, runs,
tests and verifies through the `piperine` command line and the `piperine-api` Rust library, on a
native solver cross-validated against ngspice.

---

## Development pool

Each feature lives in `.specs/features/<name>/`. Up to three lanes run at a time, each with its
own worktree and target directory. Implementation on Sonnet, verification on Opus, planning on
Opus or Fable; a feature merges to `main` and upstream when its verifier passes.

### In flight

| Feature | What it delivers | Progress | Lane |
| --- | --- | --- | --- |
| `composite-values` (+ `value-semantics`, MD-76) | Structs, tuples, payload enums, arrays and ranges, `Option` of aggregates, iterators (Appendix H.5–H.7), `normal`; value semantics: no borrows, moves, `Clone` or `Copy`, every `let` reassignable (`E0903`, `E0161`) | B1–B10 done (T1 to T63, MD-79); phase C (arrays of carriers) delivered T64 to T90; then verifier, merge | C |
| `explicit-unknowns` B1–B3 | The spec and Book amendment of the explicit model (MD-78): no hidden known flag, `Logic`, `Option`, `Default`, traits as capabilities, `Resolve<X, V>` on natures, strengths, the ABI without known bytes | done on the branch; user reads the Book, then Opus verifier and merge to `main` ahead of the code | A |

### Waiting, in order (all unblock when `composite-values` merges)

| # | Feature | What is left | Waits on |
| --- | --- | --- | --- |
| 1 | `explicit-unknowns` phase A (B4–B7) | No hidden known flag: values are what their type says, `Default` decides whether a carrier may start without a value (`E0187`), `analog` reads binary carriers directly, the ABI without known bytes (still major 1), `E0511`; the spec and Book amendment (B1–B3) merges to `main` first (MD-78, user 2026-11-21) | composite-values |
| 2 | `generics` | Generic structs, enums, functions and traits, const generics, `Fn` values (phases A to C delivered: L4, L7, L8, L9, L30, L31, X6 and S3 closed; phase D delivered: L29 and L32 closed; L78 to L80, found by the phase D verification, closed by its fix round 2, which found L81; phase E delivered: L40, L58's generics group, L77, L88 and L89 closed; left: nothing; the wrap of `idtmod`, S9, closed by `fix/idtmod-wrap`); tasks amended for value semantics and explicit unknowns (`impl` on natures) | explicit-unknowns A |
| 2C | `generics` phase C (`tasks-c.md`, T53–T82 plus T116 and T117, batches B9–B13; generic modules and generation behind an interim gate until T71/T77/T80, amendment 2026-11-23) | L70, then `cast`/`same` compiled from `std/values.msl` (moved from `explicit-unknowns` T48, user 2026-11-23), then GN-32 (`encode`/`decode` of every layout, generic hand-written `Repr`, default levels: L69, L70); then generic modules (S3), placement inference, `Short`, structural params, generation `for`/`if` in a body and a `digital` block, recursion by generation, the ladder (L30, L31); flips digital#26, cheatsheet#2, cheatsheet#3, core-std#8, modules#1, #2, #6, #8 and their claims | B9: nothing (may start now); B10 on: `composite-values` phase C on `main` |
| 2D | `generics` phase D (`tasks-d.md`, T83–T102, batches B14–B16) | Templates as values, placement through a template or a binning function, `Fn(P)` bounds, trait impls on module types (the swappable MOSFET; `E0130` leaves the spec), L32; `temperature()` (core) and `multiplicity()` (a stdlib MSL function over `simparam("multiplicity")`, with `DEFAULT_MULTIPLICITY = 1.0`; no core row, no `--multiplicity` key, no `E0802`, no IR/ABI read — user decision 2026-11-23: "É, melhor voltar Option") as `Option<f64>` run settings the model reads, no implicit params (user decision 2026-11-23, L29); T99–T101 need `analog-operators`' `simparam -> Option<f64>` on `main`; flips modules#12 and modules~1faf8c12; `resolved-nets-bundles` owns modules#10 and cheatsheet#8; one multiplicity per run, an instance combines its own `m` param as `m.or(multiplicity()).unwrap_or(DEFAULT_MULTIPLICITY)` (user 2026-11-23) | generics C; delivered: templates and `Fn(P)` bounds (B14 and B15, T83–T93, L32 closed) and the run settings `temperature()` and `multiplicity()` (B16 (T94–T102), L29 closed); the verification's fix round 1 added `inst.name` in the placing module, templates of generic modules and a module `impl` through the bound, and left L78 to L80 to `spec-closure`; fix round 2 closed L80 (a param default reads the params before it, §8.1.16) and L79 (the type `Name<G>` of a template carries its arguments, §8.4.3) and L78 (an item of a child placed through a template read as a value, §8.4.8), and found L81 (a `let` over the solve or a carrier of a child's child) for `spec-closure`. |
| 2E | `generics` phase E (`tasks-e.md`, T103–T120, batches B17–B18; delivered) | The L58 generics group against §22 (`merge` struck, MD-78), `std` under the whole-model check; closes the feature (`checks.md`, Verifier) | generics D, `analog-operators` B4–B7 (user 2026-11-23) |
| 3 | `explicit-unknowns` phase B (B8) | Operator traits, `Logic<N>` from source in `std/logic.msl` (L68: `Logic`, `logic`, `matches_bits`) | generics A |
| 4 | `analog-operators` | Delivered, B1–B7 (MD-82): `ddx`, `delay`, `simparam(name) -> Option<f64>` (no run `tnom`: a per-instance model param, user 2026-11-23), `noise`, `white_noise` and `flicker_noise` with the noise analysis (per-source totals, `onoise`/`inoise`, the `noise` run and `--analysis noise`), `emit!` in `analog` as traces, and the retaken step that makes `slew` limit an ideal step (L43–L45, L47, L49, L60, U7 closed; L72 found and closed); the ngspice twins `delay_tline`, `noise_rc`, `noise_diode`, `tnom_res` agree, `noise_switch` is held to its closed form (ngspice reads a closed switch as open in `.noise`) | composite-values |
| 5 | `unknown-semantics-events` | Delivered, B1–B5 (MD-74): `settle`, held settle commits, events read as `bool` (`Pfd3`), `limexp`, the Book's clipper and buck, functions that return `Event` (L51, L52, L53 closed) | generics A–B |
| 6 | `params-and-io` | Delivered, B1–B6 (MD-75): the host's node sources, integer, enum (payload enums included) and `Option` params, `E0122`, `parse_table`, `parse_hex`, `table_model`; B5–B6 ran on composite-values and explicit-unknowns A | composite-values, explicit-unknowns A |
| 7 | `resolved-nets` | **Delivered** (MD-83): `Resolve<X, V>` as a capability of a nature, `Strength` (five levels), `Driven`, `strongest`, `Pullup`, `Pulldown`, `Keeper`, `Tribuf`, `Tran`, `Tgate`, `Bidir`; `E0220`, `E0225`, `E0511`; a parent drives a child's `pub` resolved signal; the Book's net rows run (L21, L22, L23 and the net group of L58 closed; L71 the host's `Logic` pattern) | generics, explicit-unknowns B |
| 8 | `resolved-nets-bundles` | B2 and later: connecting and resolving bundles (L25) | resolved-nets |
| 9 | `code-clarity` (**delivered**, MD-85; awaiting the user's review and merge) | Readability and structure refactor under the seven cleanliness rules, CC-11 included (no language special cases: builtins declared in the MSL prelude), and the split of the three oversized `pom/{resolve,reflect,lower}/mod.rs`; a Fable inventory first | items 1–8 |
| 10 | `composite-values` phase D | Number widths (L13, CV-29 to CV-33): `f32` as Rust's, `f16` and `f128` correctly rounded in every operation and H.2 method (user Q4 (a), 2026-11-23), integers of any width; the leaf crate `piperine-numbers` embedded as runtime source. Delivered (2026-11-23): `design-d.md`, `tasks-d.md` (T91 to T126, batches D1 to D6); a `Logic<N>` of more than 64 levels runs | composite-values phase C (D4 to D6 only) |
| 11 | `spec-closure` (**item 13**) | Fable closure of spec ↔ implementation; G1, G2, G4, G5, X2, H13 (X1 closed by `fix/idtmod-wrap`), the discrepancies logged during the run, and the sweep of the refusal table (`crates/piperine-language/src/refusal/forms.rs`): it gives every `Unswept` form an owner and ends with none (`tests/support/unswept_count.txt` reaches 0); S9 of `findings.md` (the arithmetic operator traits `Add`, `Sub`, `Mul`, `Div`, `Rem`, `Neg`, which no code-clarity task took); the open items of `code-clarity`'s Handoff for the user's review: the four carrier methods `changed`/`prev`/`others`/`inflow` kept as `BUILTINS` rows (design.md "Decisions of T112" 7), the spelling allowance (47 comparisons in 22 files), the two CC-04 golden exceptions of findings.md §1.2 | code-clarity, composite-values phase D, and **no Book listing still refused by a feature** (below) |

`unknown-semantics-per-level` is **dropped**: explicit unknowns replace per-level flags (user, 2026-11-21).

**Every Book listing runs before item 13** (user, 2026-11-21: "as listagens que não rodam precisam rodar [...] Tem que colocar em alguma feature ANTES do spec closure"). A listing that cannot run yet is a `refused` row of `tests/book/inventory.tsv` (or an `unraised` claim) with a `GAPS.md` §11 row naming the feature that makes it run, and its test asserts today's refusal, so it fails "now runs" the day it runs. Each owning feature's closing task flips its rows; a feature does not close with one of its listings still refused. `spec-closure` does not start while any row is owned by a feature of this table. The owners of the rows the explicit-unknowns amendment left refused:

| Listings | Refused today with | Made to run by |
| --- | --- | --- |
| welcome#17, analog#13, modules#9, mixed#12, mixed#14, mixed#18, values#25 (`analog` reads a discrete carrier directly) | `E0150` | `explicit-unknowns` phase A (T20, closed by T40) |
| The `E0187` and `Default` initial-value sentences of the values chapter | not raised | `explicit-unknowns` phase A (T21, T22, T30) |
| values#18 (`Option` as a carried type) | `E0112` | `explicit-unknowns` phase A |
| values#22 and the other `Logic<4>` listings | `P0001` | `explicit-unknowns` phase B (T48) |

**The automatic run stops after item 13** for the user's review of the closure, the spec and the
code (user, 2026-11-18 and 2026-11-21).

### After the review

**V1 order after the code-clarity review** (user, 2026-11-29; host improvements moved after `spec-closure` + `conformance` by the user, 2026-12-07: core, performance and completeness first, then the rest; `python-host` went early only as a task off the core):

1. `code-clarity` (delivered: every task T1–T155 done, the `///` tasks included), then the user's review
2. `resolved-nets-bundles` (required for v1)
3. `device-abi-simplification` (merged 2026-12-08)
4. `digital-performance` ("super importante"; verification, then delivered once merged)
5. `interpreter-removal` (a design is always compiled: the interpreter crate, `--backend` and the choice of a backend leave every layer, MD-92; user, 2026-12-10, right after `digital-performance`)
6. `spice-models` phase 0 (the `alias` amendment; **delivered**: `alias` in the language, the library's place in `std::spice`, the parity scaffold and gates, the scale spike T17 and the capability fixtures T18; `GAPS.md` §4.9 lists what is not provided) and phase 9 (**delivered**: `convolve`, capability N3; its three open rows L101 to L103 are tasks T149 to T151, before phase 10) — the parts that touch the language, ABI and solver
7. `front-end-scaling` (**done** on `feature/front-end-scaling`, T1 to T41; the final verification T42 and the Verifier before the merge): the compile path is linear from 1 000 to 1 000 000 elements (100 000 cold in at most 13.7 s, `grid1000000` in 15 s, `flops1000000` in 86 s), GAPS V19 closed; FS-P6 amended to 16 GiB on the 24 GB laptop (user, 2026-12-11: "Ajustar ao laptop de 24 GB"), the memory back to 5 GiB is `front-end-memory`; its phase 7, the work named `compact-model-scale`, compiles a compact model of 900 params and 3 000 `let`s in 39 s of `rustc` and 840 MiB (GAPS V27 to V30 closed)
8. **`spec-closure` + `conformance`** (conformance is "muito importante"; its device twins, U1, are done by `spice-models`' parity) — after this the language and the core are closed Then `analog-optimization` (item 21), before anything else (user, 2026-12-28).
9. host improvements: `host-iii`, `host-analyses`, `sweeps-montecarlo-optimization`, `gradients`, `live-param-defaults`
10. `spice-models`, the rest (library MSL and parity only, no core change); refined 2026-12-10 (`.specs/features/spice-models/tasks.md`, "Needs from spec-closure"): the oracle (T153), the walker (T154, T155), the capacitors, sources, controlled sources, inductors, waveforms, behavioural sources and the lossless line run now; the resistor and every noisy model wait for SC1, every reported quantity for SC2 and SC3, `txl` and `cpl` for SC4, HICUM and HiSIM for SC5; the phases from the junction functions on wait for F1; phases 11 to 16 (BSIM1 to BSIM4, VBIC, HICUM, the SOI models, HiSIM) no longer wait for F2: phase 7 of `front-end-scaling` compiles the compact model (GAPS V27 to V30 closed) once it is on `main`
11. `design-attributes` — declared, typed attributes on modules, ports and fields, reflected in the POM (device vs convenience modules, schematic symbols and pins, later PCB layout); idea in `.specs/features/design-attributes/idea.md` (user, 2026-11-29)
12. `device-plugins` + `cli-packages` (packages extend the tooling, as in Rust)
13. `foreign-models`
14. `python-host` (delivered 2026-12-06)
15. `lang-server`
16. `book-excellence` — the whole Book reviewed until it earns "excellent": didactic and precise, an internal arc (each chapter knows where it comes from and where it goes), organised around what one does with the language and not only the language itself; idea in `.specs/features/book-excellence/idea.md` (user, 2026-12-07)
17. `mcu-toolkit`: grows `piperine-mcu` and `std::mcu` out of the `mcu-cosim` proof of concept into an MCU integration kit (user, 2026-12-21: "o std::mcu vai ser bem alterado até o final"); then `arduino-simulator` and `esp32-simulator` on top of it
18. `kicad-plugin` — after the emulators (user, 2026-12-12): a design becomes a KiCad project through a package outside the core (`piperine kicad`); symbol and footprint are separate attributes from `design-attributes`, attachable by external packages and overridden per instance; a beautiful schematic is a goal; idea in `.specs/features/kicad-plugin/idea.md`
19. `pss-improvements` — last (user, 2026-12-23): the PSS and optimization start from an averaged or an earlier solution instead of the operating point; idea in `.specs/features/pss-improvements/idea.md`
20. `harmonic-balance` — after everything above (user, 2026-12-27): the periodic steady state found in the frequency domain, beside the shooting PSS; wanted by the Volterine schematic editor
21. `analog-optimization` — **moved: next, right after `spec-closure`** (user, 2026-12-28), before the module libraries; being refined. What `spec-closure` left open when its scope was frozen, the time of a whole run first (100 BSIM4: 8.9 s against 0.06 s in ngspice); `.specs/features/analog-optimization/idea.md`

Not in v1: `periodic-small-signal`, `surrogate-models`, real-time streams / GUI (after the core and plugins).

| Feature | What it delivers | State |
| --- | --- | --- |
| `transient-performance` | Faster transients: only observable landings, the tested landing and jump steps, stamps reused, no instant at an idle step, T25's tick epoch. The buck's start went from 804 136 steps / 151.9 s to 210 188 / ~27 s | **delivered** — verified (round 4) and merged (user, 2026-11-22) |
| `digital-performance` | A digital-only run in bounded memory, no quadratic paths, an allocation-free call, work proportional to activity; last, the whole digital circuit of a compiled unit evaluated in topological order over a flat state until it converges (Verilator-style). Measured today: 175x (counter) to 560 000x (10 000 flops) behind Verilator; memory grows with run length | implemented on `feature/digital-performance-refine` (T1 to T66: the bench of record, bounded memory, no quadratic path, an allocation-free call, work proportional to activity, fused domains, the mode of a domain); the run of record (T67) and the documents (T68) are written, in verification before the merge (T69 the final gate, T74 the review). Against the post-ABI baseline: 2.2x to 4.3x on the small cases, 57x to 5 300x on the wide ones; the slope is within 0.04 of Verilator's on flops and pipeline; the small cases stay about 70x to 100x behind Verilator (GAPS V24); `DP-P3.3 dpwm`, which failed in the run of record (GAPS V26), passes since its fix (a fused commit's long bytes in a kept buffer) |
| `interpreter-removal` | A design is always compiled: the interpreter crate, its differential tests, `--backend`, `PIPERINE_BACKEND`, the `backend` run key and keyword, `RuntimeSelection` and every comment that names a second backend are gone; the hole (no second implementation to compare bit for bit) is GAPS U9 | implemented on `feature/interpreter-removal-exec` (T1 to T40); the full gate (T41) and the Book review (T42) before the merge |
| `fusion-widening` | Fusion beyond its first cut: the exclusions of GAPS V20, V21, V22, V23, a `TooSmall` threshold that leaves tiny domains unfused (V24), the fixed cost of a run (V25) and the residual of the fused `flops10000` against `digital-performance` T23 (V33, about 7 % alone at `front-end-scaling` T31). It owns the 1 000 000 generated case `genflops1000000` of `compile_bench` (moved from `front-end-scaling` FS-P6 by its amendment A18, 2026-12-11): an array of carriers fusion leaves out is bound one device per flop, 9.2 kB per element at the bind, a 13.6 GB group peak (killed at 5 GiB, `profile-1m.md`); its gates are FS-P6.1 to FS-P6.5 of `front-end-scaling` on that case | after v1 (named by `digital-performance`) |
| `front-end-scaling` | The front end's quadratic compile time (`Design::impls_of`, GAPS V19), so designs up to about 1 million digital elements compile; and, as its phase 7, a compact model (900 params, an `analog` block of thousands of `let`s) elaborated, planned, printed and compiled in bounded time and memory: the generated block as one generic function `rustc` cannot build in 17 GB, a body `let` lowered again at each read, two quadratic passes (found by `spice-models` T17, `spike.md`). There is no separate `compact-model-scale` feature | **done** on `feature/front-end-scaling` (T1 to T41; T42 and the Verifier before the merge): V19 and V27 to V30 closed; FS-P6 amended to 16 GiB on the 24 GB laptop (user, 2026-12-11), its memory left to `front-end-memory`, `genflops1000000` to `fusion-widening`; `spice-models` phases 11 to 16 no longer wait |
| `front-end-memory` | The memory of a 1 000 000-element open back to the 5 GiB group and 3 KiB per element `front-end-scaling` first asked (its FS-P6 was amended to 16 GiB and a measured 7 168 bytes per element on the 24 GB laptop, A18, user 2026-12-11: "Ajustar ao laptop de 24 GB"). Measured (`.specs/features/front-end-scaling/{memory.md,profile-1m.md,gains.md}`): `flops1000000` peaks at 10.5 GB of group memory (killed in the load at 5 GiB) and keeps 6 845 resident bytes per element, `grid1000000` keeps 4 227; the holders are M4, the syntax tree and the arenas the POM keeps (5.6 kB per element of `flops` after the load; the load peaks at 6.3 GB, the check at 7.0 GB, the elaboration at 8.4 GB with the `Design` and the `Ir` together), M5, the bound circuit (1.8 kB per element of `grid` fused), `rustc` on the table (3.06 GB on the 150 MB table of `flops`, 20 bytes per table byte; the side file of `front-end-scaling` design §6.5 is the alternative) and the pages glibc keeps after a stage frees them. Candidates: a smaller syntax tree or one the POM does not keep whole, the `Design` dropped by stage after the elaboration, a parse that streams, the table handed to the library instead of compiled in (a user decision, it changes what a library is). Also the costs `front-end-scaling` measured and left (T40, GAPS V31 and V32): 0.32 s of `rustc` per distinct module definition (`modules10000` over 13 GiB in the build), and the analog compile, whose source grows 113 bytes per resistor and whose bind is super-linear (0.052 s at 1 000, 0.984 s at 10 000 resistors) Also a measurement to redo, not a gap (user, 2026-12-11: "Meu, dá skip nesses testes gigantes..."): the 100 000-element bench cases against Verilator (`Run benchheavy`: DP-P2.3 and DP-P5.11 at 100 000; the twin of `chain100000` does not verilate within 13 GiB) and the 1 000 000-element FS-P6 gates (`Run compilemillion`) are opt-in and outside every gate; their figures are in `gains.md` | after `front-end-scaling` (named by its amendment, 2026-12-11) |
| `host-iii` | `force`, `release`, waits for an event, continued transients (H1, H6) | spec |
| `device-abi-simplification` | The device ABI rewritten in place as a specification of record (`docs/abi/`): nine kinds of thing and four catalogues, a typed authoring surface, the device-authoring attributes (`piperine-abi-macros`), the seam's names, two Book chapters; the version stays `piperine_abi_1` 1.0 | merged to `main` 2026-12-08 (tag `device-abi-simplification-base` marks its base); the specification is published as an artifact beside the Book and the language specification |
| `host-analyses` | S-parameters, Fourier, distortion, operating-point variables (H2) | spec |
| `live-param-defaults` | A param default recomputed on a host `set` of the param it reads (via `Params`/`Derive`, MD-69), so that param stays live — relaxes `E0803`; option 2 of the 2026-11-24 structural-param decision | spec (user, 2026-11-24) |
| `sweeps-montecarlo-optimization` | Multi-axis sweeps, Monte Carlo, optimization (H2, H7) | spec |
| `gradients` | Adjoint gradients (H8, `E0807`–`E0809`). It receives SM-18 AC 6 of `spec-closure` (the sensitivity of `last_accepted(x)` along a transient trajectory is that of `x` at the previous accepted point) and ABI §6.1.2 rule 4 | spec |
| `cli-packages` | Packages from the command line (H10) | spec |
| `conformance` | The galleries and conformance on the compiled backend (U1, U2, U4, U6, U8, U9) | spec |
| `foreign-models` | Foreign and OSDI models, linking (L12, L33); writes its own Book chapter and listings | spec |
| `multi-rate` | Digital edges that do not cut analog steps (V12) | delivered by `transient-performance` (landings only where something observable happens: `59be2e5c`; no instant at an idle step: `c8569a22`) |
| `surrogate-models` | Averaged or surrogate models for long runs (V13) | spec; later (user) |
| `periodic-small-signal` | Small-signal analyses over the periodic steady state (V16) | spec |
| `ngspice-models` | The ngspice device models in the MSL standard library — same names, params and equations, each with a parity twin — so a SPICE user moves over easily | **idea only**; well after the rest (user, 2026-11-21) |
| `device-plugins` | A plugin scheme for devices not written in MSL: a separately built library implementing the device ABI, in its own repository and package (licence boundary: a GPL plugin is fine beside MIT Piperine), placed from MSL through `extern "cosim"` / `#[link]` and loaded via Session/CLI | idea in `.specs/features/device-plugins/idea.md`; **much later** (user, 2026-11-24) |
| `arduino-simulator` | An Arduino / AVR firmware co-simulated with the circuit: our own Rust AVR core (based on avr8js, MIT; per-core facts distilled from datasheets and simavr), pins through the device ABI, ADC/UART/interrupts | discussion + proof of concept in `.specs/features/arduino-simulator/discussion.md`; **depends on `device-plugins`**; **much later** (user, 2026-11-24: "coloca lá para depois, bem depois") |
| `kicad-plugin` | A Piperine design as a KiCad project, by an external package (`piperine-kicad` on `PATH`, own licence): `.kicad_sch` with `Sim.*` fields, symbol and footprint as separate `design-attributes` attributes (an external package attaches them; an instance overrides), CC0 footprints from its own IPC-7351 generator, a beautiful placed-and-routed schematic | idea in `.specs/features/kicad-plugin/idea.md`; depends on `design-attributes` and `cli-packages`; **last**, after the emulators (user, 2026-12-12) |
| `mcu-toolkit` | Three layers over `extern "cosim"`: (1) native firmware on `embedded-hal`, with peripherals as protocols on the pins (UART, SPI, I²C), timers and interrupts, an ADC with an acquisition, noise and INL model; (2) chips described in MSL over the same core (pin map, ADC count and resolution, vref, pad limits), no Rust per chip; (3) ISA emulators (simavr, QEMU, Renode) wrapped as `cosim` devices running the real binary. It owns the user's review of every `mcu-cosim` **PARA REVISÃO** mark (Part III §8.5.9–§8.5.11, Part VII §22.14, ABI §1.6 and §11.5, spec amendments A1–A7) and the Spec, ABI and Book artifact republish (`mcu-cosim` T50, moved here by the user, 2026-12-21); also a firmware out of process, so a firmware that spins without a HAL call can be stopped (`mcu-cosim` A7), and a process-wide count of detached threads | after `mcu-cosim`; before `arduino-simulator` and `esp32-simulator` (user, 2026-12-21) |
| `esp32-simulator` | An ESP32 firmware co-simulated with the circuit through Renode (MIT, to confirm; QEMU fork as the alternative) behind a device plugin: GPIO, LEDC, ADC, DAC, UART; pull-on-read sync with validity windows | idea in `.specs/features/esp32-simulator/idea.md`; **depends on `device-plugins`**; **much later** (user, 2026-11-24) |
| `python-host` | The Python host over the current host library: `piperine` package, `piperine py init`, typed tables and failures, a mapping gate to the Rust host. `host-iii` capabilities (force/release, waits, `run_until`, continuations) stay deferred | delivered on `feature/python-host` for the current host (B4 current-host part); the `host-iii` Python counterpart follows `host-iii` (PYH-16) |
| `book-excellence` | The whole Book reviewed by Fable against a rubric for "excellent": didactic and precise, a coherent arc, task-first (what one does with Piperine) with the language taught along the way; every listing still held by a test | idea in `.specs/features/book-excellence/idea.md`; after `lang-server` (user, 2026-12-07) |
| `pss-improvements` | A start state for expensive analyses (capacitor voltages, inductor currents, discrete registers), taken from an averaged model or from an earlier point's solution, so the PSS and each optimization point begin near their answer | idea in `.specs/features/pss-improvements/idea.md`; last (user, 2026-12-23) |
| `harmonic-balance` | Harmonic balance: the periodic steady state of circuits driven by one or more tones, solved in the frequency domain, for circuits whose time constants are far longer than a period and for intermodulation | **idea only**; the end of the queue (user, 2026-12-27) |
| `analog-optimization` | What `spec-closure` left open at its freeze: the speed of HiSIM2 and the coupled lines, convergence and accuracy cases, two diagnoses, the long test target | list in `.specs/features/analog-optimization/idea.md`; **next, right after `spec-closure`** (user, 2026-12-28) |
| `lang-server` | The language server, rebuilt on the POM's reflection (the old crate and the VS Code extension were removed by `code-clarity`) | last (user) |

---

## Decisions waiting for the user

Logged during the unattended run; presented at the item 13 review.

| Topic | Question |
| --- | --- |
| Resolved nets | The `driving` field in the device ABI |
| Unknowns per level | The per-level known-byte asserts in the buck; the `f64` mask |
| Spec §13 | D2 |
| Book | The clipper twin |
| Buck example | Brown-out OVP, start-up peak iL 1.78 A, the 12 → 9 V ramp of 236 µs |
| Elaboration | A child's node connected to another placement (`P0001`) is a lowering gap, not a spec rule: close it, or spec it |
