# The first build of the toolkit

Branch `mcu/join`. Each row names the commit it ran at. Every run was in a scope of 6 GB at 300 %, on a machine that other lanes kept at a load of about 28, so no time here is a measure.

## The build

- `cargo check --workspace --all-targets` at 265e082f9, with `all-join-round-3`: one warning, an unused import of `mcu_idle.rs`, removed in the commit after it.
- `grep -rn 'not built yet (mcu-toolkit' crates/`: empty.
- The program of the isolated form needs `--features runner`; the plain workspace build does not make it.

## The Run lines

@@RUNS@@

## What was red, and what became of it

| Test | Cause | State |
| --- | --- | --- |
| `session::mcu_chip::the_bench_supply_regulates_and_reports` | the board's manifest had a table `[project]`, the old format, which is `E0171` | fixed, fb86a01f1; it passes |
| `session::mcu_kernel::three_idle_buses_add_no_accepted_step`, as first written | the firmware of the test toggled a pad itself, and a call of the chip while the UART watches its line is a meeting (design §11) | the test was wrong: the beat is the bench's now, and the firmware sleeps |
| `msl::format::every_standard_library_file_is_in_the_formatters_form` | five files of `std/mcu` and `std/bus` were not as `piperine fmt` writes them | formatted |
| `msl::format::formatting_keeps_the_printed_tree_of_every_shipped_source` | the text of `lib.msl` before the formatter had no namespace `bus` | added |
| `spec_structure::complete_examples::no_complete_example_is_unmarked` | five new fences of Part VII are whole programs with no mark | marked `rust,complete` |
| six tests of the goldens of `elab_analog`, `elab_digital` and `elab_structure` | of the trunk at 177e7737a, by the coordinator | repaired in `all-join-round-3`, merged |

@@REDS@@
