# Digital Performance: the tree the baseline is taken on

Written by T1 on 2026-12-07. **Phase 1 runs before `device-abi-simplification` merges** (user, 2026-12-07).
The baseline is taken on `feature/digital-performance-refine` at the commit named below, which is `main`
at `35fdcf76e` plus this feature's own documents: no ABI branch. **A second baseline is taken after the
ABI merges**, so the ABI's effect on the figures is visible. The names this feature's design cites from the
ABI branch (`DeviceHandle`, `Thunk`, the lenses, `FunctionCall`) are re-inventoried then; until then they
are as `static-analysis.md` read them at `0d894a025` and are not checked against this tree.

## Tools

| Item | Command | Result |
| ---- | ------- | ------ |
| Verilator | `verilator --version` | Verilator 5.032 2025-01-01 rev (Debian 5.032-1+b2) |
| gdb | `gdb --version` | GNU gdb (Debian 16.3-1) 16.3 |
| Base commit | `git rev-parse HEAD` before T1 | b46f87d47 (this branch) |
| ABI branch | `git branch -a \| grep abi` | `feature/device-abi-simplification` exists, not on `main` |

## Inventory of the tree of the day (pre-ABI)

| Name | Where it is on this tree | Command |
| ---- | ------------------------ | ------- |
| `RequestOptions` and `time_point_rule` | `crates/piperine-api/src/request/options.rs`, `request/rules.rs`; consumed in `crates/piperine-digital-solver/src/engine.rs`, `piperine-solver/src/circuit/{builder,bind,instance}.rs` | `grep -rn time_point_rule crates --include=*.rs -l` |
| `time_point_rule` in the Python host surface | not listed (no hit in `crates/piperine-python`, no `*.tsv`, `*.py`, `*.pyi` hit) | `grep -rn time_point_rule --include=*.tsv --include=*.py --include=*.pyi .` |
| `Session::run` | `crates/piperine-api/src/session.rs:718`, `run(&mut self, sink) -> Result<Table, Failure>`; no stop-before-stop-time call is on `Session` | `grep -n "pub fn run" crates/piperine-api/src/session.rs` |
| Digital engine files | `run.rs` (979 lines), `dag.rs` (236 lines) in `crates/piperine-digital-solver/src/` | `wc -l` |
| `HeapCounter` | `crates/piperine-heap-fixtures/src/lib.rs`: `alone`, `begin`, `peak_since`; no allocation counter yet (T3) | `grep -n "pub fn" crates/piperine-heap-fixtures/src/lib.rs` |
| `piperine-transpile` runtime | `pub mod runtime;` in `crates/piperine-transpile/src/lib.rs:24` (exported to integration tests) | `grep -n "mod runtime" crates/piperine-transpile/src/lib.rs` |
| On-demand registry | `ON_DEMAND_TARGETS` (12 entries) in `crates/piperine-repository-guards/tests/suite/suite_hygiene.rs:433`; `--no-run` lines in `examples/buck/README.md:156-159`; per-crate target counts in `crates/piperine-repository-guards/data/target_plan.tsv` (`piperine-api  6`) | `grep -n ON_DEMAND_TARGETS ...` |
| Guard data files | `crates/piperine-repository-guards/data/{dictionary.txt,glossary.tsv,owners.tsv,parity_oracles.tsv,target_plan.tsv}` | `ls` |
| `piperine-api` test targets today | `analyses buck_long fixtures host memory params power_stage records root_surface session` (six registered integration targets in `target_plan.tsv`) | `ls crates/piperine-api/tests` |
| Old bench | `git show 44ec126a7:crates/piperine-api/tests/digital_bench.rs` (274 lines; cases counter, fsm, pipeline, flops, chain, dpwm) | `git show` |

Not inventoried before the ABI merge (re-taken after it): how `Session` learns of a host waiter before it
binds, the Book sentences a fused evaluation would make false (a fused evaluation does not exist yet and
the fused work starts after the ABI), the `file:line` of `static-analysis.md` on the merged tree, and how
the naming and ownership guards read `glossary.tsv`, `dictionary.txt` and `owners.tsv` (read by T4 when it
adds the target's words).

## Handoff for the user

- No Book sentence is found false and no name is missing for Phase 1.

## Second baseline (after the ABI merge)

Taken 2026-12-08 on the tree merged with `main` at `87f131f42`: `baseline.tsv` columns 4 to 6 and the section "Baseline, after the device ABI"
of `diagnosis.md`. The names of the ABI branch this feature cites were re-checked on the merged tree (`tasks.md`, "Merged 2026-12-08").
