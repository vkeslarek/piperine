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

### 0.5.1 is closed

The repairs of the hunt of 2026-12-30, released on 2027-01-02 (`.specs/features/release-051/`; for users, `CHANGELOG.md`). It
brought one slice of `module-libraries` (item 11) forward: every design's library has one name and is keyed by its code
without the comments, so a comment, or a new name of a top or a file that declares no body, builds nothing. What still builds a
library again is GAPS V45.

### 0.5.2 is closed

The repairs of the verdicts on the hosts, sweeps and gradients (the `verification-060.md` of each feature) that give a wrong
answer in silence, and the warning of GAPS V49, released on 2027-01-02 alone, ahead of 0.6.0 (for users, `CHANGELOG.md`). Left
for 0.6.0: the memory of a build with many gradient params and the gradients of `Option<f64>` params
(`.specs/features/gradients/option-params.md`).

### 1. Written: merge, verify, close

| # | Feature | Where the code is | What is left |
| --- | --- | --- | --- |
| 1 | `cli-packages` | `main` | verified (PASS); the ledger of its tasks and its rows here |
| 2 | `host-iii`, `host-analyses` | `main` | the verifier's verdict on each criterion, then the repairs |
| 3 | `sweeps-montecarlo-optimization` | `main` | the same |
| 4 | `gradients` | `main` | the same |
| 5 | `conformance` | `main` | the same; its questions A to D |
| 6 | `spice-models`, the rest | `main` | the count of what is proven against `tasks.md`, the verdicts of the phases after 8 |
| 7 | `live-param-defaults` | `live-defaults-join` | the join with `main` (it stopped on 2026-12-25), the approval of its rules, the verdict; it closes GAPS L126 |
| 8 | `mcu-toolkit` | `mcu/join` | the join with `main` (it stopped on 2026-12-25; 33 000 lines), the verdict; the user's review of the **PARA REVISÃO** marks of `mcu-cosim` and the republishing of the Spec, ABI and Book artifacts |
| 9 | `book-excellence` | `book-excellence/join` | read and approved; brought up to v0.5.0, then shown where it changed |
| 9a | `digital-performance` | `main` | its recorded verdict is FAIL; the findings of `verification.md` are read again and closed |

### 2. Approved: build

| # | Feature | What it delivers |
| --- | --- | --- |
| 10 | `analog-optimization` | the time of a whole run, convergence and accuracy cases (54 tasks) |
| 11 | `module-libraries` | each module compiled once and reused by every design; the models shipped compiled. The key of a library is its code since 0.5.1; the library of each module is what is left |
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

### Later, in no version

