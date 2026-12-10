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
