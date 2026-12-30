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

## Order of work

Each feature lives in `.specs/features/<name>/`. Implementation on Sonnet, verification on Opus, specification on Fable; a
feature merges to `main` when its verifier passes and the gate is green. The order below is the user's of 2026-12-29: first
merge and test what is already written, then build what is specified and approved, last specify the rest. v0.5.0 is closed: it
holds `live-and-fast`, the repairs of the periodic steady state, the planning time of large digital designs and the polish of
the messages, and nothing below changes it.

### 1. Written: merge, verify, close

| # | Feature | Where the code is | What is left |
| --- | --- | --- | --- |
| 1 | `cli-packages` | `main` | verified (PASS); the ledger of its tasks and its rows here |
| 2 | `host-iii`, `host-analyses` | `main` | the verifier's verdict on each criterion, then the repairs |
| 3 | `sweeps-montecarlo-optimization` | `main` | the same |
| 4 | `gradients` | `main` | the same |
| 5 | `conformance` | `main` | the same; its questions A to D |
| 6 | `spice-models`, the rest | `main` | the count of what is proven against `tasks.md`, the verdicts of the phases after 8 |
| 7 | `live-param-defaults` | `live-defaults-join` | the join with `main` (it stopped on 2026-12-25), the approval of its rules, the verdict |
| 8 | `mcu-toolkit` | `mcu/join` | the join with `main` (it stopped on 2026-12-25; 33 000 lines), the verdict |
| 9 | `book-excellence` | `book-excellence/join` | read and approved; brought up to v0.5.0, then shown where it changed |

### 2. Approved: build

| # | Feature | What it delivers |
| --- | --- | --- |
| 10 | `analog-optimization` | the time of a whole run, convergence and accuracy cases (54 tasks) |
| 11 | `module-libraries` | each module compiled once and reused by every design; the models shipped compiled |
| 12 | `source-edits` | the bridge from the POM back to the source: an edit of the model is the smallest edit of the text (13 tasks) |

### 3. Not approved yet, in the order the Volterine editor needs them

What makes the first version of the editor's own modules comes first (user, 2026-12-29). They are refined with the user after
v0.5.0 and Volterine 0.1.0 are out.

| # | Feature | What it delivers | State |
| --- | --- | --- | --- |
| 13 | `design-attributes` | attributes that a tool reads: `#[Component(...)]`, a symbol, a description; `std` marked from outside | specified; questions N1 to N5 |
| 14 | `lang-server` | the language server, on the reflection of the POM | to be specified again |
| 15 | `pss-improvements` | the periodic steady state with less work | specified; seven questions |
| 16 | `device-plugins` | devices not written in MSL, from a separately built library | an idea |

The list of v0.6 ends here (user, 2026-12-29). `loop-stability` is not for now, and the other ideas under `.specs/features/` are not
planned.

### v0.6: what the Volterine editor waits for

`design-attributes` (symbols and descriptions on modules, `std` marked from outside), `source-edits` (a drawing that changes the
source, and a source that changes the drawing), `module-libraries` (an edit builds one module), `cli-packages` (its library as a
package), `live-param-defaults` (a value changes without a build) and `lang-server` (the code editor).

