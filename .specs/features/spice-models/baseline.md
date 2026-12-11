# Spice Models Baseline

Taken by T1 on 2026-12-09.

## Commit

Branch `feature/spice-models`, HEAD `85de0c46d`. It contains `main` at `87f131f42`; no file under `crates/`, `docs/` or `tests/` differs from `main` (`git diff 87f131f42 HEAD -- crates docs tests` is empty).

## Build

`cargo build --workspace --all-targets` (`CARGO_TARGET_DIR=/var/tmp/piperine-target-spice`, `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`) finished in 4 m 20 s with zero warnings.

## Targets

Every `Run` line of tasks.md names a target that exists. `Run gates` and `Run spec` name the `documentation` target of `piperine-repository-guards`, which is the file `tests/documentation.rs` today; T10 turns it into the directory `tests/documentation/main.rs` (design §2 and tasks.md say so), so the target keeps its name and the crate's count of targets does not move.

Green at this commit:

| Target | Result |
| --- | --- |
| `piperine-parity --test parity` | 57 passed (310 s) |
| `piperine-parity --test source_structure` | 115 passed (178 s) |
| `piperine-parity --test source_behavior` | 69 passed (82 s) |
| `piperine-language --test std` | 71 passed (17.5 s) |
| `piperine-language --test spec_structure` | 31 passed |
| `piperine --test book` | 394 passed (437 s) |
| `piperine-api --test session`, `piperine-repository-guards --test documentation` | build (`--no-run`) |

## Elaboration time

`piperine check` (debug build) in a project with an empty `lib.msl` and a bench of one empty module, and in `examples/rc`; CPU time (user plus system) of five runs, sorted, the median in bold. The machine ran several other builds (load average 27 to 36), so the figures are an upper estimate with a wide spread.

| Design | Five runs (ms) | Median (ms) |
| --- | --- | --- |
| empty | 730 820 910 960 1030 | **910** |
| `examples/rc` | 770 990 1260 1920 1980 | **1260** |

Whole-process time includes the start of the binary and the project reader, so the figures bound the elaboration from above.

## The bound of T11's timing guard

The guard measures inside the test process, with no process start: the median of five elaborations of an empty design and of the `rc` example, taken in the same run. Its bound is that the median of each, after on-demand loading, is not above the median measured by the same guard on the commit before T11 (T11 records those two numbers here, in a table below this one, in its commit), times 1.25. The guard also asserts that the standard library's namespaces no path reaches are not in the POM, so the speed claim never stands alone. The CLI figures above are the context, not the bound: a bound taken from a loaded machine and a whole process would be too loose to catch a regression.

### What the guard measures, and the numbers before T11 (T11, 2026-12-10)

