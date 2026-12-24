# T40: the first joint build and the feature's targets

`cargo build --workspace --all-targets --offline`: green, zero warnings. The `--no-run` lines of
`examples/buck/README.md`, `cargo test --workspace`, clippy and the Python tests were not run.
`grep -rn 'not built yet (cli-packages' crates/` is empty.

Compile and behaviour fixes made here:

- `tests/commands/raw.rs`: a borrow of a partly moved value (ff1d8f354).
- `raw_file.rs`: an `op` run that prints nothing wrote `No. Variables: 0`, which ngspice 47 refuses to load; it is now
  `P0010`, no file written. Run after the fix: the `raw_file` unit tests (22 pass) and the design through the binary.

## Runs

| Run | Result |
| --- | ------ |
| project | 106 pass |
| apilib | 219 pass, 2 red (before the fix above) |
| apisession `packages::` | 10 pass |
| apirecords `raw_files::` | 3 pass |
| apihost `batch_keys::` | 11 pass |
| clilib | 77 pass |
| cli | 223 pass, 4 red |
| twins | 6 pass, 2 red |
| clibook | 16 pass, 2 red; `the_plot_in_the_chapter_is_the_file_the_binary_writes` passes |
| book | 424 pass, 22 red |
| guards | 41 pass, 3 red |

## Reds

No red is in a test this feature wrote. "Base" says how it is known to be older: `run` on the sources of cadc777b8,
`read` means judged from the message and from the feature's diff not touching what is printed or checked.

| Test | Message | Base |
| ---- | ------- | ---- |
| apilib `host_value::values_given_together_are_judged_together` | `v_pick` refuses the value 1: `v_release` is false | run |
| apilib `request::a_value_of_a_leaf_wins_over_the_whole_param_and_a_whole_one_over_its_leaves` | stored `"1"`, expected `"true"` | run |
| cli `fmt_check_passes_on_every_standard_library_file` | `std/sequences.msl` would be formatted | read |
| cli `info_prints_an_empty_opvars_table`, `info_prints_the_opvars_table_after_aliases` | the test reads the `items` and `sites` tables as `opvars` rows | read |
| cli `cosim::a_request_param_reaches_the_core` | 10 s wall clock under load; passes alone | run alone |
| twins `every_twin_prints_the_bytes_it_printed_before_the_long_run`, `..._before_the_move` | `diode_iv` at 0 V: `4.783770e-31`, golden `1.920357e-40` | read |
| clibook `every_cli_listing_of_the_book_is_what_the_binary_prints`, `the_rc_output_blocks_are_what_the_binary_prints` | record times print `+0`; last digits of `i(r1)`; per-point records of `--mc`; `test` totals line; `c1.q` in `info` | read |
| book `abi_msl_rows`, `cli::info_of_the_chapter_lists_its_operating_point_variables`, `compiler::a_compiler_code_says_what_the_chapter_says`, `inventory_guard` (2: `digital#22`, `#23` have two rows), `language::a_form_not_run_yet...`, `welcome` | chapters behind the code of the base | read |
| book `spice_bipolar` (5), `spice_bsim` (10) | stated numbers and `TODO(run)` constants of the SPICE chapters | read |
| guard `no_identifier_of_the_previous_contract_survives` | `Cell` in `piperine-solver/tests/transient/{cancel,live}.rs` | read |
| guard `proof04_ac1_feature_merges_gaps_md_list_no_row` | count of `loud` 3, expected 2 | read |
| guard `the_suite_report_has_before_and_after` | `piperine-language` counts 820, expected 803 | read |