| Feature | What it delivers | State |
| --- | --- | --- |
| `fusion-widening` | Fusion beyond its first cut: the exclusions of GAPS V20, V21, V22, V23, a `TooSmall` threshold that leaves tiny domains unfused (V24), the fixed cost of a run (V25) and the residual of the fused `flops10000` against `digital-performance` T23 (V33, about 7 % alone at `front-end-scaling` T31). It owns the 1 000 000 generated case `genflops1000000` of `compile_bench` (moved from `front-end-scaling` FS-P6 by its amendment A18, 2026-12-11): an array of carriers fusion leaves out is bound one device per flop, 9.2 kB per element at the bind, a 13.6 GB group peak (killed at 5 GiB, `profile-1m.md`); its gates are FS-P6.1 to FS-P6.5 of `front-end-scaling` on that case | after `digital-performance` |
| `front-end-memory` | The memory of a 1 000 000-element open back to the 5 GiB group and 3 KiB per element `front-end-scaling` first asked (its FS-P6 was amended to 16 GiB and a measured 7 168 bytes per element on the 24 GB laptop, A18, user 2026-12-11: "Ajustar ao laptop de 24 GB"). Measured (`.specs/features/front-end-scaling/{memory.md,profile-1m.md,gains.md}`): `flops1000000` peaks at 10.5 GB of group memory (killed in the load at 5 GiB) and keeps 6 845 resident bytes per element, `grid1000000` keeps 4 227; the holders are M4, the syntax tree and the arenas the POM keeps (5.6 kB per element of `flops` after the load; the load peaks at 6.3 GB, the check at 7.0 GB, the elaboration at 8.4 GB with the `Design` and the `Ir` together), M5, the bound circuit (1.8 kB per element of `grid` fused), `rustc` on the table (3.06 GB on the 150 MB table of `flops`, 20 bytes per table byte; the side file of `front-end-scaling` design §6.5 is the alternative) and the pages glibc keeps after a stage frees them. Candidates: a smaller syntax tree or one the POM does not keep whole, the `Design` dropped by stage after the elaboration, a parse that streams, the table handed to the library instead of compiled in (a user decision, it changes what a library is). Also the costs `front-end-scaling` measured and left (T40, GAPS V31 and V32): 0.32 s of `rustc` per distinct module definition (`modules10000` over 13 GiB in the build), and the analog compile, whose source grows 113 bytes per resistor and whose bind is super-linear (0.052 s at 1 000, 0.984 s at 10 000 resistors) Also a measurement to redo, not a gap (user, 2026-12-11: "Meu, dá skip nesses testes gigantes..."): the 100 000-element bench cases against Verilator (`Run benchheavy`: DP-P2.3 and DP-P5.11 at 100 000; the twin of `chain100000` does not verilate within 13 GiB) and the 1 000 000-element FS-P6 gates (`Run compilemillion`) are opt-in and outside every gate; their figures are in `gains.md` | named by an amendment of `front-end-scaling`, 2026-12-11 |
| `foreign-models` | Foreign and OSDI models, linking (L12, L33); writes its own Book chapter and listings | spec |
| `ngspice-models` | The ngspice device models in the MSL standard library, each with a parity twin | covered by `spice-models` (item 6); what `std::spice` does not provide is GAPS §4.9 |
| `surrogate-models` | Averaged or surrogate models for long runs (V13) | spec; later (user) |
| `periodic-small-signal` | Small-signal analyses over the periodic steady state (V16) | spec |
| `arduino-simulator` | An Arduino / AVR firmware co-simulated with the circuit: our own Rust AVR core (based on avr8js, MIT; per-core facts distilled from datasheets and simavr), pins through the device ABI, ADC/UART/interrupts | discussion + proof of concept in `.specs/features/arduino-simulator/discussion.md`; **depends on `device-plugins`**; after `mcu-toolkit` (item 8); **much later** (user, 2026-11-24) |
| `kicad-plugin` | A Piperine design as a KiCad project, by an external package (`piperine-kicad` on `PATH`, own licence): `.kicad_sch` with `Sim.*` fields, symbol and footprint as separate `design-attributes` attributes (an external package attaches them; an instance overrides), CC0 footprints from its own IPC-7351 generator, a beautiful placed-and-routed schematic | idea in `.specs/features/kicad-plugin/idea.md`; depends on `design-attributes` and `cli-packages`; **last**, after the emulators (user, 2026-12-12) |
| `esp32-simulator` | An ESP32 firmware co-simulated with the circuit through Renode (MIT, to confirm; QEMU fork as the alternative) behind a device plugin: GPIO, LEDC, ADC, DAC, UART; pull-on-read sync with validity windows | idea in `.specs/features/esp32-simulator/idea.md`; **depends on `device-plugins`**; **much later** (user, 2026-11-24) |
| `harmonic-balance` | Harmonic balance: the periodic steady state of circuits driven by one or more tones, solved in the frequency domain, for circuits whose time constants are far longer than a period and for intermodulation | **idea only**; the end of the queue (user, 2026-12-27) |

---

## Decisions waiting for the user

Logged during an unattended run.

| Topic | Question |
| --- | --- |
| Resolved nets | The `driving` field in the device ABI |
| Unknowns per level | The per-level known-byte asserts in the buck; the `f64` mask |
| Spec §13 | D2 |
| Book | The clipper twin |
| Buck example | Brown-out OVP, start-up peak iL 1.78 A, the 12 → 9 V ramp of 236 µs |
| Elaboration | A child's node connected to another placement (`P0001`) is a lowering gap, not a spec rule: close it, or spec it |
