# CLI Packages: validation

**Verifier**: an agent that wrote none of the feature. **Judged at**: `cli-packages/fixes` 8c26493aa. The first pass was at 71b327bad; what it sent back was judged again at d479b47f4, where the targets of the feature ran, and the last two tests at 8c26493aa. **Compared with**: `all-join` 177e7737a, the branch the feature was merged on; no binary of `main` was built.
**Method**: each test named by a check was read for what it asserts; every command was tried with a debug binary of that head on temporary packages, with local repositories only; mutations ran in a throwaway copy, never committed. Rulings of the coordinator of 2026-12-24 are used where they are cited.

**Verdict: PASS.** Every criterion holds at 8c26493aa. Five points were sent back and are closed (see "Sent back"). What was not run is listed at the end, and the full gate is still to come.

## Criteria

"By hand" is a trial with the binary, outside the test suite.

| Criterion | Verdict | Test | What it asserts, and what was tried |
| --------- | ------- | ---- | ----------------------------------- |
| CLP-01 AC 1: `add --git`, one reference | PASS | `packages::add_git_with_a_tag_writes_the_lockfile`, `add_git_with_no_reference_follows_the_default_branch` | the whole output line, the entry, the commit locked when the branch is ahead of the tag. `--branch` and `--rev` have no test through the binary; by hand both lock the right commit |
| AC 2: `add --path` | PASS | `packages::add_path_adds_resolves_and_exits_0` | the target's `[package] name`, not its directory, is the key |
| AC 3: name already there | PASS | `packages::add_of_a_present_name_exits_1_and_changes_nothing` | exit 1, `P0010`, manifest unchanged, nothing on standard output |
| AC 4: usage errors | PASS | `cli::tests::add_takes_one_source_and_at_most_one_reference`, `packages::add_with_two_references_exits_2` | exit 2 and the flags named. By hand: the three pairs, each reference with `--path`, both sources, none |
| AC 5: no `Piperine.toml` there | PASS | `packages::add_of_a_path_without_a_manifest_exits_1_with_the_resolvers_error` | `E0172`, exit 1. By hand with a name given and without |
| AC 6: a failed resolution changes nothing | PASS | `packages::a_failed_add_leaves_both_files_byte_identical`, session `packages::a_failed_resolution_restores_the_manifest_and_leaves_the_lockfile` | both files compared whole. By hand: missing branch, tag, revision and repository, a package with no crate root, a cycle, a lockfile that is a directory, a read-only directory |
| AC 7: the rest byte-identical | PASS | `manifest_edit::add_keeps_every_other_byte`, `packages::add_keeps_every_comment` | the whole text less the new line. By hand: CRLF, no final newline, inline and dotted tables, a manifest behind a symbolic link |
| CLP-02 AC 8: `remove` | PASS | `packages::remove_drops_the_entry_and_its_lockfile_entries` | the lockfile is exactly `version = 1` |
| AC 9: not a dependency | PASS | `packages::remove_of_an_absent_name_exits_1_listing_the_dependencies` | `P0010`, the name and the list |
| AC 10: the header stays | PASS | `packages::add_then_remove_leaves_the_manifest_of_the_buck_byte_identical` | whole bytes of the buck's manifest. By hand with `../rc` too |
| CLP-03 AC 1: `tree` | PASS | `packages::tree_prints_the_package_and_its_dependencies_indented`, `tree_marks_a_package_seen_twice`, `tree_shows_the_commit_of_a_git_dependency` | the whole output: order, indent, key, `(*)`, 40 digits |
| AC 2: `update` | PASS | `packages::update_moves_the_lockfile_to_the_new_commit_and_says_so`; `policies::update_follows_a_tag_that_moved`, `update_follows_a_new_default_branch` | the whole line and the lockfile |
| AC 3: `update <name>` | PASS | `packages::update_of_one_name_leaves_the_others`, `update_of_an_unlocked_name_exits_1` | the other package moved too and stays locked; `P0010` lists the locked ones |
| AC 4: nothing new | PASS | `packages::update_with_nothing_new_prints_nothing_and_changes_no_byte` | empty output, both files whole |
| CLP-04 AC 5: a `rev` stays | PASS | `packages::update_leaves_a_rev_alone` | the repository moved on; both files whole |
| CLP-05 AC 1: `--locked` | PASS | `reproducible::locked_fails_each_resolving_command_when_the_lockfile_would_change`, `add_under_locked_fails_and_restores_the_manifest`; `policies::locked_*` | nine commands in the loop, `add`, `remove` and `update` in tests of their own: `E0176`, no file written. Mutation: `clean`, `remove`, `update` and `repl` made to ignore the switches; four tests of `reproducible.rs` fail. `update --locked` is refused whole, so its message names no dependency |
| AC 2: `--offline` | PASS | `reproducible::offline_and_locked_build_from_a_filled_cache`; `policies::offline_uses_a_checked_out_commit_with_the_repository_gone` | the repository is moved away first, so a fetch would fail |
| AC 3: commit not cached | PASS | `policies::offline_refuses_a_commit_that_is_not_cached`, `reproducible::offline_after_clean_fails_naming_the_dependency` | `E0172`, dependency and commit |
| AC 4: no entry | PASS | `reproducible::offline_fails_a_dependency_that_is_not_locked` | `E0172`, dependency, no lockfile made |
| AC 5: neither switch | PASS | `reproducible::without_the_switches_the_lockfile_is_written_as_before` | the whole lockfile |
| CLP-06 AC 1: `raw` | PASS | `raw::a_run_writes_its_raw_file_and_says_so` | the whole header, values and output |
| AC 2: `ac` | PASS | `raw_file::tests::an_ac_pair_is_one_complex_vector` | 2 at 90 degrees is `0 + 2i`, 3 at 180 is `-3`. By hand: ngspice reads `0.99996 - 0.00628i` for 0.99998 at -0.36 degrees |
| AC 2, `-` (amended) | PASS | `raw::a_raw_of_dash_is_standard_output_and_holds_nothing_else`, `a_csv_or_records_of_dash_is_standard_output_and_holds_nothing_else`, `any_two_outputs_of_dash_are_refused_by_name` | the same bytes as the file. By hand: the six pairs refused, sweeps, a full device (exit 1), no file named `-` |
| AC 3: `raw_format` | PASS | `raw::the_ascii_form_is_text_and_the_binary_form_starts_the_same`, `an_unknown_raw_format_exits_1`, `raw_format_without_raw_exits_1` | the values of both forms |
| CLP-07 AC 4: refusals | PASS | `request::tests::raw_is_refused_for_tf_pz_sens_and_sp`, `batch_keys::raw_does_not_go_with_a_sweep`, `raw_file::tests::a_text_leaf_is_refused_naming_the_signal` | key and analysis, batch key, or signal named, `P0010` |
| AC 5: ngspice loads the twins | PASS | `twins::ngspice_loads_the_binary_raw_file_of_every_twin_bit_for_bit`, `ngspice_loads_the_ascii_raw_file_of_every_twin_within_its_contract`, `the_raw_oracle_fails_on_a_changed_value` | every value of the seven twins; one flipped bit fails. The reference is the library's own plot, so a value made wrong before the writer is caught by the unit tests, not here |
| CLP-06 AC 6: `op` | PASS | `raw_file::tests::an_operating_point_is_one_point_of_one_variable_per_row`, `raw::a_run_writes_its_raw_file_and_says_so` | one point, a variable per row |
| CLP-08 AC 1: `.png` | PASS | `plot_png::a_png_plot_has_the_size_of_the_svg`, `a_png_holds_each_series_in_its_colour`; `render::png::tests` | every point of the SVG's paths has the series' colour; frame, ticks, labels, lanes and legend by pixel |
| AC 2: `plot = "-"` | PASS | `plot_terminal::*`; `render::text_plot::tests::two_signals_are_drawn_whole` | the whole text, at most 100 columns, after the table |
| AC 3: another extension | PASS | `request::tests::a_plot_of_another_extension_is_refused`, `plot_png::another_extension_exits_1_naming_plot_and_the_two` | `P0010`, `plot`, `.svg`, `.png` |
| AC 4: a sweep | PASS | `plot_png::a_sweep_draws_its_family_as_a_png`, `plot_terminal::a_sweep_draws_its_family_as_text` | six curves of three values |
| AC 5 (amended): `.svg` bytes, three repairs excepted | PASS | `plot_png::an_svg_plot_is_the_bytes_it_was` | whole files of a run, a sweep and a lane that becomes unknown, tick label text aside. Mutation: one tick colour changed fails it. By hand: nine plots of the base binary and of the head compared; they differ in tick label text and in the lane drawn up to the unknown instant, nowhere else. The third repair (4426a9fda) is reached by no run, because an integer cell holds at most 64 bits; its unit test holds it |
| CLP-09 AC 1: external command | PASS | `external::hello_world_runs_piperine_hello_with_its_arguments`, `the_exit_code_is_the_programs`, `piperine_root_is_the_package_found_upward`, `a_program_a_signal_ends_is_exit_1_and_said` | arguments, code 7, root, signal |
| AC 2: unknown | PASS | `external::an_unknown_command_exits_2_listing_the_built_in_ones` | the whole first line |
| AC 3 (amended): `--list`, a shadowed program left out | PASS | `external::list_shows_the_built_in_commands_and_the_external_ones`, `list_leaves_out_a_program_a_built_in_command_shadows` | every name in order, on a `PATH` of its own; by hand too |
| CLP-10 AC 1, 2: `repl`, `open` | PASS | `repl::open_run_print_quit_prints_the_header_the_table_and_the_value`, `a_run_named_on_the_command_line_is_opened_first`, `the_end_of_input_ends_the_shell` | header, records, rows, value |
| AC 3: `set` | PASS | `repl::set_before_run_changes_the_result`, `set_gives_the_value_param_gives_for_every_type` | the closed form at 2 kOhm; the same table as `--param` for nine types |
| AC 4, 5: `run`, `continue` | PASS | `repl::continue_prints_only_the_new_rows`, `run_twice_is_refused_by_the_library_and_the_shell_goes_on` | the rows of 6 and 7 us alone |
| AC 6, 7: `print`, `info` | PASS | `repl::open_run_print_quit_prints_the_header_the_table_and_the_value`, `info_prints_the_tables_of_piperine_info` | equal to the tables of `piperine info` |
| AC 8, 9: errors, exit code, prompt | PASS | `repl::a_failed_line_makes_the_exit_code_1`, `no_prompt_in_a_pipe` | each code, the session kept. By hand: the prompt on a pseudo-terminal |
| CLP-11 AC 1: the Book | PASS | `book::every_cli_listing_of_the_book_is_what_the_binary_prints`, `the_raw_file_of_the_chapter_loads_in_ngspice` | every listing of the feature is the output of the binary, and the raw file of the chapter is loaded by ngspice. The package commands are shown in the chapter "Files, modules and packages", with a row in "The command line". AC 1 names only "The command line"; the refinement table of the spec names both chapters, and it is judged by that. The test itself is red for one listing that is not of this feature (`piperine test quick`, below) |
| CLP-12 AC 2: H10, `--help` | PASS | `usage::help_lists_exactly_the_commands`; `! grep -q H10 GAPS.md` | the exact list of commands; `GAPS.md` has no H10 |
| Edge cases | PASS | `packages::add_outside_a_package_exits_1_naming_the_manifest`, `tree_of_a_package_without_dependencies_is_one_line`, `raw::a_missing_directory_exits_1_naming_the_path`, `text_plot::tests::a_ninth_series_is_named_and_not_drawn`, `reproducible::offline_after_clean_fails_naming_the_dependency`, `plot_terminal::a_text_plot_follows_the_wrote_line_of_a_csv`, `external::a_built_in_command_wins_over_a_program_of_its_name` | each tried by hand too; of eleven signals eight are drawn and three named |

