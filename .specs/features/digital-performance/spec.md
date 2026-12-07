# Digital Performance Specification

**Status**: REFINED 2026-12-07, waiting to start. V1 item 4 of `ROADMAP.md` (user, 2026-11-29: "super
importante"): after `device-abi-simplification`, before `spice-models` and `spec-closure`. It starts when
`device-abi-simplification` is on `main`. Design direction: `design.md`. No tasks yet. Four questions wait
for the user ("Open questions for the user" below).

**Approved**: 2026-11-22 - user: "Q1 Sim Q2 Isso, o ABI suporta já Q3 Sim Q4 Ok Q5 Perfeito" (every open question takes its recommended option; the feature stays POSTPONED until after spec-closure and code-clarity).

**Refined**: 2026-12-07, by static analysis of `main` at `d3fcf7220` and of the branch
`feature/device-abi-simplification` at `0d894a025` (`static-analysis.md`). Nothing was built or run: every
figure in this file is the measurement of 2026-11-22 on the machine of that day, **to re-measure** when
the feature's first task starts. What the refinement changed is listed in "Refinement record"; every user
decision is kept as written.

## Decision (user, 2026-11-22, verbatim)

"Escreve a spec do digital-performance e deixa postponed por favor. Coloca no final a ordem topologica
como requisito também, assim matamos a maior parte do problema de performance. Vai ficar para depois do
spec closure pois precisamos primeiro de um bom refactor e de todas as features funcionando antes de
pensar em performance focada no digital"

Earlier, on the topological order: "ordena em topo order e reavalia até convergir ou limite de passos,
assim ele aproveita o cache".

What they settle:

| Answer | Effect |
| ------ | ------ |
| "deixa postponed" | Status POSTPONED; the feature leaves the automatic queue. |
| "Coloca no final a ordem topologica como requisito" | The fused, topologically ordered evaluation (lever L5 of the diagnosis) is a requirement of this feature, its last story (DP-P5), not a later feature as the diagnosis recommended. |
| "reavalia até convergir ou limite de passos" | Fused evaluation re-runs its static order until nothing changes or a bounded number of passes (DP-22, DP-23). |
| "depois do spec closure [...] um bom refactor" | Dependencies: `spec-closure` (item 13) and `code-clarity` close first. |

### Later decision (user, 2026-11-29, recorded in `ROADMAP.md`)

The V1 order after the `code-clarity` review puts `digital-performance` at item 4, "super importante":
after `resolved-nets-bundles` and `device-abi-simplification`, before `spice-models` phase 0 and 9 and
before `spec-closure` + `conformance` (item 6). The user also asked for this refinement before any task
("Refine before execution").

| Decision of 2026-11-22 | After 2026-11-29 |
| ---------------------- | ---------------- |
| "deixa postponed" | The feature is in the V1 queue, at item 4. |
| "depois do spec closure" | It no longer waits for `spec-closure`, which is item 6. |
| "um bom refactor" | Met: `code-clarity` is on `main`. |
| The topological order as the last story, the pass loop, Q1 to Q5 | Unchanged. |

## Problem Statement

The measured diagnosis (`diagnosis.md`, 2026-11-22) finds the digital engine 175x (a 64-bit counter) to
560 000x (10 000 flops) slower per clock cycle than Verilator on the same logic. The generated code is
1 to 8 % of the time; the rest is per-call marshalling, quadratic scheduler paths, per-commit
allocation and observation, and per-microstep scans of the whole design. Worse, a digital-only run holds
every journal entry and every observation until its stop time: 3 M cycles of a counter abort on an
8 GB cap, and a host receives no record until the run ends. The product's target is large, mostly
digital mixed-signal circuits, so this is where it breaks.

The static analysis of 2026-12-07 (`static-analysis.md`) finds the same code paths on `main`, under new
names: the refactor moved types and left the algorithms. Of the diagnosis's causes one is gone (the
canonical check per applied commit), one is removed by the ABI refactor (the shape walks per call), and
three are new: the host's table recorder also holds every change of a printed net, the commits due at
one microstep are settled by a quadratic scan, and each look-ahead instant copies the whole dirty set.

## Goals

- [ ] A digital-only run of any length runs in bounded memory and streams its records (defect fix).
- [ ] The cost per flop update does not grow with the number of flops.
- [ ] The event engine's cost per device call falls from 0.9-2.7 us to at most 300 ns (500 ns for
      the DPWM), with no heap allocation on the call path.
- [ ] Per-microstep work is proportional to what moved, not to the size of the design.
- [ ] Synchronous digital logic of one compiled unit runs as straight-line code in a static topological
      order over a flat state, within 50x of Verilator per cycle on register-heavy designs.
- [ ] Nothing observable changes: every record, observation and error of every existing design is
      byte-identical.

## Non-negotiables

These bind every story; each is also an acceptance criterion (DP-01 to DP-05).

1. **No semantics change.** Records, observations, `HORIZON`, transport (C3), `MERGE` under unknown
   control, `after` delays, rewindable instants and every error code behave exactly as today.
2. **The explicit-unknowns model.** The feature is written against the value model of
   `explicit-unknowns` (no hidden known flag; `Bit` two-state, `Logic` four-state, `Option` explicit)
   and does not reintroduce an implicit unknown.
