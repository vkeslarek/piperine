# `buck`: a digitally controlled buck converter in MSL

Piperine's flagship mixed-signal prototype: a 9-16 V to 0.8-5.0 V, 5 A, 500 kHz synchronous buck
converter whose loop is entirely digital. The analog power stage, the measurement chain, the
200 MHz counter-based DPWM, the Q4 fixed-point PID, the soft-start, the protections and
power-good are all MSL, in one package.

- `SPEC.md` is the design: every number, how it was derived, and the bench scenarios with the
  expected outcomes. It was written before the model; the sources cite it as `SPEC §n`.
- `GAPS.md` lists what the language or the front end could not express directly, and what the
  model does instead.
- `src/` is the crate (root `src/lib.msl`):

| File | Contents |
| --- | --- |
| `spec.msl` | the structural numbers of `SPEC.md` as `pub const`s |
| `power.msl` | `Supply`, `PowerSwitch` (Ron/Roff, body diode, Coss), `GateDriver`, `Inductor`, `Capacitor`, `CurrentSense`, `Load`, `PowerStage` |
| `sense.msl` | `Divider`, `Adc` (10-bit, sampled by a reaction that probes), `Sensing` (ADC plus three std `A2D` comparators: UVLO, current limit, sink limit) |
| `dpwm.msl` | `Osc` (200 MHz), `Dpwm` (9-bit counter, 3-bit dither, dead time, cycle-by-cycle cuts, a std `Never` shoot-through monitor) |
| `control.msl` | `SetpointReg`, `RefRamp` (soft-start and slew), `Pid` (Q4, anti-windup) |
| `supervisor.msl` | `Mode`, `Fault`, `Supervisor` (UVLO/OCP/OVP, hiccup, power-good) |
| `top.msl` | `Controller` (all the digital blocks) and `Buck` (the whole converter) |

## Status

The whole package runs from its `.msl` (feature `msl-digital`): `Buck` type-checks, elaborates
into the IR, compiles to Rust with no `rustc` warning and runs on the solver, compiled. It runs from the command line (feature `msl-cli`): `benches/startup.msl` holds two
benches, and `Piperine.toml` two runs over them.

```sh
cd examples/buck
piperine run startup    # the closed-loop start, 600 us; about two minutes in a dev build
piperine run idle       # 20 us with `en` held low: the mode stays 0 (`Off`)
piperine test           # both runs, judged by their `checks` records
```

`piperine run startup` prints the whole start: a header and 1 201 rows on a 0.5 us grid, from
0 to 600 us. It records them as it runs and keeps no step, so its memory does not grow with the
run. The last row holds the controller's reference at 128 (0.8 V), the mode at 2 (`Regulate`) and
`vout` within 3 mV of 0.8 V. For the waveform on a fine grid, give the flags:

```sh
piperine run startup --print-step 1e-8 --csv startup.csv --plot startup.svg
```

It prints no record line: the DPWM's `Never` monitor writes one
passing `checks` record per 200 MHz clock, and the terminal shows a check only when it fails
(`--all-checks` shows them all, `--records FILE` keeps them all). `piperine test` prints
`PASS idle (<n> checks)`, `PASS startup (<n> checks)` and `2 runs, 2 passed, 0 failed`, counting
every check. The same runs are proven by `cargo test -p piperine-cli --test buck`.

The Rust tests that drove the converter before the command line existed still run it from
`piperine-parity`'s `Project`:

```sh
cargo test -p piperine-language --test buck_example       # parses and resolves, zero diagnostics
cargo test -p piperine-language --test elab_buck          # elaborates; the IR is pinned
cargo test -p piperine-parity --test buck_whole       # compiles; idles with `en` not driven
cargo test -p piperine-parity --test buck_closed_loop # starts and regulates at 0.8 V (600 us)
```

Each block also runs alone from source against the SPEC's own numbers: `buck_dpwm`,
`buck_control`, `buck_boundary`, `buck_power`, `buck_supervisor`, `buck_records`, `buck_time` and
`buck_commits` in `crates/piperine-parity/tests/`. The closed loop is proven at one operating
point (setpoint 0.8 V, Vin 12 V, 6.6 Ω) by `piperine-parity`; the bench scenarios S2 to S10 of
`SPEC.md` §10 run from a Rust host, `tests/buck_scenarios.rs`, over the scenario package
`tests/e2e/buck/` (the converter under a `Bench` whose ports the host drives), through
`Session::drive` and `Session::set_at`:

```sh
cargo test -p piperine --test buck_scenarios -- --nocapture   # five families at once; about 20 to 30 minutes
```

S1 at 3.3 V and S1b are not run there (`GAPS.md` U3).

## Driving it from a host

The stimulus of a command-line run is an MSL bench: `benches/startup.msl` places `Buck`, writes
its setpoint and raises `en` from reactions. What a bench cannot do is decide while the run is
going (wait for a mode, then step the load) or `set` a param mid-run; that is a host program's
work. The host elaborates `Buck` as the top module, drives its `in` ports, `set`s its params
during a run, and reads `pgood`, `fault`, `mode` and any node or carrier by path.