## Sent back, and closed

| Point | Closed by |
| ----- | --------- |
| CLP-08 AC 5: the tick labels had changed and the test compared a few lines only | the criterion amended; whole files compared (9c239277f) |
| CLP-08 AC 5: a lane is drawn up to the unknown instant, and no plot held it | the criterion amended; a third frozen plot (e0ea91812) |
| CLP-12: H10 was still in `GAPS.md` | 48638d30c |
| CLP-05 AC 1: the switches of `clean`, `remove`, `update` and `repl` were held only at flag parsing | e0eb9eab0 |
| `inventory_guard::a_verdict_fits_its_block` red on the new block `cli#37`; two lists of `external.rs` without `abi-check` after the merge | 634a0716a of all-join-round-3; 8c26493aa |

CLP-09 AC 3 was amended to the behaviour the user accepted (question 93).

## Runs

At d479b47f4: `piperine-cli` `commands` 255 passed, 3 failed; `--lib` 81; `piperine-project` 109; `piperine-api`, filtered to `request`, `raw_file`, `plot`, `packages`, `raw_files` and `batch_keys`, 104; the raw tests of `twins` 3; the root Book's `cli`, `packages` and `inventory_guard` 66; `piperine-cli` Book 19 passed, 1 failed. Two of the three failures of `commands` are the lists of `external.rs`; at 8c26493aa both pass, with the rest of `external` and `usage` (18). By hand the trials were repeated on a binary of d479b47f4, with the same results; the two heads differ in that test file alone.
At 71b327bad besides: `piperine-api --lib` whole, 268; `twins` whole, 9; the root Book's `host` and `buck`.

## Red, not of this feature

- `commands::fmt_check_passes_on_every_standard_library_file`: `std/analog.msl` is not formatted. Red at 177e7737a too.
- `book::every_cli_listing_of_the_book_is_what_the_binary_prints`, for `piperine test quick` alone: the Book has 43 candidates and the binary finds 42. Another agent reported the same figures at 177e7737a; not run there by this verifier.
- `cosim::a_request_param_reaches_the_core` failed once, on its bound of 10 s of elapsed time, with the machine loaded; it passed alone at 177e7737a and in the full run at d479b47f4.

## Seen by the way, no criterion broken

- Two nets whose names differ only in letter case are two vectors in the raw file, as they should be, but ngspice prints both under one lower-case name.
- `add` then `remove` on a manifest with no `[dependencies]` leaves the empty header (A16).
- `--branch` and `--rev` of `add` are tested below the binary only.

## Not run

`crates/piperine-python/tests/test_host_surface.py` and `test_request_keys.py` (they need the wheel), `piperine-repository-guards`, the parity and buck targets, `piperine-api`'s other tests, and the full gate.

The boxes of `tasks.md` are left as they are: the criteria were judged here, not each task, and some boxes name runs listed above as not run.