3. **Parity and twins untouched.** The ngspice parity targets, the transpile goldens, the interpreter
   twins and the buck run are byte-identical; no tolerance moves.
4. **The ABI stays the external boundary.** Fusion happens inside one MSL-compiled unit, which appears
   to the solver as one device honoring the ABI. A foreign device (a native plugin, an OSDI model) is
   never fused and keeps its per-device ABI calls.
5. **The bench harness is the measurement of record.** `crates/piperine-api/tests/digital_bench.rs`
   prints every figure and every gate; a gate is passed only by its printed line.

## Dependencies

| Dependency | Why | State on 2026-12-07 |
| ---------- | --- | ------------------- |
| `explicit-unknowns` merged to `main` | It changes the generated digital code's shape; fusion written before it would be written twice | **Met**: on `main` (`.specs/STATE.md`, delivered 2026-11-22 and 2026-11-23) |
| `code-clarity` | The engine's modules are refactored there; performance work on code about to move is wasted | **Met**: on `main` (V1 item 1) |
| `device-abi-simplification` merged to `main` | It rewrites the call path DP-P3 targets: `RawFunctionFrame` and `RawReactionFrame` with one buffer per read and per write, one commit entry, `DeviceHandle`, `DeviceImplementation`, `DeviceFactory`, the lenses. DP-P3 and DP-P5 are designed against it | **Open**: on `feature/device-abi-simplification` (`0d894a025`), not merged. The only dependency left |
| `spec-closure` | Was "todas as features funcionando antes de pensar em performance" | **No longer a dependency** (user, 2026-11-29): `spec-closure` is V1 item 6, after this feature |

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| L7: parallel partitions of one instant (threads per level or per microstep) | Diagnosis §5: negative today - a call costs about 2 us and an instant holds a handful of calls, so a thread handoff (1 to 10 us) costs more than the work. Worth reconsidering only after DP-P5, on domains of thousands of flops with coarse partitions (Verilator's own `--threads` needs large designs to gain). A future feature. |
| Fusing foreign devices (native plugins, OSDI) | Non-negotiable 4: the ABI is their boundary. |
| Changing the value model to two-state for speed | Non-negotiable 2: `Logic` stays four-state where the source says `Logic`. |
| A cycle-based clock (toggling the clock outside simulated time, as Verilator's testbench does) | The clock is an `Osc` in simulated time; replacing it changes semantics. Its cost is part of the fixed per-cycle cost the gates already include. |
| Analog-side or mixed-signal transient step cost | Owned by `transient-performance`; this feature only helps it through the shared digital machinery. |
| Compile-time cost (6 to 13 s for 10 000 flops, one unexplained 419 s cold compile) | Not a run cost; recorded in the diagnosis, not investigated. A separate item if it recurs. |
| Removing rewindability of instants in mixed runs | A semantic of the owner protocol (non-negotiable 1); only a digital-only run, which is never rewound, may release its journal early. |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Reference machine for absolute gates | AMD Ryzen 5 4600H (the diagnosis machine), release build, best of 3 runs; the load is printed beside the figure | Absolute ns depend on the machine; the diagnosis numbers are from it. **That machine is no longer the development machine (OQ3)** | n |
| Verilator ratios | Measured in the same session with `verilator/run.sh` (Verilator 5.043, flags of the diagnosis §4), so they are robust to the machine | A ratio cancels the machine; the twins already exist | n |
| Streaming granularity of a digital-only run | Records of an instant reach the sink when that instant finishes; the journal is released at the same point | A digital-only run is never rewound, so nothing can retake a finished instant | n |
| Per-call target | 300 ns per device call (500 ns for the DPWM, 7 to 9 commits per edge) | Diagnosis §5 L3: "from 1 to 2.7 us per call to a few hundred ns" | n |
| Default pass bound of fused evaluation | 100 passes, configurable as a run option (the tree has no `SolverConfig` today: run options are `RequestOptions`, beside `maxmicro`) | Verilator's default `--converge-limit` is 100; a levelized domain settles in 1 pass, so the bound only matters for combinational loops. **How it relates to the event engine's bound of 1000 microsteps is OQ1** | n |
| Non-convergence of a fused domain | The run fails with the error the event engine gives for the same design (`E0501`, naming the carriers still changing) | Non-negotiable 1: same outcome as the oracle, no new error | n |
| Constructs fusion does not cover | A reaction or definition that reads `HORIZON`, commits with a nonzero `after`, drives a resolved net, or is under unknown control that needs `MERGE` stays on the event engine; it is never approximated | Exactness first; the design measures how much this leaves out. Two of the four clauses match no MSL code today (Refinement record R7); the design's first cut leaves out more (OQ4) | n |
| What "watches" a net (DP-P3 AC 6, DP-P5 AC 10) | A probe of the run (a printed signal), a record stream the run keeps, the analog boundary, a host waiter or write, and a solver `Sink` that did not say what it reads (it reads everything) | Today every change, firing and commit builds an observation whether or not anything reads it; the host library reads only printed nets, records and traces. **OQ2** | n |

**Open questions:** none - answered 2026-11-22, every recommendation accepted (user: "Q1 Sim Q2 Isso, o ABI suporta já Q3 Sim Q4 Ok Q5 Perfeito"). The table records the questions and the chosen option:

| # | Question | Options | Recommendation |
| - | -------- | ------- | -------------- |
| Q1 | What sizes do we design for? | (a) the bench as is, up to 10 000 flops; (b) add a 100 000-flop case as a scaling gate (flat per-flop cost only, no absolute target); (c) also 1 M flops | **(b).** 10 000 is where today's engine breaks; 100 000 proves the flat cost holds an order further without making the bench minutes long |
| Q2 | Does DP-P5 need a new ABI kernel contract? | (a) no: the fused unit is an ordinary device, its domain function exposed through the existing reaction/function entry points; (b) a new entry kind ("domain kernel") in the ABI, MINOR bump | **(a)**, and (b) only if the design proves (a) cannot carry it, coming back to the user as a question. Non-negotiable 4 already holds either way |
| Q3 | DP-P5's Verilator gates: are they right? | (a) register-heavy cases (`flops*`, `pipeline*`) within 50x of Verilator per cycle, small cases (`counter64`, `fsm`, `dpwm`, `chain*`) within 100x; (b) tighter, 10x everywhere; (c) no ratio gate, only the speed-up over the event engine | **(a).** The diagnosis estimates L5 at 20x to 100x over the event engine, which lands near (a); 10x is the aim, printed but not gated |
| Q4 | How is DP-P6's per-domain choice (full re-evaluation vs change tracking) made? | (a) a static rule at compile time (e.g. the share of the domain's state written every edge) with an override in `SolverConfig`; (b) measured at run time and switched; (c) always full re-evaluation | **(a).** Deterministic, testable, and the override lets the bench force both modes to check the rule's choice |
| Q5 | Order of delivery inside the feature | (a) DP-P1 to DP-P4 first, measured, then DP-P5/DP-P6; (b) DP-P5 directly, skipping the event-engine work | **(a).** DP-P1 is a defect; the event engine is the oracle of DP-P5 and must be fast enough to verify it on the large cases |

### Open questions for the user (refinement, 2026-12-07)

Each would change an approved decision or a number the user accepted, so none is applied. The design
direction is written so that either answer lands without a redesign.

| # | Question | What the code shows | Options | Recommendation |
| - | -------- | ------------------- | ------- | -------------- |
| OQ1 | Is the pass bound of a fused domain (100) a bound of its own, or the session's microstep bound? | One pass of a fused domain is one microstep of the event engine (reactions on one snapshot, commits applied, definitions in order). The event engine fails with `E0501` at `maxmicro` microsteps, 1000 by default (`DigitalLimits::max_delta_cycles`; `docs/spec` Appendix C.2). A design that goes quiet in 101 to 1000 microsteps runs on the event engine and would fail fused at 100, which breaks DP-P5 AC 4 and AC 7 and non-negotiable 1. Part V I7: "Raising a bound never changes a result that did not hit it" | (a) one bound: a fused domain uses the session's microstep bound (`maxmicro`, default 1000), and the 100 of this spec is dropped; (b) keep 100 as a separate run option, and a domain that reaches it is run again on the event engine from the start of the instant, so 100 is a threshold of speed and never an error; (c) lower the event engine's default to 100 too, which is a spec amendment (Appendix C.2) and changes `E0501` for existing designs | **(a).** Exact by construction, one option instead of two, and no design that passes today can fail. (b) needs both forms of the state alive at once |
| OQ2 | What does "every observation byte-identical" compare (DP-NN AC 1, DP-P5 AC 7), once unwatched nets build no observation (DP-P3 AC 6, DP-P5 AC 10)? | The solver's `Sink` receives every change, firing and commit today, by name. The host library reads only the changes of printed nets, records and traces (`RecordDelivery`); tests read more. A fused domain cannot report each internal commit with its instance, reaction and statement without undoing the fusion | (a) a `Sink` states what it reads; one that states nothing reads everything, and then nothing is filtered and nothing is fused. The host library states: printed nets, the kept record streams, traces. "Byte-identical" compares what the sink reads; (b) filter nothing: the fused unit reports every internal change and commit (the gain of DP-P5 is mostly lost); (c) observations of unwatched nets are dropped for every sink (existing solver tests change) | **(a).** No host or test sees a difference unless it asks for less; the product path (`Session::run`) gets the whole gain |
| OQ3 | Which machine holds the absolute gates (300 ns and 500 ns per call, the ns/cycle table)? | The development machine is now an Intel Core i5-13420H; the diagnosis and every figure of this spec are from an AMD Ryzen 5 4600H. `verilator` and `gdb` are not installed on it | (a) re-measure the baseline on the new machine in the first task, keep the gates as ratios to that baseline (ns per call at most the baseline divided by the factor each gate implies today, 3x to 9x), and install Verilator 5.043 for the ratio gates; (b) keep 300 ns and 500 ns as absolute numbers on the new machine; (c) find the old machine for the gates | **(a) for the baseline, then the user confirms the absolute numbers** once the first task prints them. Until then the gates of this file stand as written |
| OQ4 | How much may the first cut of fusion leave on the event engine? | The design direction fuses an instance whole or not at all, and leaves out any instance with a reaction that emits a record, has an analog part, or holds one of the constructs of DP-P5 AC 5. The oscillator of every bench case (`clk <- !clk after ...`) is such an instance and stays on the event engine; the DPWM of the buck has a monitor that emits records | (a) accept the conservative first cut; the fusion report prints what stayed out and why, and the Verilator gates of DP-P5 decide whether more is needed; (b) require records and partial instances fused from the start | **(a).** It is exact, and the gates already measure whether it is enough |

### User answers (2026-12-07)

| # | Answer (user, verbatim where quoted) | Effect |
| - | ------------------------------------ | ------ |
| OQ1 | "O número de passos são reruns do mesmo design até estabilizar [...] o Verilator [...] faz a avaliação em ordem topologica A B C e depois volta pra outra back edge e reavalia até os resultados estarem estáveis ou estourar o tempo. Assim aproveita a localidade de cache mesmo que execute várias vezes. Entre módulos, pode continuar do jeito que está, ainda é correto." | Inside one fused unit the passes are re-runs of the whole static order, in one call, until no value changes or the bound is reached (Verilator-style, for cache locality). This overrides design.md §8.6's reading of DP-P5 AC 3 as one pass per engine microstep. Between units and devices, the event engine's microsteps stay as today. The bound is counted against the session's microstep bound (`maxmicro`), so no design that runs today fails fused (Part V I7). An intra-instant change of a net the sink reads must still reach the sink as the event engine delivers it; the DP-P5 differential test (fusion on vs off) holds that. |
| OQ2 | (a), as recommended | A `Sink` states what it reads; stating nothing means everything, and then nothing is filtered or fused. |
| OQ3 | "Vamos instalar o verilator e o GDB, fazer um run antes e um depois. O importante aqui é o resultado assintotico (trend) e comparar com o run do Verilator. Mesmo se formos um 2 ou 3 vezes mais lentos que o verilator e nos comportarmos assintoticamente igual, estarei SUPER feliz." | Install Verilator and gdb. The bench runs once before the feature's work and once after it, on this machine, against the Verilator twins of the same session. The gates of record become trends: our cost per cycle must grow with design size like Verilator's (the same slope over the `flops`/`pipeline`/`chain` series, 100 to 100 000), not a fixed ratio. The constant factor is printed, with 2x to 3x of Verilator as the aim. The absolute ns-per-call figures are printed, not gated. |
| OQ4 | Open: the user asked for the consequences of fusing reactions that emit records ("Isso é comum até no design digital para verificação, pq não deixar?"). The other exclusions (analog part, `after`, `HORIZON`, resolved nets) stay as designed: "O restante estamos ok em deixar separado". | Pending the user's answer on records. |

---

## User Stories

### P1: Bounded memory and streamed records for a digital-only run ⭐ MVP (DP-P1, lever L1)

**User Story**: As a designer simulating a large, mostly digital circuit, I want a digital-only run of
any length to complete in constant memory and to hand me its records while it runs, so that long runs
are possible at all.

**Why P1**: It is a defect, not an optimization: 3 M cycles of a counter abort, 20 M reach 20 GB.
Every other lever is moot while memory grows with time.

**Acceptance Criteria**:

1. WHEN `counter64` runs 20 000 000 cycles under `ulimit -v` of 2 GiB THEN the bench SHALL complete the run and print the probe's final value equal to the cycle count.
2. WHEN `counter64` runs 2 000 000 cycles and then 20 000 000 cycles THEN the bench SHALL print a peak-memory difference between the two runs of at most 16 MiB (today: 3.7 KiB per cycle).
3. WHEN `flops1000` runs 1 000 and then 10 000 cycles THEN the bench SHALL print a peak-memory difference between the two runs of at most 16 MiB (today: about 1.2 KiB per flop update).
4. WHILE a digital-only run is in progress the engine SHALL deliver the records of each instant to the `RecordSink` when that instant finishes, before the next instant starts.
5. WHEN a digital-only instant finishes THEN the engine SHALL release that instant's store and queue journal entries and its observations.
6. WHILE an analog unknown exists in the design the engine SHALL keep today's checkpoint and rewind behavior of the owner protocol unchanged.
7. WHILE a run is in progress the host's table recorder SHALL hold, for each printed net, at most one change per row of the print grid still to be made (one change in all when the run has no grid), whatever the number of changes between two accepted steps. *(added by the refinement, R3)*

**Independent Test**: run the long `counter64` case under the memory cap and a sink that records the
simulated time of each record together with the engine's current time; the run completes, the memory
line passes, and no record arrives more than one instant late.

---

### P1: No quadratic path in the reaction and commit path (DP-P2, lever L2)

**User Story**: As a designer of register-heavy logic, I want the cost per flop update to stay the same
whether the design has 100 or 10 000 flops, so that big designs are not disproportionately slow.

**Why P1**: The per-flop cost grows 3x from 100 to 1 000 flops and 14x from 1 000 to 10 000; one cycle
of 10 000 flops costs 1.9 s. "Big" is exactly where it breaks.

**Acceptance Criteria**:

1. WHEN the bench runs `flops100`, `flops1000` and `flops10000` THEN it SHALL print a ns-per-flop-update for `flops10000` at most 1.5x that of `flops100`.
2. WHEN the bench runs `pipeline100` and `pipeline1000` THEN it SHALL print a ns-per-stage for `pipeline1000` at most 1.5x that of `pipeline100`.
3. WHERE the Q1 100 000-flop case exists, WHEN the bench runs it THEN it SHALL print a ns-per-flop-update at most 1.5x that of `flops100`.
4. The engine SHALL compute the `HORIZON` caps of one microstep's reactions in time O(J log J) for J reactions, and SHALL re-call with a capped horizon only the reactions that read `HORIZON`.
5. The queue SHALL apply transport (C3) to a new commit in time independent of the number of pending commits.
6. The engine SHALL look up a net's layout in constant time at run time, and SHALL find the net of a host write by its name in constant time. *(refined, R4: no commit looks a layout up today; the remaining callers are host writes)*
7. The engine SHALL name an observation by its net id at run time, with no scan of net names.
8. The engine SHALL settle the K commits due at one microstep, each on its net, in time O(K). *(added by the refinement, R5)*
9. WHEN one device of a design reads the `HORIZON` aspect (a run-ahead device: an MCU emulator of `arduino-simulator` or `esp32-simulator` behind `device-plugins`, or the hand-written run-ahead counter of the Book's "Writing a device") THEN the `HORIZON` fixed point SHALL re-call only the reactions that read `HORIZON`, and the bench SHALL print a ns-per-flop-update for `flops10000` with one such device added at most 1.2x that of `flops10000` without it. *(added 2026-12-07 at the user's request, R11)*

**Independent Test**: the three `flops` cases and the two large `pipeline` cases in one bench run; the
ratio lines pass and every probe matches its expected value.

---

### P1: An allocation-free device call path (DP-P3, lever L3)

**User Story**: As a designer, I want each device call to cost what the logic costs plus a small
constant, so that the event engine is three to ten times faster on every design.

**Why P1**: The call protocol is 47 to 57 % of the time on most cases and allocation 36 to 47 %.

**Acceptance Criteria**:

1. WHEN the bench runs every case THEN it SHALL print a ns-per-call of at most 300 ns for every case except `dpwm`.
2. WHEN the bench runs `dpwm` THEN it SHALL print a ns-per-call of at most 500 ns.
3. WHEN `counter64` and `dpwm` run 10 000 cycles after 1 000 warm-up cycles with a sink that drops records THEN the counting-allocator line SHALL print fewer than 0.01 heap allocations per device call over those 10 000 cycles. The line counts the allocations of the host process: the solver, the caller and the host library. *(refined, R6: the device library is a `cdylib` with its own allocator, which the bench's counter does not see)*
4. The engine SHALL compute the cell lengths and offsets of every device's shape once at bind, and SHALL NOT walk or validate a shape on a call.
5. The solver SHALL take no lock on a call of an instance that only the digital side holds, and SHALL take the lock of an instance shared with the analog side at most once per instant. The device side keeps one unwind guard per entry, as the ABI requires (no call unwinds across the boundary). *(refined, R6; the approved text was: "The engine SHALL take the device-call lock and the unwind guard at most once per instant, not once per call.")*
6. WHERE no probe, record, analog boundary or host watches a net, the engine SHALL NOT build an observation for a change of that net.
7. WHEN the entries of a device type made with `DeviceImplementation` run a function, and a reaction that makes one commit of at most 16 bytes, under a counting allocator in the same process, THEN the thunk, the lens and the generated runtime's commit list SHALL allocate nothing. *(added by the refinement, R6: the device-side half of AC 3)*

**Derived ns/cycle gates** (from the calls per cycle of the diagnosis §2.1; the bench prints both):

| case | ns/cycle measured 2026-11-22 (to re-measure) | gate ns/cycle |
| ---- | -------------- | ------------- |
| counter64 | 10 504 | 2 100 |
| fsm | 12 807 | 2 100 |
| pipeline10 | 62 786 | 14 100 |
| pipeline100 | 550 003 | 122 100 |
| pipeline1000 | 13 730 296 | 1 202 100 |
| flops100 | 459 466 | 92 100 |
| flops1000 | 13 962 779 | 902 100 |
| flops10000 | 1 946 752 146 | 9 002 100 |
| chain10 | 21 000 | 5 100 |
| chain100 | 103 031 | 32 100 |
| chain1000 | 896 327 | 302 100 |
| dpwm | 35 361 | 6 500 |

**Independent Test**: one full bench run plus the allocation-count run; every ns-per-call and
allocation line passes.

---

### P2: Per-microstep work proportional to activity (DP-P4, lever L4)

**User Story**: As a designer of a large design where little moves per edge, I want a microstep to cost
what moved, so that idle logic costs nothing.

**Why P2**: Small today, but after DP-P2 and DP-P3 the O(design) scans per microstep dominate large
sparse designs.

**Acceptance Criteria**:

1. WHEN the bench runs `sparse10000` (the `counter64` design plus 10 000 flops whose clock never moves) THEN it SHALL print a ns-per-cycle at most 1.2x that of `counter64` in the same run.
2. The engine SHALL find the functions to evaluate in a microstep from a worklist of dirty functions in level order, not from a walk of the whole order.
3. The engine SHALL find the reactions to call in a microstep from the readers of the event nets that fired, not from a scan of every instance.
4. The engine SHALL find the fired and boundary changes of a microstep from a list of changed nets, not from a scan of every net.
5. The engine SHALL take the mark of a look-ahead instant, and answer whether an instant is due, in time independent of the number of functions and nets of the design. *(added by the refinement, R8)*

**Independent Test**: `sparse10000` against `counter64` in one bench run.

---

### P2: Topological-order fused evaluation of a compiled unit's digital circuit (DP-P5, lever L5)

**User Story**: As a designer of a large synchronous digital block, I want the digital circuit of one
compiled unit evaluated as straight-line code in a static topological order over a flat contiguous
state, re-evaluated until it converges or a bounded number of passes, so that the CPU cache is used
the way Verilator uses it and most of the remaining gap closes.

**Why P2**: The user's requirement: "ordena em topo order e reavalia até convergir ou limite de passos,
assim ele aproveita o cache"; "assim matamos a maior parte do problema de performance". It comes last
because the event engine of DP-P1 to DP-P4 is its exactness oracle.

**Acceptance Criteria**:

1. WHEN a unit is compiled THEN the compiler SHALL compute a static topological order of the unit's fusable definitions and reactions and SHALL store it in the compiled unit.
2. WHEN a fused domain is triggered THEN the unit SHALL evaluate the domain's reactions two-phase (every next value computed from the registered state, then every commit applied) followed by its definitions in the static order, over one flat contiguous state.
3. WHEN one pass of a fused domain changes any value its own order reads THEN the unit SHALL run the order again, until a pass changes nothing or the pass bound (default 100, set as a run option) is reached. *(the bound's relation to the microstep bound: OQ1)*
4. IF a fused domain still changes after the pass bound THEN the run SHALL fail with the error the event engine gives for the same design (`E0501`, naming the carriers still changing).
5. IF a definition or reaction reads `HORIZON`, commits with a nonzero `after`, drives a resolved net or needs a `MERGE` under unknown control THEN the compiler SHALL leave it on the event engine and SHALL print it in the unit's fusion report.
6. The fused unit SHALL appear to the solver as one device honoring the ABI, and a foreign device SHALL NOT be fused.
7. WHEN the same design runs fused and with fusion off THEN every record, observation and error SHALL be byte-identical between the two runs, for every design of the digital test corpus, every bench case and the buck. *(which observations a run has: OQ2)*
8. WHERE fusion is turned off by the run option the engine SHALL run every device on the event engine, as the exactness oracle.
9. WHILE a fused unit runs in a mixed-signal transient the unit SHALL honor the owner protocol's checkpoint and rewind of its whole flat state.
10. WHERE no probe, record, analog boundary or host watches a net of a fused domain, the unit SHALL NOT emit an observation for it.
11. WHEN the bench runs `flops1000`, `flops10000`, `pipeline100` and `pipeline1000` with the Verilator twins in the same session THEN it SHALL print a ratio to Verilator per cycle of at most 50x for each (Q3).
12. WHEN the bench runs `counter64`, `fsm`, `dpwm` and the `chain*` cases with the Verilator twins in the same session THEN it SHALL print a ratio to Verilator per cycle of at most 100x for each (Q3).

**Independent Test**: the differential run (fusion on against fusion off) over the digital corpus is
byte-identical; the bench prints the ratio lines and they pass.

---

### P3: Per-domain choice of full re-evaluation or change tracking (DP-P6, lever L6)

**User Story**: As a designer, I want each fused domain to use whichever of full re-evaluation or change
tracking is cheaper for it, so that datapaths and sparse control logic are both fast.

**Why P3**: 1x to 3x per domain, only after DP-P5 exists (diagnosis §5).

**Acceptance Criteria**:

1. WHEN a fused domain is compiled THEN the compiler SHALL choose full re-evaluation or change tracking for it by the rule of Q4 and SHALL print the choice and its reason in the fusion report.
2. WHERE the run option forces a mode for every domain the unit SHALL use that mode.
3. WHEN a design runs with each forced mode and with the chosen one THEN every record, observation and error SHALL be byte-identical across the three runs.
4. WHEN the bench runs `fsm`, `pipeline100` and `flops1000` in both forced modes and in the chosen one THEN it SHALL print a chosen-mode ns-per-cycle at most 1.1x the faster forced mode for each.

**Independent Test**: the three-mode differential run and the bench mode lines.

---

### Cross-cutting: the non-negotiables and the bench of record (DP-NN)

**Acceptance Criteria**:

1. The feature SHALL leave every record, observation and error code of every existing design byte-identical.
2. The feature SHALL leave the ngspice parity targets, the transpile goldens, the interpreter twins and the buck run byte-identical, with no tolerance changed.
3. The engine SHALL NOT reintroduce a hidden known flag or an implicit unknown in the generated digital code.
4. WHEN the bench runs THEN it SHALL print, for every case, its figures, the gate each figure is held to and `PASS` or `FAIL` beside it.
5. WHERE `DIGITAL_BENCH_GATE=1` is set, IF any printed gate is `FAIL` THEN the bench SHALL exit non-zero.
6. WHERE `verilator` is not on `PATH` the bench SHALL print the ratio gates as `SKIPPED (no verilator)` and SHALL NOT count them as passed.

---

## Edge Cases

- IF a digital-only run is stopped by the host before its stop time THEN the engine SHALL have delivered the records of every finished instant.
- IF a fused domain's combinational part is a loop that settles in more than one pass THEN the unit SHALL give the values the event engine gives (DP-P5 AC 7).
- WHEN a design has no fusable logic THEN the unit SHALL run entirely on the event engine and the fusion report SHALL say so.
- WHEN a unit holds two clock domains THEN each SHALL be a separate fused domain with its own trigger.
- IF a digital-only run reaches an instant the look-ahead does not run (an `IRREVERSIBLE` reaction, a host waiter, a `FINISH`) THEN the engine SHALL have delivered the records of every instant before it when that instant runs. *(added by the refinement: the look-ahead of a digital-only run stops there today, `engine/advance.rs`)*
- IF a reaction reads `HORIZON` in a digital-only run THEN it SHALL read the value it reads today: the cap of a look-ahead stays the step's end, whatever the granularity records are delivered at. *(added by the refinement: only hand-written devices read `HORIZON` today)*

## Implicit-requirement sweep

| Dimension | Resolution |
| --------- | ---------- |
| Input validation & bounds | Pass bound (DP-P5 AC 3, 4), memory bound (DP-P1). |
| Failure / partial-failure | Non-convergence fails as the oracle does (DP-P5 AC 4); a stopped run keeps finished records (Edge Cases). |
| Idempotency / retry | N/A because a run is deterministic and the feature adds no retried operation. |
| Auth / rate limits | N/A because the engine has no caller identity. |
| Concurrency / ordering | Single-threaded; ordering is the static order (DP-P5 AC 1) and the oracle's (AC 7); parallelism is out of scope (L7). |
| Data lifecycle | Journals and observations released per instant in digital-only runs (DP-P1 AC 5); kept in mixed runs (AC 6). |
| Observability | The bench lines (DP-NN AC 4); the fusion report (DP-P5 AC 5, DP-P6 AC 1). |
| External-dependency failure | Verilator missing (DP-NN AC 6). |
| State-transition integrity | Checkpoint and rewind of the fused state (DP-P5 AC 9). |

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| DP-01 | DP-NN: records/observations/errors unchanged | - | Refined, no task |
| DP-02 | DP-NN: parity, goldens, twins, buck unchanged | - | Refined, no task |
| DP-03 | DP-NN: explicit-unknowns model kept | - | Refined, no task |
| DP-04 | DP-NN: bench prints gates, exit on fail | - | Refined, no task |
| DP-05 | DP-NN: Verilator missing is skipped, not passed | - | Refined, no task |
| DP-06 | P1: DP-P1 long run completes under cap | - | Refined, no task |
| DP-07 | P1: DP-P1 constant memory (counter, flops) | - | Refined, no task |
| DP-08 | P1: DP-P1 records streamed per instant | - | Refined, no task |
| DP-09 | P1: DP-P1 journal released; mixed runs unchanged | - | Refined, no task |
| DP-10 | P1: DP-P2 flat per-flop and per-stage cost | - | Refined, no task |
| DP-11 | P1: DP-P2 `HORIZON` caps O(J log J), re-call only readers | - | Refined, no task |
| DP-12 | P1: DP-P2 transport per push independent of pending | - | Refined, no task |
| DP-13 | P1: DP-P2 net layout and observation by id | - | Refined, no task |
| DP-14 | P1: DP-P3 ns-per-call gates | - | Refined, no task |
| DP-15 | P1: DP-P3 allocation-free call path | - | Refined, no task |
| DP-16 | P1: DP-P3 shapes bound once, lock once per instant | - | Refined, no task |
| DP-17 | P1: DP-P3 observations only for watched nets | - | Refined, no task |
| DP-18 | P2: DP-P4 `sparse10000` within 1.2x of `counter64` | - | Refined, no task |
| DP-19 | P2: DP-P4 worklists for functions, reactions, changes | - | Refined, no task |
| DP-20 | P2: DP-P5 static topological order in the unit | - | Refined, no task |
| DP-21 | P2: DP-P5 two-phase flat-state evaluation | - | Refined, no task |
| DP-22 | P2: DP-P5 re-evaluate to convergence or pass bound | - | Refined, no task |
| DP-23 | P2: DP-P5 non-convergence fails as the oracle | - | Refined, no task |
| DP-24 | P2: DP-P5 unfusable constructs stay on the event engine | - | Refined, no task |
| DP-25 | P2: DP-P5 one device under the ABI, no foreign fusion | - | Refined, no task |
| DP-26 | P2: DP-P5 byte-identical to the event engine oracle | - | Refined, no task |
| DP-27 | P2: DP-P5 checkpoint/rewind of the flat state | - | Refined, no task |
| DP-28 | P2: DP-P5 Verilator ratio gates (50x / 100x) | - | Refined, no task |
| DP-29 | P3: DP-P6 per-domain mode, forced modes, identical output | - | Refined, no task |
| DP-30 | P3: DP-P6 chosen mode within 1.1x of the faster | - | Refined, no task |
| DP-31 | P1: DP-P1 the host's recorder holds a bounded number of changes (AC 7) | - | Refined, no task |
| DP-32 | P1: DP-P2 the commits due at a microstep settle in O(K) (AC 8) | - | Refined, no task |
| DP-33 | P1: DP-P3 the device side of a call allocates nothing (AC 7) | - | Refined, no task |
| DP-34 | P2: DP-P4 per-instant work independent of the design's size (AC 5) | - | Refined, no task |
| DP-35 | P1: DP-P2 one `HORIZON` reader costs only its own re-calls (AC 9) | - | Refined, no task |

**Coverage:** 35 total, 0 mapped to tasks (no task planned yet).

## Refinement record (2026-12-07)

What changed against the approved text of 2026-11-22, and the evidence. Sections are those of
`static-analysis.md`.

| # | Change | Why | Evidence |
| - | ------ | --- | -------- |
| R1 | Status, dependencies and the later decision of 2026-11-29; the "refine before execution" banner removed | The ROADMAP order of 2026-11-29; `explicit-unknowns` and `code-clarity` are on `main` | `ROADMAP.md` "V1 order"; `.specs/STATE.md` |
| R2 | Names: `SolverConfig` is "a run option" (`RequestOptions`); the solver's `Sink` and `RecordDelivery` carry records to the `RecordSink`; `Delivery` is `SinkDelivery`, `Digital` is `EngineDigital`, `Handle` is `DeviceHandle` on the ABI branch | The types were renamed or never existed under the old name | §7, §2 |
| R3 | DP-P1 AC 7 added (DP-31) | `Recorder::changes` holds one entry per change of a printed net between two accepted steps, and a digital-only run has one step. Without it DP-P1 AC 2 cannot pass for a printed net that changes every cycle | §3, N1 |
| R4 | DP-P2 AC 6 widened to the name lookup of a host write | `check_canonical` is gone; `net_layout` and the name scan of `net_bytes` are called per host write only | §4.3 |
| R5 | DP-P2 AC 8 added (DP-32) | `apply_due` finds each commit's net by a linear scan of the nets already settled: K²/2 comparisons per microstep | §4.5, N2 |
| R6 | DP-P3 AC 3 scoped to the host process, AC 5 reworded, AC 7 added (DP-33) | The device library has its own allocator; the ABI requires an unwind guard per entry on the device side; the lock exists for instances the two sub-solvers share | §5.2, §5.3 |
| R7 | No text changed: two clauses of DP-P5 AC 5 and of non-negotiable 1 match no MSL code today | `MERGE` has no code since `explicit-unknowns`; no MSL-compiled reaction reads `HORIZON` (only hand-written devices do). Both stay in the text as the user approved them: they bind foreign and future code | §4.1, §7 |
| R8 | DP-P4 AC 5 added (DP-34) | Each look-ahead instant copies the dirty set and scans it once more; `sparse10000` cannot stay within 1.2x of `counter64` otherwise | §6, N3 |
| R9 | No text changed: the bench of record must be rewritten before it can print a gate | The harness of 2026-11-22 does not compile against `main` (renamed host types, three free functions, `known_or`) and lacks `sparse10000` and the 100 000-flop case | §8, N4 to N6 |
| R10 | Figures labelled "measured 2026-11-22, to re-measure" | Nothing was run for this refinement, and the machine changed (OQ3) | §8, N7 |
| R11 | DP-P2 AC 9 added (DP-35) | `HORIZON` exists for run-ahead devices, chiefly the MCU emulators of `arduino-simulator` and `esp32-simulator` (through `device-plugins`), which run their firmware ahead to the horizon. No MSL design reads it today, so without this criterion the fixed point's cost with one such device in a large design would go unmeasured, and a design with one MCU would fall back to today's cost. The bench case adds one hand-written `HORIZON`-reading device (a fixture, like the Book's run-ahead counter) to `flops10000`. The known `HORIZON` run-ahead defect (abi.md R5: the horizon is the end of the tentative step, also with a `cross`) stays owned by `device-plugins` | user, 2026-12-07; `.specs/features/arduino-simulator/discussion.md`; `.specs/features/device-plugins/idea.md` |

## Sources

- `.specs/features/digital-performance/diagnosis.md` - the measured diagnosis: findings 1-4, the
  numbers of §2.1/§2.2 every gate derives from, the levers L1-L7 and the reason L7 is deferred.
- `.specs/features/digital-performance/static-analysis.md` - the audit of 2026-12-07: where each cost
  lives on `main` and on the ABI branch, per lever, with file and line.
- `.specs/features/digital-performance/design.md` - the design direction of 2026-12-07.
- `crates/piperine-api/tests/digital_bench.rs` - the bench of record (cases, cycles, calls per cycle).
  Not on `main`: its text of 2026-11-22 is `git show 44ec126a7:crates/piperine-api/tests/digital_bench.rs`,
  and the feature's first task writes it again against the code of the day (Refinement record R9).
- `~/Git/piperine-abi`, branch `feature/device-abi-simplification` at `0d894a025` - the device ABI the
  call path is designed against.
- `.specs/features/digital-performance/verilator/` - the Verilator twins (`gen.py`, `run.sh`).
- `.specs/features/digital-performance/profile/` - the gdb-sampling profile scripts.
- `docs/spec/part_v_execution.md` - `E0501` (the microstep loop bound) and the instant loop.
- User decisions of 2026-11-22 quoted above.

## Success Criteria

- [ ] A 20 M-cycle digital-only run completes under a 2 GiB cap.
- [ ] Every bench gate prints `PASS` on the reference machine.
- [ ] The fused and event-engine runs of every digital design are byte-identical.
- [ ] Register-heavy designs run within 50x of Verilator per cycle (aim: 10x, printed, not gated).