| Feature | What it delivers | State |
| --- | --- | --- |
| `transient-performance` | Faster transients: only observable landings, the tested landing and jump steps, stamps reused, no instant at an idle step, T25's tick epoch. The buck's start went from 804 136 steps / 151.9 s to 210 188 / ~27 s | **delivered** — verified (round 4) and merged (user, 2026-11-22) |
| `digital-performance` | A digital-only run in bounded memory, no quadratic paths, an allocation-free call, work proportional to activity; last, the whole digital circuit of a compiled unit evaluated in topological order over a flat state until it converges (Verilator-style). Measured today: 175x (counter) to 560 000x (10 000 flops) behind Verilator; memory grows with run length | implemented on `feature/digital-performance-refine` (T1 to T66: the bench of record, bounded memory, no quadratic path, an allocation-free call, work proportional to activity, fused domains, the mode of a domain); the run of record (T67) and the documents (T68) are written, in verification before the merge (T69 the final gate, T74 the review). Against the post-ABI baseline: 2.2x to 4.3x on the small cases, 57x to 5 300x on the wide ones; the slope is within 0.04 of Verilator's on flops and pipeline; the small cases stay about 70x to 100x behind Verilator (GAPS V24); `DP-P3.3 dpwm`, which failed in the run of record (GAPS V26), passes since its fix (a fused commit's long bytes in a kept buffer) |
| `interpreter-removal` | A design is always compiled: the interpreter crate, its differential tests, `--backend`, `PIPERINE_BACKEND`, the `backend` run key and keyword, `RuntimeSelection` and every comment that names a second backend are gone; the hole (no second implementation to compare bit for bit) is GAPS U9 | implemented on `feature/interpreter-removal-exec` (T1 to T40); the full gate (T41) and the Book review (T42) before the merge |
| `fusion-widening` | Fusion beyond its first cut: the exclusions of GAPS V20, V21, V22, V23, a `TooSmall` threshold that leaves tiny domains unfused (V24), the fixed cost of a run (V25) and the residual of the fused `flops10000` against `digital-performance` T23 (V33, about 7 % alone at `front-end-scaling` T31). It owns the 1 000 000 generated case `genflops1000000` of `compile_bench` (moved from `front-end-scaling` FS-P6 by its amendment A18, 2026-12-11): an array of carriers fusion leaves out is bound one device per flop, 9.2 kB per element at the bind, a 13.6 GB group peak (killed at 5 GiB, `profile-1m.md`); its gates are FS-P6.1 to FS-P6.5 of `front-end-scaling` on that case | after v1 (named by `digital-performance`) |
| `front-end-scaling` | The front end's quadratic compile time (`Design::impls_of`, GAPS V19), so designs up to about 1 million digital elements compile; and, as its phase 7, a compact model (900 params, an `analog` block of thousands of `let`s) elaborated, planned, printed and compiled in bounded time and memory: the generated block as one generic function `rustc` cannot build in 17 GB, a body `let` lowered again at each read, two quadratic passes (found by `spice-models` T17, `spike.md`). There is no separate `compact-model-scale` feature | **done** on `feature/front-end-scaling` (T1 to T41; T42 and the Verifier before the merge): V19 and V27 to V30 closed; FS-P6 amended to 16 GiB on the 24 GB laptop (user, 2026-12-11), its memory left to `front-end-memory`, `genflops1000000` to `fusion-widening`; `spice-models` phases 11 to 16 no longer wait |
| `front-end-memory` | The memory of a 1 000 000-element open back to the 5 GiB group and 3 KiB per element `front-end-scaling` first asked (its FS-P6 was amended to 16 GiB and a measured 7 168 bytes per element on the 24 GB laptop, A18, user 2026-12-11: "Ajustar ao laptop de 24 GB"). Measured (`.specs/features/front-end-scaling/{memory.md,profile-1m.md,gains.md}`): `flops1000000` peaks at 10.5 GB of group memory (killed in the load at 5 GiB) and keeps 6 845 resident bytes per element, `grid1000000` keeps 4 227; the holders are M4, the syntax tree and the arenas the POM keeps (5.6 kB per element of `flops` after the load; the load peaks at 6.3 GB, the check at 7.0 GB, the elaboration at 8.4 GB with the `Design` and the `Ir` together), M5, the bound circuit (1.8 kB per element of `grid` fused), `rustc` on the table (3.06 GB on the 150 MB table of `flops`, 20 bytes per table byte; the side file of `front-end-scaling` design §6.5 is the alternative) and the pages glibc keeps after a stage frees them. Candidates: a smaller syntax tree or one the POM does not keep whole, the `Design` dropped by stage after the elaboration, a parse that streams, the table handed to the library instead of compiled in (a user decision, it changes what a library is). Also the costs `front-end-scaling` measured and left (T40, GAPS V31 and V32): 0.32 s of `rustc` per distinct module definition (`modules10000` over 13 GiB in the build), and the analog compile, whose source grows 113 bytes per resistor and whose bind is super-linear (0.052 s at 1 000, 0.984 s at 10 000 resistors) Also a measurement to redo, not a gap (user, 2026-12-11: "Meu, dá skip nesses testes gigantes..."): the 100 000-element bench cases against Verilator (`Run benchheavy`: DP-P2.3 and DP-P5.11 at 100 000; the twin of `chain100000` does not verilate within 13 GiB) and the 1 000 000-element FS-P6 gates (`Run compilemillion`) are opt-in and outside every gate; their figures are in `gains.md` | after `front-end-scaling` (named by its amendment, 2026-12-11) |
| `host-iii` | `force`, `release`, waits for an event, continued transients, an analysis at the last instant, in Rust and in Python (closed H1, H6, H19, B4) | implemented; the build, the verification and the gate before the merge |
| `device-abi-simplification` | The device ABI rewritten in place as a specification of record (`docs/abi/`): nine kinds of thing and four catalogues, a typed authoring surface, the device-authoring attributes (`piperine-abi-macros`), the seam's names, two Book chapters; the version stays `piperine_abi_1` 1.0 | merged to `main` 2026-12-08 (tag `device-abi-simplification-base` marks its base); the specification is published as an artifact beside the Book and the language specification |
| `host-analyses` | S-parameters, Fourier, distortion, operating-point variables (H2) | spec |
| `live-param-defaults` | A param default recomputed on a host `set` of the param it reads (via `Params`/`Derive`, MD-69), so that param stays live — relaxes `E0803`; option 2 of the 2026-11-24 structural-param decision | spec (user, 2026-11-24) |
| `sweeps-montecarlo-optimization` | Multi-axis sweeps, Monte Carlo, optimization (H2, H7, L61), in the library, as the run keys `sweeps`, `mc`, `vary`, `optimize` and `jobs`, and in Python, over one compiled design on several threads; `method = "gradient"` waits for `gradients` (H21) | implemented; the build, the verification and the gate before the merge |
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
| `mcu-toolkit` | Three layers over `extern "cosim"`: (1) native firmware on `embedded-hal`, with peripherals as protocols on the pins (UART, SPI, I²C), timers and interrupts, an ADC with an acquisition, noise and INL model; (2) chips described in MSL over the same core (pin map, ADC count and resolution, vref, pad limits), no Rust per chip; (3) ISA emulators (simavr, QEMU, Renode) wrapped as `cosim` devices running the real binary. It owns the user's review of every `mcu-cosim` **PARA REVISÃO** mark (Part III §8.5.9–§8.5.11, Part VII §22.15, ABI §1.6 and §11.5, spec amendments A1–A7) and the Spec, ABI and Book artifact republish (`mcu-cosim` T50, moved here by the user, 2026-12-21); also a firmware out of process, so a firmware that spins without a HAL call can be stopped (`mcu-cosim` A7), and a process-wide count of detached threads | after `mcu-cosim`; before `arduino-simulator` and `esp32-simulator` (user, 2026-12-21) |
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
