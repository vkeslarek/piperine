# Spice Models: the Scale Spike (T17)

Taken by T17 on 2026-12-10, on `feature/spice-models` at `1687a2691` plus T17's test. It measures N18 (design §8): a module of 900 params with an `analog` block of thousands of `let`s, on the compiled backend.

## Verdict

**The spike's model does not compile.** `rustc` takes more than 2.5 GB, then more than 8 GB at a third of the model's size, and more than 17 GB after five minutes at its full size: the stage fails the bound of the task (2.5 GB; baseline.md sets no time bound for the spike, so the memory bound of the task is the bound). Three front-end stages grow quadratically or worse on the way there, and a body `let` read twice by the next grows exponentially. The runs themselves cost nothing: an operating point, a DC sweep, an AC sweep and a transient of the model that compiles take under 0.1 s together.

So R1 (design §10) holds: **the compact models of phases 11 to 16 (BSIM1 to BSIM4, VBIC, HICUM, the SOI models, HiSIM) cannot be written until V17 is closed**, and V18 to V20 decide how long such a model takes to open. The four findings are `GAPS.md` V17 to V20, owner `compact-model-scale` (a new feature on the transpiler and the front end, listed in `ROADMAP.md` for the user to place), to be done before phase 10 as the task says. The smaller models of phases 1 to 10 are expected to fit: a block of 100 `let`s compiles in 20 s and 400 MB and one of 300 in 150 s and 1.4 GB, so a family whose model passes a few hundred `let`s measures its compile in its first task.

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

"60 body `let`s per selector" is read as a chain of 60 per selector whose links branch on it, the shape of BSIM's size- and temperature-dependent parameters. Each link reads the one before it once: a link that reads it twice is finding V18, which would stop the measurement before any other stage.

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
| V17 | compile | `rustc` on one generic function of the whole `analog` block: time and memory faster than the block | the table; 108,074 lines in one function |
| V18 | elaborate, and every evaluation | a body `let` is lowered again at each read (Appendix C.1.1), so a chain whose links read the one before twice doubles at each link; the generated code evaluates the inlined param-only expressions at every load, as dual numbers | `piperine info` (debug) of a resistor whose body `let`s `x_k = x_{k-1} * 0.5 + x_{k-1} * b`: 16 links 6.3 s and 199 MB, 18 links 16 s and 667 MB, 20 links 49 s and 2.5 GB; the same chain as `let`s of the `analog` block: 200 links in 0.4 s |
| V19 | elaborate | `Locator::origin` counts the lines from the start of the file for every expression it lowers: quadratic in the file | about 80 % of the stack samples of the elaboration of the full model |
| V20 | print | `ExpressionPrinter::names` spells every local of a body again for each local, to find a name two locals share: quadratic in the locals | every stack sample of the print of the full model; 192 s at 3,000 `let`s |

The plan's growth (32 s and 1.1 GB at 3,000 `let`s, debug) is the fourth super-linear stage; it is recorded here and left to the owner of V17 to profile, since a block it plans cannot yet be compiled.
