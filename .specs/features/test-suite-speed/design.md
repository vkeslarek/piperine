# Test Suite Speed Design

**Spec**: `.specs/features/test-suite-speed/spec.md`

## Verdict

The suite was slow for five reasons, none of them the number of tests. Fixing the five keeps all but ten of the 4 900 tests in the default run, with every assertion as it was, and takes the full gate from over two hours to 14 minutes with a warm
compile cache and 23 minutes with an empty one ("Measured").

| Cause | Share of the 4 349 s baseline | Fix | Requirement |
| ----- | ----------------------------- | --- | ----------- |
| The parity stage ran the twelve parity targets a second time | a whole extra stage, 48 to 53 min | the stage is removed from the gate | TSS-01 |
| A design was compiled by `rustc` again in every run, and the ABI library (10.6 processor seconds) again in every test that built into a directory of its own (about 100 sites) | about half | one cache under the target directory, kept between runs; every test builds into it | TSS-02 |
| The front end ran unoptimized (`elab_structure`: 460 processor seconds unoptimized, 86 at `opt-level = 2`) | about a third | `opt-level = 2` in the dev profile | TSS-03 |
| Two fusion tests looped over the corpus on one thread (971 s and 956 s) and one f16 test over 4 million pairs (260 s) | 997 s + 260 s | the loops run on every thread; same cases, same assertions | TSS-04 |
| One f16 test took 27 processor minutes; two api modules simulated the buck in the default run | 290 s + 60 s | on demand, by name | TSS-04 |

## Measured

Method: every test executable of `cargo test --workspace` run once, serially, with `--report-time`
(`RUSTC_BOOTSTRAP=1 <exe> -Z unstable-options --report-time`), pinned to cores 0, 1, 3 to 11 at nice 10. The
machine was never idle: two other lanes were building and testing, load average 10 to 50 throughout, so every
figure is inflated and the comparison between columns is what counts. `base` is commit `8d1e3b9ae`; `p1cold`
is this feature's tree on an empty compile cache. Wall seconds per target; targets under 10 s are summed.

| package | target | base | p1cold |
|---|---|---:|---:|
| piperine-parity | fusion | 997 | 80 |
| piperine-numbers | floats | 289 | 333 |
| piperine-parity | source_values | 274 | 59 |
| piperine-parity | source_carriers | 240 | 61 |
| piperine | book | 220 | 94 |
| piperine-parity | parity | 207 | 12 |
| piperine-parity | source_structure | 162 | 56 |
| piperine-cli | book | 159 | 28 |
| piperine-api | session | 152 | 36 |
| piperine-transpile | digital | 146 | 75 |
| piperine-language | pom | 118 | 15 |
| piperine-transpile | compile | 114 | 58 |
| piperine-parity | source_stdlib | 104 | 27 |
| piperine-language | elab_structure | 88 | 12 |
| piperine-parity | source_behavior | 84 | 25 |
| piperine-transpile | analog | 78 | 53 |
| piperine-parity | source_execution | 76 | 31 |
| piperine-language | types_carriers | 66 | 6 |
| piperine-api | analyses | 64 | 90 |
| piperine | integrated | 64 | 33 |
| piperine-cli | commands | 60 | 43 |
| piperine-api | params | 50 | 28 |
| piperine | scenarios | 48 | 21 |
| piperine-language | elab_values | 31 | 5 |
| piperine-api | host | 30 | 62 |
| piperine-language | elab_digital | 28 | 4 |
| piperine-language | msl | 28 | 5 |
| piperine-language | types_analog | 22 | 4 |
| piperine-api | records | 21 | 20 |
| piperine-parity | source_io | 20 | 20 |
| piperine-parity | source_host | 19 | 13 |
| piperine-parity | harness | 19 | 7 |
| piperine-language | std | 18 | 3 |
| piperine-cli | twins | 18 | 9 |
| piperine-repository-guards | naming | 18 | 7 |
| piperine-parity | boundary | 16 | 4 |
| piperine-language | types_generics | 16 | 3 |
| piperine-language | types_modules | 14 | 2 |
| piperine-parity | piperine_parity | 14 | 13 |
| piperine-language | types_values | 14 | 2 |
| piperine-api | memory | 12 | 16 |
| piperine-language | elab_analog | 10 | 2 |
| piperine-repository-guards | boundaries | 10 | 3 |
| piperine-repository-guards | suite | 10 | 8 |
| piperine-transpile | print | 10 | 6 |
| (targets under 10 s) | | 92 | 47 |
| **sum** | | **4349** | **1542** |

The gate itself, each stage run once on the final tree (`tasks.md` `## Handoff` has the conditions):