| Knob | Kind | Used by |
| --- | --- | --- |
| `en` | top `in` port | S1, S8 |
| `sp_wr`, `sp_data` | top `in` ports: the setpoint register write | S2 |
| `load_step` | top `in` port: switches `r_step` in at 1 A/µs | S3, S5 |
| `inject` | top `in` port: back-drives `i_inject` into the output | S6 |
| `vin_nom` | param, `set` during the run | S1b, S4, S7 |
| `r_step` | param, `set` before the step | S5 (0.3 Ω) |
| `vout`, `vin`, `isense`, `power.sw`, `power.lx` | nodes to probe | all |
| `ctl.reference`, `ctl.duty`, `ctl.setpoint`, `mode`, `fault`, `pgood` | carriers to read | all |

The Rust host of `tests/buck_scenarios.rs` does this today with `Session::drive` and
`Session::set_at` of `piperine-api`, and judges what each run prints against `SPEC.md` §10. A
sketch in Python of three scenarios of §10. The Python host binds the current `piperine-api`
(`drive`, `set_at`), but this sketch needs `await`, a read at an instant and `until`, which neither
host has: it is deferred to `host-iii` and is not runnable. The names are illustrative, in the
style of the spec's own sketches:

```python
import piperine as pp

sim = pp.Session("examples/buck", top="Buck")
sim.drive("en", 0); sim.drive("sp_wr", 0); sim.drive("sp_data", 100)
sim.drive("load_step", 0); sim.drive("inject", 0)

async def s1_startup():
    sim.drive("en", 1, at=100e-6)
    await sim.until(lambda: sim.read("mode") == "Regulate")
    t_reg = sim.now()
    assert abs(t_reg - 100e-6 - 1.056e-3) < 50e-6           # ramp of 528 codes at 2 µs each
    await sim.rise("pgood")
    assert abs(sim.now() - t_reg - 128e-6) < 4e-6          # 64 in-window samples
    assert abs(sim.probe("vout") - 3.3) < 0.033

async def s3_load_step():
    sim.drive("load_step", 1)
    dip = await sim.min_over("vout", 300e-6)
    assert 3.3 - dip <= 0.165                              # 5 %
    assert sim.read("pgood") == 1                          # the ±6.25 % window holds

async def s5_overcurrent():
    sim.set("load.r_step", 0.3)                            # 11 A demand
    sim.drive("load_step", 1)
    await sim.until(lambda: sim.read("fault") == "OverCurrent", timeout=25e-6)
    assert sim.read("mode") == "Hiccup"
```

The `checks` stream carries the `Never` monitor of `Dpwm`: a bench passes only if it holds no
failed `never` record (S10).

## On demand

`cargo test` skips every target that simulates the buck (each is a `[[test]]` with `test = false`, registered in
`crates/piperine-repository-guards/tests/suite/suite_hygiene.rs`), so a batch or a task gates on the small integrated suite
(`cargo test -p piperine --test integrated`). The buck is the strongest oracle and runs by name:
once at a feature's close, before its merge, for a feature that changes the runtime, the printer, the plan, the solvers
or the lowering of an existing form, and in every task that edits `examples/buck/**`, `tests/e2e/buck/**` or
one of these targets. Four lines, one per crate, run all of it; this is the buck stage of the full gate:

```sh
cargo test -p piperine-parity --test buck_whole --test buck_dpwm --test buck_control --test buck_boundary --test buck_power --test buck_supervisor --test buck_closed_loop
cargo test -p piperine-api --test buck_long --test buck_accuracy
cargo test -p piperine-cli --test buck --test book_buck
cargo test -p piperine --test buck_scenarios --test book_buck
```

They take about six minutes in a debug build on a 12-thread machine (`buck_scenarios` alone a little over three;
all of its 61 tests passed on the last run). To check that they still compile without running them (`cargo build --workspace --all-targets` skips a
`test = false` target), run these lines; the build gate of a task that renames or removes an item runs them:

```sh
cargo test -p piperine-parity --test buck_whole --test buck_dpwm --test buck_control --test buck_boundary --test buck_power --test buck_supervisor --test buck_closed_loop --no-run
cargo test -p piperine-api --test buck_long --test buck_accuracy --test digital_bench --test digital_bench_heap --test compile_bench --test compile_bench_heap --no-run
cargo test -p piperine-cli --test buck --test book_buck --no-run
cargo test -p piperine --test buck_scenarios --test book_buck --no-run
cargo test -p piperine-numbers --test floats_exhaustive --no-run
```

Four on-demand targets are not about the buck but follow the same rule, and none is a stage of the full gate.

The large tiers are opt-in measurements, outside the gate of every feature (user, 2026-12-11): the 100 000-element
cases (`DIGITAL_BENCH_HEAVY=1`, `COMPILE_BENCH_HEAVY=1`), the 1 000 000-element cases (`COMPILE_BENCH_MILLION=1`), the
Verilator twin builds of those cases and the sized runs of the scale spike (`PIPERINE_SCALE_SPIKE_CHAINS`) are off by
default, run only when their variable is set, and are built by the `--no-run` lines below so the guard holds. The
lines that set them below are for a measurement, never for a gate.

