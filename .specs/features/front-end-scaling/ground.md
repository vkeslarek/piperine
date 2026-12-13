# Front End Scaling: the ground

The inventory T1 took on `feature/front-end-scaling` after the merge of `spice-models` phases 0 and 9 into it
(merge `b2c55c413`; `main` at `8d1e3b9ae` holds `digital-performance` and `interpreter-removal`). A name is
`kept` (found as the tasks and design write it), `renamed to` or `new` (a type or file a task creates).

## What changed under the plan

| Fact | State on this branch |
|---|---|
| The interpreter crate, `--backend`, `Backend`, `BackendSelection`, `Bench::load_file_on` | gone (`interpreter-removal`); a design is always compiled; `piperine-parity` `spice/walker.rs` and `generate.rs` now run compiled only |
| `spice-models` phase 0: `alias` | `DeclarationKind::Alias` (`pom/declaration.rs`), `pom/aliases.rs`, `pom/resolve/alias_cycles.rs`; `Session::elaborate` returns `(ir, top, aliases)` |
| `spice-models` phase 9: `convolve` | `plan/convolutions.rs`, `print/convolution.rs`, `PlanSource::Convolution` and `KernelLag`; the continuous pins stay printed as code |
| The standard library on demand (`spice-models` T11) | `StandardLibraryReach`, `pom/standard_library.rs`: every file a design reaches is read before the lowering; the POM is complete before resolution; the index of T8 is built once after resolution |
| The scale spike rows | `GAPS.md` V27 to V30 (were V17 to V20 on `feature/spice-models`; main's V17 to V20 are digital-performance's) |
| RAM caps and `piperine-lowmem.sh` | obsolete: 24 GB, no caps (2026-12-10) |

## Names the tasks and design write

| Name | State |
|---|---|
| `Design::impls_of` | kept; `pub(crate)` in `pom/resolve/classify.rs` (not `design.rs`) |
| `Design::tables()` | kept; `pub(super)` in `pom/design.rs`, a `OnceLock` |
| `Design::is_resolved_nature`, `impls_in_order` | kept (`classify.rs`) |
| `Locator::origin` | kept (`elaboration/elaborator/origin.rs`) |
| `ExpressionPrinter::names` | kept (`print/expression.rs`) |
| `ShapePrinter::discrete_pin`, `DiscretePinSpecification::new(...).origin(..)` | kept (`print/shape.rs`); fields: name, layout, linkage, origin, unit, flags, `initial_value`, `element_count` |
| `RunTiming`, `CompiledReport`, `Transpiler::compile_announced` | kept |
| `BenchSeries`, `SeriesKind`, `BenchCase`, `ProbeRule` | kept (`piperine-parity/src/digital_cases.rs`) |
| `BenchSession` | kept (`piperine-parity/src/digital_session.rs`) |
| `BenchGate`, `BenchBudget`, `digital_bench/{main,measure,report}.rs` | kept (`piperine-api/tests/digital_bench/**`) |
| `ImplementationIndex`, `LineTable`, `HandedCarriers`, `ChildIndex`, `PlaceIndex`, `PinRows`, `RowTable`, `TableWriter`, `TableListing`, `BlockChunks`, `NamedValues` | new (tasks create them) |
| `CompileTiming`, `CompileSeries`, `CompileGate`, `CompileReport`, `MarginalCost`, `compile_bench` | new (T2 to T6) |
| `GATE`, `FIGURE`, `COMPILE` lines | new |
| Series source forms | `flops`: `T` module with `digital for T`; `aliasflops`: `alias Toggle = T;` and `Toggle(clk, q{i})` (Part III §8.6) |

Every other path of tasks.md and design.md resolves in the tree; the files they name that do not exist are
created by a task (`gains.md`, the profiles, `compile_timing.rs`, `marginal_cost.rs`, `tables.rs`, `chunks.rs`,
`named_values.rs`).
