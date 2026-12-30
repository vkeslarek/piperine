# Host Analyses Specification

**Approved**: 2026-11-18 - user: "Sobre as open questions, vou de aceito todas ok?" (every open question takes its recommended option; exceptions noted where the user decided otherwise)

**Refined**: 2026-12-22 (user: "refina a 1 e 2 com Fable, quebra em tasks e engatilha para depois do spice-models"). The approval above stands for the decisions it took. This refinement checks every criterion against the code of `feature/spec-closure` at `63dd30971`, against `docs/spec/` and against the host design "Piperine Host - AS-IS e TO-BE" (v2, 2026-12-10, artifact `dca6fdff-9681-44a5-aaa2-1f6d8205bf1b`, section B3). Where the 2026-11-18 text and the host design differ, the host design wins and the row of "What the refinement changed" says so. Two points are new and are the user's: see "Questions for the user". The plan is written on their recommendations.

**Size:** L, 38 tasks in five phases (`tasks.md`). Starts after `spec-closure` and `spice-models` are on `main`.

## What the refinement changed

| # | 2026-11-18 text | Now | Why |
| - | --------------- | --- | --- |
| R1 | HAN-09 (print an operating-point variable), HAN-11 AC 4 (a `let` of a nested block is `E0801`) | **Delivered** by `spec-closure` SM-03 (T51 to T54) and SM-24 (T731); see "Delivered before this feature" | `crates/piperine-api/src/session/observables.rs`, `crates/piperine-api/tests/session/operating_point_lets.rs` |
| R2 | HAN-09 AC 2 (a `let` a branch did not assign prints the unknown value) | **Removed** | §21 rule 5 (as amended by `spec-closure`) lists only a `let` at the top level of the body or of the `analog` block, so every listed `let` has a value at every solution |
| R3 | HAN-09 AC 6 (twin `dio_op` against ngspice's `@d1[id]`) | **Removed**: `spice-models` compares every reported quantity of every device with ngspice through this path (its C20, SPM-17 AC 12) | one oracle, already owned |
| R4 | HAN-11 AC 5 and the Out of Scope row "on the interpreter" | **Removed** | `interpreter-removal` deleted the backend; there is no `--backend` |
| R5 | HAN-03 AC 12 (`sp.rs` documents PHDL's `@rfport`, GAPS V6) | **Delivered**: the module doc of `crates/piperine-solver/src/analyses/sp.rs` says "Ports are analysis-time, not authored"; `GAPS.md` has no V6 row | read 2026-12-22 |
| R6 | HAN-04 and HAN-07: "a new S-parameter constant" and "a new Fourier constant" of `ToleranceContract` | **No new constant.** S under `AC_MAGNITUDE` and `AC_PHASE`; harmonics under `AC_MAGNITUDE` | an S entry is a linear solve at a frozen operating point, the domain `AC_MAGNITUDE` names; `spice-models` T155 already compares harmonics with ngspice's `.four` under `AC_MAGNITUDE` (`crates/piperine-parity/src/spice/harmonics.rs`). `CLAUDE.md`: never retune a tolerance |
| R7 | HAN-07 AC 8: the twin `four_clip`, every harmonic | The existing fixture `four_diode.cir` (its twin is `spec-closure` T423); every harmonic on ngspice's own samples, harmonics 1 to 5 and the THD end to end | **Question B** |
| R8 | Fourier tables "after the run's table"; no place in the library named | The tables are `Session::outcome().fourier`; `RunOutcome` holds noise, Fourier, statistics, timing and fusion and replaces the four getters (new HAN-13) | host design B3, B8.3, Q8 (b), decided |
| R9 | `Probe` has no operating-point variant | `Probe::Variable` is renamed `Probe::OperatingPointVariable` | host design B3 names it so; the variant was delivered under the short name by T53 |
| R10 | `GAPS.md` H14, H16, H17 not in the spec | H14 (the flow of a branch that is no potential source, in `transient`, `pss`, `ac` and `sens`) is **new HAN-14**. H16 (`dt_min`) and H17 (`--stream` against a signal name) are **delivered** by `spec-closure` T407 and T382 | each row of `GAPS.md` names `host-analyses` as owner; host design B3 "por dono H14, H16, H17" |
| R11 | Python not in the spec (`python-host` did not exist) | new HAN-15: every item of this feature has its Python member and its row of `host_surface.tsv` in the same branch | MD-88; host design B1 item 7 |
| R12 | Edge cases: "a constant signal gives a THD of 0" and "a fundamental of magnitude 0 prints the unknown value" | One rule: a fundamental at or under the rounding floor gives `NaN` for every normalized value, the THD, `hd2` and `hd3` | a constant signal **is** a signal with no fundamental: the two rows contradicted each other. The fail-loud reading is kept |
| R13 | Dependencies: `host-ii` "in flight"; "V1 position: 10"; tests named `cargo test -p piperine-cli --test docs` | `host-ii` is delivered; the order is `ROADMAP.md` item 9; the Book's tests are the target `book` of the root package (`tests/book/`) | host design B9 |
| R14 | The independent tests name `tests/ngspice/*.msl` | The corpus is `tests/e2e/twins/` | `crates/piperine-parity/src/corpus.rs` |
| R15 | Nothing on the operating point of an `sp` run | HAN-01 AC 8 | **Question A** |

## Questions answered (user, 2026-11-18: every recommendation accepted - "Sobre as open questions, vou de aceito todas ok?")

| # | Question | Decision | Checked 2026-12-22 |
| - | -------- | -------- | ------------------ |
| Q1 | How does a run name the ports of an S-parameter analysis? | **(a)** run keys: `ports = ["in", "out"]` (node paths, in the order the matrix indexes them) and `z0 = 50` (one value, or one per port); nothing in the model | Holds. `GAPS.md` §4.9 refuses `portnum` and `z0` on `vsrc` by name for the same reason; host design B3 gives `RequestAnalysis::Sp { ports, z0, from, to, grid }` |
| Q2 | What closes "distortion" (H2)? | **(b)** HD2, HD3 and THD from the Fourier of the steady state; `analysis = "disto"` is refused naming the `fourier` key | Holds, and is now the language's rule: `docs/spec/part_v_execution.md` §16.3 lists "distortion, harmonic measures" as "a transient, and the host's Fourier analysis of its records"; `GAPS.md` §4.9 "MSL has no `.disto`". The device ABI still carries first partials only (`docs/abi/`), so a Volterra `.disto` would be an ABI change for one analysis |
| Q3 | Is the Fourier table a run key? | **(a)** a run key `fourier` with `harmonics`, plus the library function it calls | Holds; host design B3 gives `FourierRequest`, `Fourier::of` and `FourierTable` |

## Decided by the host design (not open)

| Host design | What it settles here |
| ----------- | -------------------- |
| B3 | the Rust, Python and command-line forms of `sp`, `fourier`, the operating-point probe and the `opvars` table |
| Q8 (b), B8.3 | `RunOutcome` is the one place for what a run gives beside its table; `Session::noise_report`, `statistics`, `run_timing` and `fusion_report` leave |
| B1 item 6, B7.7 | the library is the rule; the run key and the flag are its shell: `sp`, `fourier` and the operating-point variables have all three (library, key, flag) and Python |
| B1 item 7 | each new item enters `host_surface.tsv` in the same branch |
| Q22 | `Probe` is an internal of the library; its variant names are not a host contract |
| Q7, Q6, Q10, Q21 | `CompiledDesign`, `RunSink`, `CancelToken` and the names without `Api` belong to the shared host core, the first phase of `sweeps-montecarlo-optimization`. This feature owns `RunOutcome` and nothing else of the core |

## Questions for the user

The plan is written on each recommendation. The tasks that change with the answer are named.

**Question A. What does a port do to the operating point of an `sp` run?**
An S-parameter run first solves the circuit at DC, then measures at each frequency with every port closed by its `z0`. At DC, a port of the solver today does nothing: the node is left as the circuit leaves it. The simplest circuit a user tries, a filter of resistors and capacitors between two ports, then has nodes with no DC path to ground.

- (a) Nothing at DC, as the solver does today. A node with no DC path is the designer's to fix (the run fails naming it, or lands on the solver's `gmin`).
- (b) Each port also ties its node to ground through `z0` at DC. This is what a network analyzer's port is (50 Ω to ground), and the filter above just works. It differs from ngspice only for a circuit that pulls DC current through a port.
- (c) Each port holds its node at 0 V at DC, as ngspice's port source does (its `dc` value, an ideal source). Exact ngspice behaviour; a circuit biased through a port is forced to 0 V there.

**Answered (user, 2026-12-29: "tem que pesquisar na internet para confirmar como é feito! Se não houver conclusão, assuma que o ngspice está certo"): (b), and it is what ngspice does.** The sentence of (c) about ngspice was wrong. An ngspice port has an internal node: its `dc` source stands in series with `z0`, in the operating point too (`vsrcset.c`, `VSRCresNode`; `vsrcload.c`); Spectre's port is a resistive source as well. A resistive pad and a biased common-emitter stage run in ngspice agree with (b): `v(in)` 12.47 mV through 50 ohm, and the four parameters of the stage agree with Piperine at 1, 51 and 101 MHz to the digits printed. A port therefore loads a bias net, as on a bench: a DC block stands between them.

**Recommendation: (b).** It is the physical port, it removes the floating node of the first example, and on every circuit with DC blocks (the normal RF bench) the three options agree, so the ngspice twin holds. With (a), T8 loses its DC stamp and HAN-01 AC 8 is deleted. With (c), T8 stamps a held node and AC 8 is rewritten; `ports` would then also want a DC value per port.

**Question B. How far is the Fourier table held to ngspice?**
The approved criterion says every harmonic and the THD of a twin agree with ngspice's `.four` under the contract. Two simulators take different steps, and ngspice's own table interpolates its steps onto 200 points: at 500 steps per period its 9th harmonic alone is off by about 0.1 %, the whole `AC_MAGNITUDE` bound (1e-3), before the two integrators differ at all. Harmonics 1 to 5 are inside the bound; 6 to 9 are not, for any correct implementation.

- (a) Two proofs. (1) The algorithm: this feature's `Fourier::of` run on **ngspice's own samples** agrees with ngspice's table on every row, magnitude and phase (the same sums on the same numbers). (2) End to end: the twin's harmonics 1 to 5 and its THD agree with ngspice under `AC_MAGNITUDE`. No new tolerance. This is what `spice-models` T155 already does for its clipped sine ("its first five harmonics").
- (b) Keep "every harmonic" end to end and write a new, looser constant in `ToleranceContract` for harmonics 6 to 9.
- (c) Keep "every harmonic" end to end under 1e-3 and tighten the steps of both simulators until it passes. The fixture `four_diode.cir` is a frozen golden, so this means a new fixture and a step count found by trial.

**Recommendation: (a).** Every row is still proven against ngspice, and no number is tuned to a result. With (b), T28 gains a constant with a derivation; with (c), T28 gets a new end-to-end fixture.

## Problem Statement

The host runs `op`, `dc`, `ac`, `transient`, `tf`, `pz`, `sens`, `pss` and `noise` (`RequestAnalysis::NAMES`, `crates/piperine-api/src/request.rs`). `GAPS.md` H2 still lists S-parameters, Fourier and distortion: the solver computes the S-matrix (`CircuitInstance::sp`, `crates/piperine-solver/src/analyses/sp.rs`) and no run reaches it; nothing computes a harmonic. The host reads an operating-point variable by path (`spec-closure` T53) and no metadata lists them, so a user cannot ask what there is to read. The flow of a branch that is no potential source prints in `op` and `dc` only (H14). What a run gives beside its table is spread over four getters of `Session`, and Fourier would be a fifth.

## Goals

- [ ] `analysis = "sp"` gives the S-matrix over a frequency sweep, agreeing with the closed form and with ngspice's `.sp` on a twin.
- [ ] A `transient` or `pss` run with `fourier` gives each printed analog signal's harmonics, THD, HD2 and HD3, agreeing with ngspice's `.four`.
- [ ] `Session::metadata` and `piperine info` list every operating-point variable; every listed path prints.
- [ ] `i(<instance>)` prints in `transient`, `pss`, `ac` and `sens` as it does in `op` and `dc`.
- [ ] One `RunOutcome` holds what a run gives beside its table, in Rust and in Python.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| `Noise` | delivered by `analog-operators` |
| `.disto` as a Volterra small-signal analysis | Q2 (b): refused by name; it needs second and third partials in the device ABI |
| A differential S-parameter port (a node pair) | not in `GAPS.md`; the solver's ports are a node to `gnd`. Refused by name (S-parameters AC 11) |
| A plot of an `sp` run (`plot` key) | not in the approved spec; `plot` is refused for `sp` as a key the analysis does not read |
| An `extern "osdi"` model's operating-point variables (§21 rule 9) | `foreign-models` |
| Sweeps over more than one axis, Monte Carlo, optimization | `sweeps-montecarlo-optimization` |
| `CompiledDesign`, `RunSink`, `BatchSink`, `CancelToken`, the names without `Api`, the `RequestKey` table | the shared host core, first phase of `sweeps-montecarlo-optimization` |
| Gradients in `RunOutcome` | `gradients` adds its own section |
| Measurements other than Fourier (overshoot, settling, `.meas`) | MD-66 item 3: host code |
| The public items and the sites in the metadata | `spec-closure` T325 |
| `dt_min`, `ttol`, `--stream` against a signal name | delivered by `spec-closure` T407 and T382 |

---

## Delivered before this feature

Each row was read in the code on 2026-12-22 or is a task of a feature that merges first. T1 confirms every row on `main` before any other task starts; a row that does not hold stops the feature.

| What | Delivered by | Code | Test |
| ---- | ------------ | ---- | ---- |
| `print` reads `<instance>.<name>` of a named `let` in `op`, `dc`, `transient`, `pss`; at the operating point in `ac` and `noise` (old HAN-09 AC 1) | `spec-closure` T51 to T54 (SM-03) | `crates/piperine-api/src/session/observables.rs` (`ObservablePath::resolve`), `crates/piperine-api/src/probe.rs` (`Probe::Variable`), `crates/piperine-api/src/table.rs` | `crates/piperine-api/tests/session/operating_point_lets.rs`: `sm03_ac1_host_names_top_g_id_id_named`, `sm03_ac1_ac_noise_and_pss_give_the_variable_its_operating_point_value`, `sm03_ac1_a_let_of_every_type_with_repr_is_read_by_path` |
| A path to a `let` of a nested block or of a type with no `Repr` is `E0801` (old HAN-11 AC 4) | `spec-closure` T53 | `Probe::resolve` fall-through | `sm03_ac2_path_names_let_nested_block_let_elaboration` |
| `<instance>.analog.<name>` reads a top-level `let` of an `analog` block, one that shadows a param included | `spec-closure` T731 (SM-24), sub-phase 6i, not merged on 2026-12-22 | `Probe::resolve`, the plan's host path | its checks C604 to C606 |
| `sp.rs` describes ports given by the run (old HAN-03 AC 12, V6) | `solver-hygiene` | `crates/piperine-solver/src/analyses/sp.rs` module doc | - |
| Run keys `ttol` and `dt_min` (H3, H16) | `spec-closure` T407 (CORE-03), phase 10b, not merged on 2026-12-22 | - | `session::core03_ac3_where_run_key_ttol_dt_min_given` |
| `--stream <name>` when a signal has the name (H17) | `spec-closure` T382 (STRM-01), phase 9c, not merged on 2026-12-22 | - | `run::strm01_ac4_stream_name_names_stream_also_name_signal` |
| The MSL twin of `four_diode.cir` | `spec-closure` T423 (PROOF-02), phase 11a, not merged on 2026-12-22 | `tests/e2e/twins/` | `corpus::every_diode_fixture_has_a_twin_within_the_contract` |
| Every quantity ngspice reports for an instance, compared through the host path | `spice-models` (SPM-17 AC 12, C20) | `std::spice` | its parity families |
| The harmonics of a transient compared with `.four` in the parity support | `spice-models` T155 | `crates/piperine-parity/src/spice/harmonics.rs` (`HarmonicTable`) | `spice::scaffold` |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| S-parameter ports | run keys `ports`, `z0` | Q1 (a) | y - user, 2026-11-18 |
| Distortion | Fourier of the steady state | Q2 (b); `docs/spec` §16.3 | y - user, 2026-11-18 |
| Fourier surface | run key plus library function | Q3 (a) | y - user, 2026-11-18 |
| The shapes of the library | `RequestAnalysis::Sp`, `FourierRequest`, `Fourier`, `FourierTable`, `Harmonic`, `RunOutcome`, `OperatingPointVariableInfo` as host design B3 writes them | the host design is decided | y - host design v2 |
| `z0` not given | 50 for every port | ngspice's default; Q1's own example | n - planner |
| S table form | `freq`, then `mag(S<i><j>)` and `phase(S<i><j>)` per entry, row-major, phase in degrees; with more than 9 ports the entry is `S<i>_<j>` | the AC table's form (`Table::frequency`); two digits are ambiguous from 10 ports up, and ngspice writes `S_<i>_<j>` | n - planner |
| What an `sp` run prints beside the matrix | operating-point variables only; any other `print` entry is `E0801` | the table is the matrix; `tf` and `pz` already refuse a `print` entry | n - planner |
| Fourier window and grid | the last period `[end - 1/f, end]` of the accepted steps, on 200 points `t0 + i/(200 f)`, `i` from 0 to 199, linear interpolation; `harmonics` default 9 (rows 0 to 9) | ngspice's `fourier` (`src/frontend/fourier.c`: `fourgridsize` 200, `polydegree` 1, `nfreqs` 10) and `CKTfour`, so the twin compares like with like | n - planner |
| What the Fourier window is taken from | the accepted steps, never the print grid: `print_step`, `from` and a table file do not change a harmonic | a coarse print grid would alias; ngspice transforms the points it solved | n - planner |
| Fourier of a `pss` run | the converged orbit; `1/fourier` may not exceed `period` | the orbit is one period | n - planner |
| Which printed signals get a Fourier table | a node, a flow (of a branch or `i(<instance>)`), an `f64` operating-point variable | "analog signal" of the approved AC; a discrete carrier has none | n - planner |
| A fundamental with no magnitude | at or under `1e-12` of the largest sample: `NaN` in every normalized value, `thd`, `hd2`, `hd3` | R12; the floor is the rounding of a 200-term sum | n - planner |
| Where the Fourier tables print | on standard output after the run's table, also when `--csv` wrote the table to a file; never in the CSV | they are small and belong to the run's report, like the noise totals | n - planner |
| The `opvars` table of `piperine info` | the last table, after `aliases`; columns `path`, `type` | the four tables printed today keep their bytes | n - planner |
| What the metadata lists | the variables a `print` reads: a `let` the device library does not carry is not listed | every listed path must print (metadata AC 4) | n - planner |
| The four getters of `Session` | removed, not kept beside `outcome()` | host design B8.3 shows one place; two ways to read one value is the state Q8 closes | y - host design v2 |
| The sensitivity of a flow term | the central difference of its value over the two operating points the analysis already solves for each param | `SensitivitySolver::solve` differences its outputs this way; `ToleranceContract::SENSITIVITY` states it | n - planner |
| The operating point of an `sp` run | each port ties its node to `gnd` through its `z0` | Question A, recommendation (b) | n - asked |
| How far Fourier is held to ngspice | every row on ngspice's samples; harmonics 1 to 5 and the THD end to end | Question B, recommendation (a) | n - asked |

**Open questions:** none blocks the plan. Questions A and B above are asked of the user; the plan stands on their recommendations and names the tasks an answer changes.

**Implicit-requirement dimensions.** Input validation and bounds: HAN-02, HAN-06. Failure states: HAN-02 (a solve that fails at a frequency), HAN-06 (a run shorter than one period). Idempotency and retry: N/A because a session runs once. Auth and rate limits: N/A, a local tool. Concurrency and ordering: N/A, no concurrent access is added; the order of the Fourier tables is the print order (HAN-05). Data lifecycle: the Fourier window holds the accepted steps of one period, however long the run (HAN-05). Observability: HAN-10 (the metadata lists the variables), HAN-13 (one outcome). External-dependency failure: HAN-04 (ngspice comparison disabled, the harness's skip rule). State-transition integrity: HAN-13 (the outcome before a run).

---

## User Stories

### P1: S-parameters ⭐ MVP

**User Story**: As an RF or interconnect designer, I want the S-matrix of my circuit between named ports, so that I read match and gain without a second simulator.

**Why P1**: H2; the solver already computes it.

**Acceptance Criteria**:

1. WHEN a run gives `analysis = "sp"`, `ports` (node paths) and the frequency keys of `ac` (`from`, `to`, and one of `per_decade` and `points`) THEN the system SHALL give a table with the column `freq` and, for each pair `(i, j)` of ports in row-major order, the columns `mag(S<i><j>)` and `phase(S<i><j>)` (degrees), one row per frequency (HAN-01)
2. WHEN `z0` is one number THEN the system SHALL use it for every port (HAN-01)
3. WHEN `z0` is a list THEN the system SHALL use its k-th entry for the k-th port (HAN-01)
4. WHEN `z0` is not given THEN the system SHALL use 50 for every port (HAN-01)
5. WHERE a run names more than 9 ports the system SHALL name each entry `S<i>_<j>` (HAN-01)
6. WHEN `print` of an `sp` run names an operating-point variable THEN the system SHALL add the column `<path>` after the matrix, holding its value at the operating point in every row (HAN-01)
7. IF `print` of an `sp` run names anything that is no operating-point variable THEN the system SHALL report `E0801` naming the entry and saying that an `sp` run prints the S-matrix and operating-point variables (HAN-01)
8. WHEN an `sp` run solves its operating point THEN the system SHALL hold each port's node tied to `gnd` through that port's `z0` (HAN-01; Question A)
9. IF an `sp` run lacks `ports`, or `ports` is empty THEN the system SHALL report `P0010` naming the key (HAN-02)
10. IF a `ports` entry names nothing in the design THEN the system SHALL report `E0801` naming it (HAN-02)
11. IF a `ports` entry names anything that is not one analog node (a node pair, a flow, a discrete net, a param) or names `gnd` THEN the system SHALL report `P0010` naming the entry and saying that a port is a node to `gnd` (HAN-02)
12. IF two `ports` entries name the same node, by one path or by two THEN the system SHALL report `P0010` naming both entries (HAN-02)
13. IF `z0` holds a value that is not greater than 0, or is a list whose length is neither 1 nor the number of ports THEN the system SHALL report `P0010` naming the key (HAN-02)
14. IF a key of an `sp` run belongs to another analysis (`stop`, `sweep`, `plot`) THEN the system SHALL report `P0010` naming the key and `sp` (HAN-02)
15. IF the solve of an `sp` run fails at a frequency THEN the system SHALL fail the run with a failure that names the analysis `sp`, the frequency in hertz and the driven port (HAN-02)
16. WHEN an `sp` run completes on the command line THEN the system SHALL print the header `run <name>: sp, top <Top>` and the table, and write the CSV when `--csv` is given, as every analysis does (HAN-03)
17. WHEN `sp` runs on a series 100 Ω resistor from `in` to `out` and a 1 nF capacitor from `out` to `gnd` between two 50 Ω ports THEN each `S<i><j>` SHALL agree with the closed form `S11 = (2 + 50Y)/(4 + 150Y)`, `S12 = S21 = 2/(4 + 150Y)`, `S22 = (2 - 150Y)/(4 + 150Y)`, `Y = j 2π f C`, under `ToleranceContract::AC_MAGNITUDE` and `AC_PHASE` (HAN-04)
18. WHEN the twin `sp_lpf` (that circuit) runs `sp` THEN each `S<i><j>` SHALL agree with ngspice's `.sp` of `sp_lpf.cir` under `ToleranceContract::AC_MAGNITUDE` and `AC_PHASE` (HAN-04)
19. WHERE the ngspice comparison is disabled the twin SHALL still run and print the harness's skip line (HAN-04)

**Independent Test**: from `tests/e2e/twins/`, `piperine run sp_lpf.msl --analysis sp --ports in,out --z0 50 --from 1e3 --to 1e9 --per-decade 1` prints at 1e6 Hz `mag(S21)` 0.486673 and `phase(S21)` -13.2582.

---

### P1: Fourier ⭐ MVP

**User Story**: As a designer, I want the harmonics of a signal over its last period, so that I read THD as ngspice's `.four` gives it.

**Why P1**: H2 lists Fourier.

**Acceptance Criteria**:

1. WHEN a `transient` run gives `fourier = f` THEN `Session::outcome().fourier` SHALL hold one table per printed analog signal, in print order, each with the rows 0 to `harmonics` (index, frequency, magnitude, phase in degrees relative to a sine, normalized magnitude, normalized phase) and a `thd` in percent (HAN-05)
2. The system SHALL compute a Fourier table as ngspice's `fourier` does: the last period `[end - 1/f, end]`, 200 points `t0 + i/(200 f)` for `i` from 0 to 199 interpolated linearly from the samples, and the sums of `CKTfour` (HAN-05)
3. WHILE a `transient` run with `fourier` runs the system SHALL keep for the Fourier tables the accepted steps of the last period only, whatever `print_step`, `from` and a table file are (HAN-05)
4. WHEN a `pss` run gives `fourier = f` THEN the system SHALL compute the tables over the converged orbit (HAN-05)
5. WHEN `harmonics` is not given THEN the system SHALL use 9 (HAN-05)
6. WHEN a printed signal is a discrete carrier or a param THEN the system SHALL compute no Fourier table for it (HAN-05)
7. The system SHALL offer the same computation as `Fourier::of(table, signal, request)` over any table whose first column is the time (HAN-05)
8. WHEN a run with `fourier` completes on the command line THEN the system SHALL print, after the run's table or its `wrote` line, one block per Fourier table: the line `fourier <signal>`, the table with the columns `harmonic`, `freq`, `mag`, `phase`, `norm_mag`, `norm_phase`, and the lines `thd`, `hd2`, `hd3` (HAN-05)
9. IF `fourier` is not greater than 0, or `harmonics` is not a whole number from 1 to 99 THEN the system SHALL report `P0010` naming the key (HAN-06)
10. IF `harmonics` is given without `fourier` THEN the system SHALL report `P0010` naming both keys (HAN-06)
11. IF a `transient` run keeps less than one period (`stop - from < 1/fourier`, `from` 0 when not given) THEN the system SHALL report `P0010` naming `fourier` and `stop` (HAN-06)
12. IF `1/fourier` of a `pss` run exceeds `period` THEN the system SHALL report `P0010` naming `fourier` and `period` (HAN-06)
13. IF `fourier` is given to an analysis other than `transient` and `pss` THEN the system SHALL report `P0010` naming the key and the analysis (HAN-06)
14. IF `Fourier::of` is given a signal that is no column of the table THEN the system SHALL report `E0801` naming it (HAN-06)
15. IF `Fourier::of` is given a column that holds a value that is not real, or a table that spans less than one period THEN the system SHALL report `P0010` naming the column or the span (HAN-06)
16. IF a `finish` of the model ends a `transient` run before one period was kept THEN the system SHALL fail the run with `P0010` naming `fourier` and the time the run ended (HAN-06)
17. WHEN `Fourier::of` is given the samples ngspice solved for `four_grid.cir` THEN every row's magnitude SHALL agree with ngspice's `.four` table of the same run under `ToleranceContract::AC_MAGNITUDE`, every row's phase under `AC_PHASE` where the magnitude clears its floor, and the THD under `AC_MAGNITUDE` (HAN-07; Question B)
18. WHEN the twin `four_diode` runs a transient with `fourier = 1e6` THEN the magnitudes of harmonics 1 to 5 and the THD of `v(out)` SHALL agree with ngspice's `.four` of `four_diode.cir` under `ToleranceContract::AC_MAGNITUDE` (HAN-07; Question B)

**Independent Test**: from `tests/e2e/twins/`, `piperine run four_diode.msl --analysis transient --stop 3e-6 --max-step 2e-9 --fourier 1e6 --print out` prints one `fourier` block for `out` with 10 rows and the lines `thd`, `hd2`, `hd3`.

---

### P1: Distortion from the steady state ⭐ MVP

**User Story**: As an analog designer, I want HD2, HD3 and THD of a stage at steady state, so that I size for linearity.

**Why P1**: H2 lists distortion (Q2 (b)).

**Acceptance Criteria**:

1. WHEN a Fourier table is computed THEN it SHALL give `hd2` and `hd3`, the magnitudes of harmonics 2 and 3 over harmonic 1, in percent (HAN-08)
2. WHEN `harmonics` is less than 3 THEN `hd3` SHALL be `NaN`, and when it is 1 `hd2` SHALL be `NaN` too (HAN-08)
3. WHEN a signal holds two tones at integer multiples of `fourier` and their products THEN the table SHALL give each product at the harmonic row it falls on: `(sin(3ωt) + sin(4ωt))²` gives magnitude 1 in rows 0, 1 and 7, 0.5 in rows 6 and 8, and nothing above the rounding floor elsewhere (HAN-08)
4. IF the fundamental's magnitude is at or under `1e-12` of the largest sample of the window THEN the system SHALL give `NaN` for every normalized magnitude and phase from row 1 up, `thd`, `hd2` and `hd3` (HAN-08)
5. IF a run gives `analysis = "disto"` THEN the system SHALL report `P0010` naming the analysis and saying that distortion is the `fourier` key on a `pss` or `transient` run (HAN-08)
6. WHEN a `pss` run of a 0 to 1 V square wave of period 4 µs through 1 kΩ and 1 nF gives `fourier = 250e3` THEN harmonics 1, 3 and 5 of the output SHALL agree with the sums of criterion 2 of the Fourier story taken over the analytic orbit (0.3419115728818938, 0.044083342010661386, 0.016114668102945873; the continuous series `2/(kπ)/sqrt(1 + (kωRC)²)` differs from them by up to 0.2 %, the aliasing of a 200-point grid) under `ToleranceContract::AC_MAGNITUDE` (HAN-08)

**Independent Test**: from `tests/e2e/twins/`, `piperine run pss_rc.msl --analysis pss --period 4e-6 --tstab 8e-6 --max-step 1e-9 --fourier 250e3 --print vout` prints `hd3` 12.8932 (100 × 0.0440833 / 0.341912).

---

### P2: The metadata lists the operating-point variables

**User Story**: As a device author, I want to see which named `let`s of my design I can print, so that I do not guess a path.

**Why P2**: H4; §21's table gives operating-point variables a row of the metadata. Reading one is delivered; listing them is not.

**Acceptance Criteria**:

1. WHEN a host asks a session for its metadata THEN the system SHALL list every operating-point variable a `print` reads, with its path and its type as written, in instance order and then in the order the body lists them (HAN-10)
2. WHEN a top-level `let` of an `analog` block has the name of a param, a port, a signal or a body `let` of its module THEN the system SHALL list it at `<instance>.analog.<name>` (HAN-10)
3. WHEN `piperine info` describes a design THEN the system SHALL print a table `opvars` with the columns `path` and `type` after the table `aliases` (HAN-10)
4. The system SHALL resolve every path the metadata lists as an operating-point variable when `print` names it (HAN-10)
5. WHEN a design has no operating-point variable THEN the list SHALL be empty and `piperine info` SHALL print the heading `opvars` over an empty table (HAN-10)

**Independent Test**: `piperine info` on a design with `let id = k * v(d, s) * v(d, s);` in the `analog` block of `G`, placed as `g`, prints under `opvars` the row `Top.g.id  f64`, and `piperine run ... --analysis op --print g.id` prints it.

---

### P2: One outcome of a run

**User Story**: As a host author, I want one place for everything a run gives beside its table, so that a new analysis does not add a getter.

**Why P2**: host design Q8 (b); Fourier would be the fifth getter.

**Acceptance Criteria**:

1. The system SHALL give `Session::outcome()`, a `RunOutcome` with the sections `noise`, `fourier`, `statistics`, `timing` and `fusion` (HAN-13)
2. WHILE a session has not run its outcome SHALL hold no noise report, no Fourier table, no statistics and no timing, and the fusion report of its open (HAN-13)
3. WHEN a `noise` run completes THEN `outcome().noise` SHALL hold its report, and WHEN a `transient` completes THEN `outcome().statistics` and `outcome().timing` SHALL hold its counts and its phases (HAN-13)
4. The system SHALL offer no `Session::noise_report`, `Session::statistics`, `Session::run_timing` and `Session::fusion_report` (HAN-13)

**Independent Test**: `cargo test -p piperine-api --test session outcome`.

---

### P2: The flow of any branch, in every analysis

**User Story**: As a designer, I want `i(r1)` in a transient and in an AC sweep, so that I read a current without adding a source in series.

**Why P2**: `GAPS.md` H14, owner `host-analyses`.

**Acceptance Criteria**:

1. WHEN `print` of a `transient` run names `i(<instance>)` of an instance whose flow is no potential branch THEN the system SHALL give a column `i(<instance>)` holding the flow at each row, interpolated on a print grid as an analog signal is (HAN-14)
2. WHEN `print` of a `pss` run names it THEN the system SHALL give its value at each row of the orbit (HAN-14)
3. WHEN `print` of an `ac` run names it THEN the system SHALL give the columns `mag(i(<instance>))` and `phase(i(<instance>))` of its phasor (HAN-14)
4. WHEN `print` of a `sens` run names it THEN the system SHALL give its sensitivity to each param of `wrt` (HAN-14)
5. WHEN a 10 V source drives 1 kΩ (`r1`) then 3 kΩ (`r2`) to `gnd` and `sens` prints `i(r2)` THEN the sensitivities SHALL be `-6.25e-7` A/Ω to `r1.r` and to `r2.r` and `2.5e-4` A/V to `v1.dc`, under `ToleranceContract::SENSITIVITY` (HAN-14)
6. WHEN a transient or an `ac` run prints `i(r1)` of a resistor between two printed nodes THEN each row SHALL hold `(v(p) - v(n)) / r` of the same row, as real numbers in a transient and as phasors in `ac`, under `ToleranceContract::FUNCTION_GRID` (HAN-14)

**Independent Test**: from `tests/e2e/twins/`, `piperine run tran_rc.msl --analysis transient --stop 5e-6 --print 'i(r1)'` prints the columns `time` and `i(r1)`.

---

### P2: The Python host

**User Story**: As a Python user, I want the same analyses and the same outcome, so that a notebook does what the Rust host does.

**Why P2**: MD-88: no capability on one host only.

**Acceptance Criteria**:

1. WHEN a Python session is opened with `analysis="sp"`, `ports=[...]` and `z0` (a number or a list) THEN `run()` SHALL return the table the Rust host gives (HAN-15)
2. WHEN a Python session is opened with `fourier` (and `harmonics`) THEN `session.outcome.fourier[<signal>]` SHALL give that signal's `FourierTable` with `harmonics`, `thd`, `hd2`, `hd3` (HAN-15)
3. The Python host SHALL offer `piperine.Fourier.of(table, signal, fundamental, harmonics=9)` returning the `FourierTable` the Rust function gives (HAN-15)
4. The Python host SHALL give `session.outcome` with `noise`, `fourier` and `statistics`, and `Metadata.operating_point_variables` (HAN-15)
5. The system SHALL hold every public item this feature adds or removes to a row of `host_surface.tsv`, and every bound operation to a row of `api_cases.tsv` (HAN-15)

**Independent Test**: the `Run py` line of `tasks.md`.

---

### P3: The documents

**User Story**: As a reader of the Book, the specification and `GAPS.md`, I want the new analyses and keys shown.

**Why P3**: no behavior depends on it.

**Acceptance Criteria**:

1. WHEN this feature merges THEN the Book's chapter "The command line" SHALL show one `sp` run, one `fourier` run and the `opvars` table of `piperine info`, each a listing held to the binary by `tests/book/cli.rs` and a row of `tests/book/inventory.tsv` (HAN-12)
2. WHEN this feature merges THEN the Book's chapter "The host library" SHALL show `outcome()` read in Rust and in Python, each a listing held by `tests/book/host.rs` (HAN-12)
3. WHEN this feature merges THEN `docs/spec/` SHALL list the run keys `ports`, `z0`, `fourier` and `harmonics` and the analysis `sp` where it lists run keys (HAN-12)
4. WHEN this feature merges THEN `GAPS.md` SHALL no longer list S-parameters, Fourier and distortion under H2, nor H14, and H4 SHALL no longer list the flow of a branch (HAN-12)

**Independent Test**: `cargo test -p piperine --test book cli::` and `host::`, and `cargo test -p piperine-repository-guards --test documentation`.

---

## Edge Cases

- WHEN a run with `fourier` prints no analog signal THEN the system SHALL give no Fourier table and print none.
- WHEN an `sp` run names one port THEN the system SHALL give the columns `freq`, `mag(S11)` and `phase(S11)`.
- WHEN a flow term is printed in `noise`, `tf` or `pz` THEN the system SHALL keep today's refusal of a `print` entry in those analyses.
- WHEN a signal is constant THEN its Fourier table SHALL hold the constant in row 0 and `NaN` in `thd`, `hd2` and `hd3` (Distortion AC 4).

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| HAN-01 | P1: S-parameters | 1, 2 | In Tasks |
| HAN-02 | P1: S-parameters | 1, 2 | In Tasks |
| HAN-03 | P1: S-parameters | 2 | In Tasks |
| HAN-04 | P1: S-parameters | 2 | In Tasks |
| HAN-05 | P1: Fourier | 1, 2 | In Tasks |
| HAN-06 | P1: Fourier | 1, 2 | In Tasks |
| HAN-07 | P1: Fourier | 2 | In Tasks |
| HAN-08 | P1: Distortion | 1, 2 | In Tasks |
| HAN-09 | (was P2: print an operating-point variable) | delivered by `spec-closure` | Verified |
| HAN-10 | P2: The metadata lists the operating-point variables | 2 | In Tasks |
| HAN-11 | (was P2: refusals of an operating-point path) | delivered by `spec-closure`; AC 5 removed | Verified |
| HAN-12 | P3: The documents | 4 | In Tasks |
| HAN-13 | P2: One outcome of a run | 1 | In Tasks |
| HAN-14 | P2: The flow of any branch | 1, 2 | In Tasks |
| HAN-15 | P2: The Python host | 2 | In Tasks |

**Coverage:** 15 total; 13 mapped to tasks, 2 delivered before the feature.

## Gaps closed

| Gap | What | Requirements |
| --- | ---- | ------------ |
| H2 | S-parameters | HAN-01 to HAN-04 |
| H2 | Fourier | HAN-05 to HAN-07 |
| H2 | distortion | HAN-08 (Q2 (b); `disto` refused by name) |
| H4 (the list) | operating-point variables in the metadata | HAN-10 |
| H14 | the flow of a branch that is no potential source | HAN-14 |

## Dependencies

| Depends on | For |
| ---------- | --- |
| `spec-closure`, merged | T53, T731 (the operating-point path), T407, T382, T423 (the `four_diode` twin), phase 10's request and host changes |
| `spice-models`, merged | the device quantities read through the operating-point path; `HarmonicTable` |
| `sweeps-montecarlo-optimization`, its phase 0 (the host core) and its phase 1 (its contract) | the names without `Api`, `RunSink` in `Session::run`, `CompiledDesign` behind `Session::open`. This feature's phase 1 edits `session.rs`, `request.rs`, `lib.rs`, the command line's flag table and `host_surface.tsv`, which those phases also edit, so the contract phases run one after the other (design, "Shared with the sibling") |
| ngspice 47 on `PATH`, built with `sp` | HAN-04, HAN-07 (probed 2026-12-22: `sp` runs) |

## Sources

- `GAPS.md` H2, H4, H14, H16, H17, §4.9; `ROADMAP.md` item 9.
- `docs/spec/part_v_execution.md` §16.3; `docs/spec/part_vi_io.md` §21 rules 5 and 6 and its table.
- Host design "Piperine Host - AS-IS e TO-BE" v2 (2026-12-10), B1, B3, B7, B8, B9, B10 (Q8, Q22, Q24).
- `crates/piperine-solver/src/analyses/sp.rs`; `crates/piperine-api/src/{request.rs,request/rules.rs,session.rs,table.rs,metadata.rs,recorder.rs}`; `crates/piperine-parity/src/{contract.rs,spice/harmonics.rs}`.
- ngspice 47: `src/frontend/fourier.c`, `CKTfour`, `src/spicelib/devices/vsrc/vsrcload.c` (the port at DC), `examples/sp/`.
- `.specs/features/spec-closure/tasks.md` (T51 to T54, T382, T407, T423, T731); `.specs/features/spice-models/tasks.md` (T155, C20).
- `.specs/STATE.md` MD-65, MD-66, MD-88.

---

## Success Criteria

- [ ] `sp_lpf` agrees with the closed form and with ngspice; `four_grid` and `four_diode` agree with ngspice's `.four`.
- [ ] Every twin of `tests/e2e/twins/` prints the bytes it printed before.
- [ ] `host_surface.tsv` has no stale row and no unmapped item.
- [ ] No tolerance was added to or changed in `ToleranceContract`.