A time alone was no usable bound on this machine: the median elaboration of the empty design moved from 250 ms (the guard alone) to 1.4 s (the guard among the other tests of the `std` target, with other agents' builds at load 10 to 27 on 12 cores), and so did the thread's processor time. So the guard (`on_demand::the_elaboration_of_an_empty_design_and_of_rc_stays_within_the_bound`, `crates/piperine-language/tests/std/on_demand.rs`) measures each elaboration (design built from its sources, then `Elaborator::run` of its top) in this thread's processor time (`/proc/thread-self/schedstat`) between two runs of a reference workload (a parse of the 17 library files the prelude reaches), and takes the ratio of the elaboration to the mean of the two references; the median of five such ratios, after one round not counted, is what it bounds. The ratio held within about ten per cent across every load seen. The bound is the one stated above, applied to the ratio: the ratio after T11 is not above the ratio measured before T11, times 1.25.

Measured by that guard on the commit before T11 (`fca34d585`, the T11 lowering reverted, the guard in place), five runs of the whole `std` target and three of the guard alone, load average 11 to 17:

| Design | Ratios (whole target) | Ratios (alone) | Median ratio: the guard's constant | Median time, alone | Median time, whole target |
| --- | --- | --- | --- | --- | --- |
| empty | 1.867 1.947 1.896 1.848 1.857 | 1.962 1.962 1.962 | **1.92** | 203 ms | 279 to 387 ms |
| `rc` | 2.033 2.030 2.023 2.000 2.000 | 2.078 2.077 2.077 | **2.03** | 212 ms | 308 to 467 ms |

The bound is therefore 2.40 for the empty design and 2.54 for `rc`. After T11, the same eight runs (load 9 to 23): empty 2.043 2.044 2.088 2.020 1.775 / 2.066 1.747 1.978 (median 2.03), `rc` 2.117 1.601 2.102 2.001 2.080 / 2.097 1.990 2.121 (median 2.09): about five per cent more, the cost of reading the names of the library's files once more to find which to read. Before T12 the prelude reaches every file of the library, so on-demand loading spares nothing yet; the guard's other assertion (no file of `std/spice/` is read by these designs, every other embedded file is) is what makes it mean something after T12.

### Fix round 1: the guard no longer holds constants (2026-12-10)

The constants above (1.92 and 2.03) were ratios to a parse of the library files, measured with `piperine-language` unoptimized. Main's test-suite-speed set `opt-level = 2` for that package in the dev profile (`e6b4153a1`); elaboration fell from about 200 ms to 60 ms and the ratio moved to 2.5-2.7, so the guard failed on the profile alone, not on the lowering. The guard now holds no constant of a profile: in the same process, back to back, it elaborates each design on demand and with the whole embedded library read eagerly (a root that names every namespace, `WholeLibrary::top()`, which is what loading did before it was on demand), and requires the median of five ratios on-demand / eager not above 1.25. Measured under the current profile (`opt-level = 2` for `piperine-language`): empty 0.89, `rc` 0.91 (31 ms and 36 ms on demand), so on demand is faster than the eager read, and the bound of 1.25 is unchanged.

## Model phases (T152, 2026-12-11)

Branch `feature/spice-models-rest`, start commit `e6dc61ad9`. `cargo build --workspace --all-targets -j 4`: 10 min 18 s, zero warnings. Counts on the working tree: `cargo test -p piperine-language --test std`: 93 passed; `--test spec_structure`: 31 passed; `cargo test -p piperine-repository-guards --test documentation`: 28 passed; `cargo test -p piperine-parity` on ngspice-44.2: lib 57, boundary 11, fusion 28, harness 1 + 1, 23, source_* 76 + 84 + 44 + 9 + 34 + 55 + 122 + 114, all passed. `Run oracle` printed `ngspice-44` until T153.

Refused probes, re-run with the binary built at this commit (`piperine run <file> --top Top --analysis op`):

| Need | Probe | Answer on this branch |
| --- | --- | --- |
| SC1 | a function called in a `white_noise` density | rustc refuses the generated source: `cannot find function helper` |
| SC1 | `multiplicity()` or a `match` on an `Option` inside a noise density | P0001 "a closure or an `Option` binding inside a `noise` density is not supported yet"; "a binding inside `Some` in a definition is not supported yet" |
| SC1 | `device_kelvin(temp, dtemp)` bound by a `let`, then `white_noise(4 k T / r)` | **runs** (the form the resistor needs when the temperature is read first) |
| SC2 | `limit` with a closure limiter and a `ddx` of the result | P0004 "limit site 0 is used by 2 expressions" |
| SC3 | `--print Top.m1.id`, a named `let` of an `analog` block of an instance | E0801 "`Top.m1.id` names nothing in the design: no node, net, param or `i(<instance>)` of that path" |
| SC4 | `v(n, gnd) +> laplace_nd::<1, 2> { num: [1.0], den: [1.0, tau] }(v(p, gnd))`, `tau` a param of the placing module | P0001 "a param value of a placed module that reads a param is not supported yet" (the row's text; an earlier probe with a `let` read gave E0321) |
| SC5 | `ddx` of a `fn` whose body has a `while` | P0001 "a `while` or `loop` in a `fn` called inside a `ddx`: it has no finite symbolic reading is not supported yet" |
| SC6 | `l: [f64; N * (N + 1) / 2]` as a param of a module placed with `M::<2> { l: [1.0, 2.0, 3.0] }` | P0001 "a composite value of a type that has no value type in a param value is not supported yet" (the `[Electrical; N]` ports probe of the first pass is another form, P0001 "a `node of nature Electrical` inside an array", and is not this row) |
| SC9 | `signal state: Bit = match initial { Init::On => true, Init::Off => false };` with `initial` an enum param | P0001 "a carrier's initial value that reads a param is not supported yet" (the `signal` in a `digital` block of the first pass was E0434, another form) |

No refused row is delivered. SC1 is partly open: the resistor's own form (probe 3) runs, the forms that read the multiplicity or an `Option` in the density do not.
