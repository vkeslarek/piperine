# Spice Models: the Scale Spike (T17)

Taken by T17 on 2026-12-10, on `feature/spice-models` at `1687a2691` plus T17's test. It measures N18 (design §8): a module of 900 params with an `analog` block of thousands of `let`s, on the compiled backend.

## Verdict

**The spike's model does not compile.** `rustc` takes more than 2.5 GB, then more than 8 GB at a third of the model's size, and more than 17 GB after five minutes at its full size: the stage fails the bound of the task (2.5 GB; baseline.md sets no time bound for the spike, so the memory bound of the task is the bound). Three front-end stages grow quadratically or worse on the way there, and a body `let` read twice by the next grows exponentially. The runs themselves cost nothing: an operating point, a DC sweep, an AC sweep and a transient of the model that compiles take under 0.1 s together.

So R1 (design §10) holds: **the compact models of phases 11 to 16 (BSIM1 to BSIM4, VBIC, HICUM, the SOI models, HiSIM) cannot be written until V27 is closed**, and V28 to V30 decide how long such a model takes to open. The four findings are `GAPS.md` V27 to V30, owner `front-end-scaling` phase 7 (the feature that holds the front end's scaling work, `ROADMAP.md` item 7), which the compact models of phases 11 to 16 wait for. The smaller models of phases 1 to 10 are expected to fit: a block of 100 `let`s compiles in 20 s and 400 MB and one of 300 in 150 s and 1.4 GB, so a family whose model passes a few hundred `let`s measures its compile in its first task.

## The model

`ScaleFixture` of `crates/piperine-parity/tests/source_execution/scale.rs` writes it; `tests/scale/compact.msl` is the committed full size, held fresh by a test (`PIPERINE_WRITE_SCALE_FIXTURE=1` writes it again).

| Part | Size | Shape |
| --- | --- | --- |
| params | 900 | four `i32` selectors (`mobmod`, `capmod`, `noimod`, `tempmod`) and 896 reals |
| body `let`s | 60 per selector, 240 | a chain per selector; each link picks one of three forms of two params by its selector and reads the link before it once |
| `analog` block | 3,000 `let`s (and `vgs`, `vds`, `vbs`) | 30 chains of 100; each link one of five bounded forms of the one before: `sqrt`, `ln(1 + exp(..))`, an `if` on `vds`, an `exp` with a probe term, a `sqrt` of a sum; each chain starts from the three bias voltages and the end of the one before, and reads a body `let` |
| internal nodes | 4 | `di`, `si`, `gi`, `bi`, each behind a series resistance |
| `ddt` states | 12 | a charge across each of six terminal pairs, twice, scaled by the end of a chain |
| noise sources | 14 | white and flicker, across the six pairs and the two series resistances |

"60 body `let`s per selector" is read as a chain of 60 per selector whose links branch on it, the shape of BSIM's size- and temperature-dependent parameters. Each link reads the one before it once: a link that reads it twice is finding V28, which would stop the measurement before any other stage.

The bench places it between a drain supply at 1 V and a gate supply at 0.8 V, each stepped by 0.2 V over 1 ns in a transient and each with a unit AC stimulus. The analyses: an operating point; a DC sweep of the drain supply from 0 to 1.2 V in 13 points; an AC sweep of 31 points from 1 kHz to 1 GHz; a transient of 5 ns with steps of at most 50 ps.

## How it was measured

Each stage runs in the test's thread. `thread` is the thread's processor time (`/proc/thread-self/schedstat`); `children` is the processor time of the compilers the stage starts (`utime` + `stime` of each child of the process whose command line names the stage's own cache directory, read every 20 ms with its `VmHWM`: `rustc`, without the linker it runs; a compile another test of the binary runs at the same time is not counted); `peak` is the process's peak resident memory in the stage (`VmHWM` after `clear_refs`); `child peak` the largest `VmHWM` of one of those compilers. The rows of 300 `let`s and more were taken before the count was narrowed to the stage's own compilers, as `cutime` + `cstime` of `/proc/self/stat`, with each size measured alone in its process. The machine ran other lanes' builds throughout (load average 15 to 40 on 12 cores), so wall time is two to four times the processor time and only processor time and memory are reported as the result. The runs go through `/var/tmp/piperine-lowmem.sh 2500M` (the task's bound) except where a larger cap is named. The test build is debug, as `cargo test` builds it; the generated library is built by `rustc -C opt-level=2` in both builds. Commands: `PIPERINE_SCALE_SPIKE_CHAINS=<n> /var/tmp/piperine-lowmem.sh 2500M cargo test -p piperine-parity --test source_execution scale::the_size_the_variable -- --nocapture` (add `--release` for the release rows).

`compile` holds a second print of the design (the transpiler prints it again before `rustc`) and `rustc` itself.

## The numbers

Processor time in seconds, memory in MiB, by the size of the `analog` block (chains of 100 `let`s; every other part at full size). The interpreter is a separate section.

| Stage | 100 `let`s | 300 | 1,000 | 3,000 (debug) | 3,000 (release) |
| --- | --- | --- | --- | --- | --- |
| elaborate | 2.0 (45) | 7.4 (63) | 34 to 41 (127) | 125 (299) | 36 (283) |
| plan | 0.1 (45) | 1.1 (88) | 7 to 9 (318) | 32 (1,156) | 5.5 (1,138) |
| print | 0.2 to 0.3 (46) | 2.3 (67) | 18 to 21 (160) | 192 (464) | 43 (446) |
| compile: `rustc` | 17 to 24, peak 390 to 405 | 147, peak 1,354 | **killed above 8 GB** after about 15 min | **killed above 2.5 GB**; above 17 GB after 5 min uncapped (the CLI run) | **killed above 2.5 GB** |
| bind | 0.01 | 0.01 | – | – | – |
| operating point | < 0.01 | < 0.01 | – | – | – |
| DC sweep, 13 points | 0.01 | 0.02 | – | – | – |
| AC sweep, 31 points | < 0.01 | < 0.01 | – | – | – |
| transient, 5 ns | 0.04 to 0.09 | 0.09 | – | – | – |

The generated Rust of the full model is 112,699 lines (7.4 MB); one function, `terms_block<R: RuntimeReal>`, the whole `analog` block generic over the dual numbers, is 108,074 of them. The 1,000-`let` row ran under an 8 GB cap after the 2.5 GB cap killed it; the 3,000-`let` CLI run (`piperine run --backend rust`, no cap) was stopped at 17.6 GB with 1 GB left on the machine.

Growth from 100 to 3,000 `let`s (thirty times the block): elaboration about 60 times, the plan about 300 times, the print about 800 times; `rustc` grows about 6 times in time and 3.5 times in memory from 100 to 300 `let`s, faster than the block.

The kept test, at 100 `let`s, four runs at load 15 to 74, ratio of each stage's processor time to the reference (a parse of the same model, 0.52 to 0.83 s): elaborate 2.4 to 3.7, plan 0.2, print 0.3 to 0.6, compile 25 to 34, every analysis 0.1 or less; a fifth run inside the whole `source_execution` target at load 77 passed. Its bounds are twice the largest ratio, rounded up (8, 1, 2, 80), and 0.5 for the stages under a tenth of the reference; and 2.5 GB of memory for every stage, `rustc` included. The whole test takes about 16 s.

### The interpreter

The interpreter refuses the model by name: `i32` params ("the interpreter runs `f64` and `bool` params only"), `noise` and `now()` ("the M1 analog subset only"); `GAPS.md` §4.7 holds it, and interpreter-removal (MD-92) deletes it, so no interpreter test is written. A variant with `f64` selectors, no noise and a constant supply ran on it through the CLI (debug): an operating point in 147 s of processor time and 1.17 GB, an AC sweep of 31 points the same, almost all of it the elaboration above.

## What does not scale

| GAPS | Stage | What grows | Evidence |
| --- | --- | --- | --- |
| V27 | compile | `rustc` on one generic function of the whole `analog` block: time and memory faster than the block | the table; 108,074 lines in one function |
| V28 | elaborate, and every evaluation | a body `let` is lowered again at each read (Appendix C.1.1), so a chain whose links read the one before twice doubles at each link; the generated code evaluates the inlined param-only expressions at every load, as dual numbers | `piperine info` (debug) of a resistor whose body `let`s `x_k = x_{k-1} * 0.5 + x_{k-1} * b`: 16 links 6.3 s and 199 MB, 18 links 16 s and 667 MB, 20 links 49 s and 2.5 GB; the same chain as `let`s of the `analog` block: 200 links in 0.4 s |
| V29 | elaborate | `Locator::origin` counts the lines from the start of the file for every expression it lowers: quadratic in the file | about 80 % of the stack samples of the elaboration of the full model |
| V30 | print | `ExpressionPrinter::names` spells every local of a body again for each local, to find a name two locals share: quadratic in the locals | every stack sample of the print of the full model; 192 s at 3,000 `let`s |

The plan's growth (32 s and 1.1 GB at 3,000 `let`s, debug) is the fourth super-linear stage; it is recorded here and left to the owner of V27 to profile, since a block it plans cannot yet be compiled.

## Fix round 2: each stage against the same kind of work of a fixed small device (2026-12-10)

**Why.** The bounds above were ratios to a parse of the kept model, measured with `piperine-language` unoptimized. Main's `opt-level = 2` for the front end (`e6b4153a1`) made the parse about three times faster while `rustc`, a child process, did not change, so the compile stage read 80 to 103 against its bound of 80 and elaborate 5.1 to 5.5 (verification.md, round 2, F7). A reference of one kind of work cannot stand for another kind once their profiles differ.

**The reference.** `ReferenceDevice` in `scale.rs`: a fixed small device on the model's own bench, with the model's ports and its four internal nodes behind a series resistance each, one channel conductance, one charge and one white noise source. It goes through the same path as the model (`ParityProject::elaborate`, `Transpiler::new`, `source`, `compile` into a `FreshCache` of its own, `circuit`, the same four analyses with the same assertions), in the same process and run. Each stage of the model is compared with the reference device's work of the same kind, built by the same profile and read by the same clock:

| Kind | Stages | The model's cost | The reference | Clock |
| --- | --- | --- | --- | --- |
| front end | elaborate, plan, print | the stage, added over 5 rounds | the reference device's elaborate + plan + print, added over the same rounds, interleaved with the model's | this thread's processor time |
| compile | compile | the one compile of the model | the slower of two compiles of the reference device, one before the model and one after | wall time (`rustc` and the linker are other processes, which the 20 ms watch reads only in part) |
| run | bind, operating point, DC sweep, AC sweep, transient | the stage, added over 40 rounds | the reference device's bind + four analyses, added over the same rounds, interleaved | wall time |

The guard's purpose stands: a large model that grows faster than linearly, or a stage that regresses, raises its ratio to a fixed small workload; a profile change moves both sides of every ratio together. The 2.5 GB memory bound is read from the model's own run through every stage, as before.

**How the method was reached.** A first try compared each stage with the *same stage* of the reference device, once: the reference device's plan, print and analyses take under a millisecond, so the ratios came out `inf` and `NaN`. A second try added the stages over interleaved rounds (5 of everything) and read every stage by processor time: the front end was steady, the run stages were not (bind 1.9 to 3.7, transient 3.5 to 6.9, then up to 18 with 40 rounds), because `/proc/thread-self/schedstat` is brought up to date only at a tick or a switch and read a run of 5 ms as a fraction of itself (the reference device's bind: 0.005 s of processor time against 0.034 s on the wall over 40 rounds), and because each stage started a watch thread that scanned `/proc`. The rounds now start no watch (they compile nothing and their memory is not bounded), and the run stages are read on the wall. The watch is woken when its stage ends instead of finishing its 20 ms sleep.

**The measurement.** Eight runs of `cargo test -p piperine-parity --test source_execution scale::the_large_model -- --nocapture`, alone, with `nice -n 10 taskset -c 0,1,3-11`, under the current profile (front end at `opt-level = 2`), load 4.5 to 5.8 on 12 cores (another lane's build had just ended). Reference device: front end about 47 ms a round (elaborate almost all of it), compile 0.45 to 1.2 s wall, a run about 5 ms. Model: elaborate about 0.21 s, compile 2.2 to 6.4 s wall, a run about 0.15 s.

| Stage | Ratios of the eight runs | Largest | Bound (twice the largest, rounded up) |
| --- | --- | ---: | ---: |
| elaborate | 4.381 4.396 4.230 4.332 4.051 4.311 4.467 4.490 | 4.49 | 9 |
| plan | 0.217 0.205 0.196 0.239 0.209 0.257 0.235 0.262 | 0.26 | 1 |
| print | 0.493 0.479 0.478 0.477 0.442 0.455 0.492 0.454 | 0.49 | 1 |
| compile | 8.556 4.342 3.433 4.439 3.098 4.030 4.713 4.122 | 8.56 | 18 |
| bind | 1.483 1.443 1.501 1.507 1.481 1.458 1.457 1.467 | 1.51 | 4 |
| operating point | 0.067 0.063 0.066 0.067 0.065 0.068 0.088 0.067 | 0.09 | 0.5 (under a tenth of its reference: noise) |
| DC sweep | 0.468 0.450 0.469 0.473 0.468 0.469 0.503 0.445 | 0.50 | 2 |
| AC sweep | 0.142 0.134 0.141 0.140 0.139 0.143 0.145 0.135 | 0.15 | 1 |
| transient | 2.844 2.654 2.770 2.735 2.724 2.851 2.919 2.642 | 2.92 | 6 |

The headroom policy is the spike's: twice the largest ratio, rounded up, and 0.5 for a stage that cost under a tenth of its reference. The compile's spread (3.1 to 8.6) is the wall clock under other processes; its bound still fails a model whose `rustc` grows as it did from 100 to 300 `let`s above (six times).

**The runs that hold it.** With the bounds in place, three runs of the test alone, all green: load 3.3 (elaborate 4.52, compile 4.45, transient 2.73), load 3.1 (4.43, 4.49, 2.83), load 3.0 (4.61, 4.67, 2.85); every other stage within the ranges above; 5.4 to 6.3 s each. The whole `source_execution` target at load 2.8: 44 passed in 8.4 s.

## R4: the form of the Meyer gate capacitances (T68)

**Not decided** (verification round 2, 2026-12-11). The form `c * ddt(v)`, with the capacitance evaluated at the present solution (`meyer_gate_*_capacitance` at twice the half ngspice keeps, plus the overlap), does not follow ngspice-47's level 1 on the gate-charging twin (a gate through 100 Ohm driven by a 200 ns ramp from 0 V through the threshold). An earlier text here said it was chosen because the twin passed; it passed only because the comparison began at 20 ns, which removed the points where the two disagree, and that window was a fit.

Measured: the start of the run, where ngspice's first steps differ from the analytic charge by 4 to 8 percent, is an RC effect and is gone by about 4 ns (the time constant is about 4 ns). Compared from a 4 ns start, the cell fails at 19 to 20 ns, at `v(g)` 0.41 to 0.44 V, by 1.2 to 1.8 times `TRAN_VOLTAGE`. ngspice integrates `q_n = q_{n-1} + (v_n - v_{n-1})(c_n + c_{n-1})/2` (`mos1load.c` 778-822), which is not `ddt` of a charge of the present voltages, and no form of the language gives the previous accepted value without a jump (need SC21, tasks.md).

The two options, the user's choice: (1) a form for the value of an analog expression at the previous accepted time point (SC21 of `spec-closure`), then the exact averaging; (2) a recorded deviation citing `mos1load.c` 778-822, with `c * ddt(v)`. Until then the cell is a recorded reason in `tests/spice/mosfet/gate_charging/matrix.toml` and the twin waits in `tests/spice/pending/mosfet_gate_charging` (its deck starts the comparison at 4 ns, no later).