`floats_exhaustive` checks every `f16` transcendental of `piperine-numbers` over all inputs (27 minutes of
processor time; the default run checks one input in 61 with the same oracle). It runs in every task that edits
`crates/piperine-numbers/**` or `crates/piperine-numbers-fixtures/**`, and at the close of a feature that does:

```sh
cargo test -p piperine-numbers --test floats_exhaustive
```

`digital_bench` (the timed bench of digital-only designs beside its Verilator twins) and `digital_bench_heap`
(memory and allocation gates under the counting allocator) are those of `.specs/features/digital-performance/`.
They run alone on the machine, by name:

```sh
cargo test --release -p piperine-api --test digital_bench -- --nocapture
cargo test --release -p piperine-api --test digital_bench_heap -- --nocapture
```

Run `digital_bench` one `DIGITAL_BENCH` group per process
(`counter64`, `fsm`, `dpwm`, `sparse10000`, `chain10`, `flops100`, `pipeline10`), each pinned with `taskset -c 2`
and with `DIGITAL_BENCH_GATE=1`: one process for every case inflates the later cases by 30 % to 4x. `DIGITAL_BENCH_LONG=1`
adds the capped 20 000 000-cycle run, `DIGITAL_BENCH_HEAVY=1` the 100 000-element cases (heavy, alone), and
`DIGITAL_BENCH_MODES=1` the forced `Full` and `Tracked` modes beside each case. The figures of record are in
`.specs/features/digital-performance/diagnosis.md`.

`compile_bench` (the cold and the warm open of the six series of designs, the seconds of each stage of the open, a
process per case with a wall budget) is compiled by the same second `--no-run` line and runs alone on the machine, by
name, as `cargo test --release -p piperine-api --test compile_bench -- --nocapture`; `COMPILE_BENCH` selects cases or
series, `COMPILE_BENCH_HEAVY=1` the 100 000 cases, `COMPILE_BENCH_MILLION=1` the 1 000 000 ones,
`COMPILE_BENCH_UNTIL=<stage>` stops each open after a stage and `COMPILE_BENCH_BUDGET_S` bounds a case
(`.specs/features/front-end-scaling/`). `COMPILE_BENCH_GATE=1` makes a failed gate fail the target. Its three runs of
record, each alone on the machine, the first two pinned with `taskset -c 2`, the third in a memory scope of its own
(at most 16 GiB is what its gate asks; 13 GiB on the 24 GB laptop, inside it):

```sh
COMPILE_BENCH_GATE=1 cargo test --release -p piperine-api --test compile_bench -- --nocapture
COMPILE_BENCH_GATE=1 COMPILE_BENCH_HEAVY=1 cargo test --release -p piperine-api --test compile_bench -- --nocapture
systemd-run --user --scope --quiet -p MemoryMax=13G -p MemorySwapMax=0 -p OOMPolicy=continue env COMPILE_BENCH_GATE=1 COMPILE_BENCH_HEAVY=1 COMPILE_BENCH_MILLION=1 COMPILE_BENCH=flops,grid taskset -c 2 cargo test --release -p piperine-api --test compile_bench -- --nocapture
```

The first opens the six series at 1 000 and 10 000, the second adds 100 000, the third opens `flops` and `grid` up to
1 000 000. The measured-only series `modules` (a module definition per element) and `ladder` (an analog resistor
ladder) run only when `COMPILE_BENCH` names them, print their `COMPILE` lines and are judged by no gate. `compile_bench_heap` (the bytes the host holds after each stage of an open,
under the counting allocator, which would slow the timed bench) is compiled by the same line and runs alone, by name,
the cases named by `COMPILE_BENCH_MEMORY`, as
`COMPILE_BENCH_MEMORY=flops100000 cargo test --release -p piperine-api --test compile_bench_heap -- --nocapture`.

The timed checks `DP-P6.4` of digital-performance (the chosen mode within 1.1 times the faster forced one, for
`fsm`, `pipeline100` and `flops1000`) are re-proven by this line, on a machine that runs nothing else; each case
prints its `GATE DP-P6.4 <case> ... PASS` line:

```sh
for case in fsm pipeline100 flops1000; do DIGITAL_BENCH=$case DIGITAL_BENCH_GATE=1 taskset -c 2 cargo test --release -p piperine-api --test digital_bench -- --nocapture 2>&1 | grep "GATE DP-P6.4 $case "; done
```

### The compile cache of the tests

Every test that compiles a design builds it into `<target directory>/piperine-compile-cache`, which is kept
between runs: a design is compiled by `rustc` once, until its generated source, the runtime, the ABI or the
compiler changes (the key of an entry is the hash of all four). The cache is bounded at 16 GiB; `rm -rf` of that
directory forces a cold run. No test writes the user's own cache (`~/.cache/piperine`).