| Stage | Before | After, warm cache | After, empty cache |
| ----- | -----: | ----------------: | -----------------: |
| `cargo test --workspace` | 74 to 93 min | 508 s (435 s on a quieter machine) | 1 040 s |
| `cargo test -p piperine-parity -- --nocapture` | 48 to 53 min | removed | removed |
| The buck lines | 19 to 31 min | 324 s | 360 s |
| **Total** | **141 to 177 min** | **13.9 min** | **23 min** |

## The gate and its budget

Three stages, none run twice. Budget on the reference machine (12 threads, 24 GB), warm compile cache, idle:

| Stage | Command | Budget | Why this much |
| ----- | ------- | ------ | ------------- |
| Build | the `**Build**` line and the `--no-run` lines of `examples/buck/README.md` | 3 min after a feature's own work (a cold build of every target is 6.5 min and is paid once per target directory) | build time is not what the user measures (`suite-report.md`), and a gate starts from a built tree |
| Workspace | `cargo test --workspace` | 10 min (measured 7.3 to 8.5 under load) | the serial sum of the targets is what `cargo test` pays; the cold figure is the bound after a printer or runtime change |
| Buck | the four lines of `examples/buck/README.md` | 7 min (measured 5.4 to 6) | the transients of SPEC section 10 are the oracle and are not shortened; `buck_scenarios` runs its five families at once |
| **Total** | | **20 min** | |

A cold compile cache (first run in a target directory, or after a change to the printer, the runtime, the ABI
or the compiler) adds the `rustc` builds of about a thousand designs.

## Components

### The compile cache of the tests (`piperine-parity/src/compile_cache.rs`)

`CompileCache::shared()` is `<target directory>/piperine-compile-cache/generation-<n>`. The target directory is
the nearest ancestor of the test executable that holds `CACHEDIR.TAG` (cargo 1.100 moved executables to
`debug/build/<package>/<hash>/out/`, which made the old "three levels up" one cache per package). A process
takes a shared `flock` on `generation-<n>.lock` for its life. A generation over `LIMIT` (16 GiB) is left: the
next process opens `n + 1`, and whoever opens the cache removes the generations nobody holds. Entries need no
lock of their own: `piperine-transpile` writes an entry in a staging directory and renames it.

`FreshCache::seeded()` is a temporary cache for a test whose subject is a build (the warnings of a first
build, "compiles once"): it starts with the ABI libraries of the shared cache, so the test pays for its design
only.

Nothing in the suite writes `~/.cache/piperine` any more: `ParityProject` and `Bench` resolved their settings
from the environment and did.

### A hit keeps the warnings of its build (`piperine-transpile`)

`BuiltDesign::new` and others assert `report().warnings == ""`. On a hit the report had no warnings to show, so
with a cache that persists the assertion would pass on a library whose build warned. The build now writes
`rustc`'s stderr to `<entry>/warnings` and a hit reports it. This is the one product change of the feature.

### Loops on every thread

`ParallelCorpus::each(cases, work)` (fusion) and `HalfScenario::check_pairs` (f16) hand the same cases, in the
same order, to a scoped thread per core and collect the results in case order; the assertions are untouched.

### On demand

| Target | What | When it runs |
| ------ | ---- | ------------ |
| `piperine-numbers` `floats_exhaustive` | `every_f16_transcendental_is_correctly_rounded_over_all_inputs`, 27 processor minutes | a task or feature that edits `piperine-numbers` or its fixtures |
| `piperine-api` `buck_accuracy` | the four accuracy tests of the first 100 us against a reference a hundred times finer, and the power-stage time per step beside ngspice (asserts no time) | with the buck stage |

The default run keeps `every_f16_transcendental_is_correctly_rounded_over_one_input_in_61`: the same oracle
(`HalfOracle`, now in `piperine-numbers-fixtures`) on every 61st input, every special value, every pair of
special values and every 61st random pair.

### Wall-clock bounds

`a_transient_with_an_array_no_analog_function_reads_stays_sparse` keeps its 30 s bound and starts its clock
after the build: the claim is the transient, and the same bound over less work is stricter. No other bound
moved.

### The worklists guard

`every_unnamed_test_has_exactly_one_verdict` failed when a document came to name a test that had a verdict row
(a feature's `proofs.md` does this at every merge). A row is now stale only when no source defines its test.

## What was considered and not done

- Shortening twin transients or buck scenarios: they are the oracle; the time was elsewhere.
- Deleting tests by the dozen: after the five fixes no target is over two minutes, and the duplicates the
  census knows (`duplicate_tests.tsv`) are already ruled on. Six tests left the default run for an on-demand target; one was deleted as an exact
  duplicate; three were merged into one.
- An LRU eviction of cache entries: a process may be loading the entry being evicted; generations avoid the race.
- Leaving the `piperine-heap-fixtures` race (its three tests counted the allocations of the test harness now and
  then, the one flaky failure of the last two gates): the three are one test now, every assertion kept.
