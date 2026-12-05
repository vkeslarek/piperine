# msl-cli proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 196 pass, 12 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run shape / test default_members_are_the_green_crates ... ok` | pass |
| C2 | `run usage / test the_binary_is_named_piperine ... ok` | pass |
| C3 | `run shape / test workspace_shape::the_root_package_is_a_reexport_and_nothing_else ... ok` | pass |
| C4 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C5 | `run usage / test help_lists_exactly_the_seven_commands ... ok` | **no test ran** |
| C6 | `run clilib / test cli::tests::every_command_is_built ... ok` | pass |
| C7 | `run usage / test version_prints_the_workspace_version ... ok` | pass |
| C8 | `run usage / test an_unknown_command_or_flag_exits_2 ... ok` | pass |
| C9 | `run project / test discover_takes_the_nearest_manifest_upward ... ok` | pass |
| C10 | `run run / test the_project_flag_uses_that_directory_and_never_searches ... ok` | pass |
| C11 | `run run / test no_manifest_is_e0170_and_exit_1 ... ok` | pass |
| C12 | `run manifest / test a_run_table_is_accepted_and_located ... ok` | pass |
| C13 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C14 | `run project / test a_dependencys_run_table_is_ignored ... ok` | pass |
| C15 | `run run / test a_package_error_is_rendered_with_code_file_and_line ... ok` | pass |
| C16 | `run project / test a_bench_is_the_root_crate_over_the_package_and_its_dependencies ... ok` | pass |
| C17 | `run project / test a_run_without_a_bench_roots_at_the_package ... ok` | pass |
| C18 | `run project / test a_lone_file_with_no_manifest_is_a_crate_alone ... ok` | pass |
| C19 | `run project / test a_file_under_a_package_is_its_bench ... ok` | pass |
| C20 | `run project / test project::a_file_under_src_is_refused_with_p0010 ... ok` | pass |
| C21 | `run apilib / test request::tests::a_run_table_reads_its_nineteen_keys ... ok` | pass |
| C22 | `run clilib / test cli::tests::every_run_key_has_its_flag ... ok` | pass |
| C23 | `run apilib / test request::tests::a_flag_overrides_a_key ... ok` | pass |
| C24 | `run apilib / test request::tests::an_unknown_key_or_a_wrong_type_is_p0010_at_its_span ... ok` | pass |
| C25 | `run apilib / test request::tests::analysis_is_one_of_four ... ok` | pass |
| C26 | `run apilib / test request::tests::a_transient_needs_a_positive_stop ... ok` | pass |
| C27 | `run apilib / test request::tests::a_key_outside_its_analysis_is_p0010 ... ok` | pass |
| C28 | `run project / test a_missing_bench_file_is_p0010_at_the_value ... ok` | pass |
| C29 | `run project / test the_only_run_is_run_without_a_name ... ok` | pass |
| C30 | `run run / test no_name_with_no_run_or_several_lists_them_and_exits_2 ... ok` | pass |
| C31 | `run run / test an_unknown_run_name_lists_the_runs_and_exits_2 ... ok` | pass |
| C32 | `run run / test a_lone_file_without_analysis_exits_2 ... ok` | pass |
| C33 | `run apilib / test request::tests::a_run_name_is_an_identifier ... ok` | pass |
| C34 | `run run / test a_single_valued_flag_given_twice_exits_2 ... ok` | pass |
| C35 | `run session / test the_top_key_names_the_module ... ok` | pass |
| C36 | `run session / test the_one_portless_module_is_the_top ... ok` | pass |
| C37 | `run session / test no_top_or_several_is_p0011_with_candidates ... ok` | pass |
| C38 | `run clilib / test render::diagnostic::tests::a_diagnostic_has_code_file_line_and_excerpt ... ok` | pass |
| C39 | `run run / test a_type_error_is_rendered_with_its_stage_and_exits_1 ... ok` | pass |
| C40 | `run session / test a_missing_rustc_names_rustc_and_the_interpreter ... ok` | pass |
| C41 | `run session / test the_interpreter_refusal_names_the_body_and_the_rust_backend ... ok` | pass |
| C42 | `run apilib / test backend::tests::the_flag_then_the_variable_then_the_key_then_rust ... ok` | pass |
| C43 | `run run / test a_bad_backend_exits_2_for_the_flag_and_1_otherwise ... ok` | pass |
| C44 | `run session / test a_run_compiles_once_and_never_during_an_analysis ... ok` | pass |
| C45 | `run session / test a_top_with_discrete_in_ports_runs_with_them_unknown ... ok` | **no test ran** |
| C46 | `run session / test a_top_with_a_continuous_port_is_the_front_ends_diagnostic ... ok` | **no test ran** |
| C47 | `run analyses / test an_operating_point_is_signal_and_value_in_print_order ... ok` | pass |
| C48 | `run analyses / test a_transient_has_one_row_per_accepted_step ... ok` | pass |
| C49 | `run probes / test the_default_is_the_tops_own_signals_in_order ... ok` | pass |
| C50 | `run probes / test a_node_a_net_and_a_flow_resolve_relative_or_full ... ok` | pass |
| C51 | `run probes / test a_column_is_named_by_the_full_path ... ok` | pass |
| C52 | `run probes / test an_entry_that_names_nothing_is_e0801_before_any_analysis ... ok` | pass |
| C53 | `run analyses / test the_divider_mid_is_7_5_on_both_backends ... ok` | pass |
| C54 | `run analyses / test the_rc_step_follows_one_minus_exp_on_both_backends ... ok` | pass |
| C55 | `run run / test a_solver_failure_prints_no_table_and_exits_1 ... ok` | pass |
| C56 | `run clilib / test render::number::tests::numbers_have_one_text_each ... ok` | pass |
| C57 | `run probes / test a_signal_printed_twice_is_two_columns ... ok` | pass |
| C58 | `run records / test an_emit_gives_one_record_with_time_instance_stream_and_fields ... ok` | pass |
| C59 | `run clilib / test render::record::tests::a_record_is_one_line ... ok` | pass |
| C60 | `run records / test records_arrive_in_time_order ... ok` | pass |
| C61 | `run records / test a_text_field_is_the_sources_literal ... ok` | pass |
| C62 | `run records / test an_unknown_field_is_unknown ... ok` | **no test ran** |
| C63 | `run records / test a_failed_require_is_one_checks_record_with_pass_false ... ok` | pass |
| C64 | `run run / test records_come_before_the_table ... ok` | pass |
| C65 | `run records / test a_design_without_emit_gives_no_record ... ok` | pass |
| C66 | `run records / test a_reserved_stream_keeps_its_name_and_its_site ... ok` | pass |
| C67 | `run run / test run_prints_header_records_blank_line_and_table ... ok` | pass |
| C68 | `run clilib / test render::table::tests::a_table_is_left_aligned_two_spaces_no_trailing_space ... ok` | pass |
| C69 | `run run / test a_completed_run_exits_0 ... ok` | pass |
| C70 | `run run / test a_failure_before_the_analysis_prints_nothing_on_stdout ... ok` | pass |
| C71 | `run run / test records_stay_when_the_analysis_fails ... ok` | pass |
| C72 | `run run / test stdout_is_the_same_from_two_caches_and_two_directories ... ok` | pass |
| C73 | `run run / test a_lone_file_run_is_named_by_its_stem ... ok` | pass |
| C74 | `run run / test a_first_compile_is_announced_on_stderr ... ok` | pass |
| C75 | `run run / test a_closed_stdout_ends_with_exit_1_and_no_panic ... ok` | pass |
| C76 | `run buck / test the_buck_has_its_bench_and_two_runs ... ok` | pass |
| C77 | `run buck / test startup_ends_with_the_reference_at_128 ... ok` | pass |
| C78 | `run buck / test startup_prints_no_failed_check ... ok` | pass |
| C79 | `run buck / test idle_keeps_the_mode_off ... ok` | pass |
| C80 | `run buck / test piperine_test_passes_on_the_buck ... ok` | pass |
| C81 | `run analyses / test a_dc_sweep_has_one_row_per_point ... ok` | pass |
| C82 | `run analyses / test analyses::an_ac_sweep_has_magnitude_and_phase_in_degrees ... ok` | pass |
| C83 | `run apilib / test request::tests::a_dc_sweep_needs_its_four_keys_and_a_step_toward_to ... ok` | pass |
| C84 | `run apilib / test request::tests::per_decade_gives_round_count_log10_plus_one_points ... ok` | pass |
| C85 | `run apilib / test request::tests::an_ac_grid_is_exactly_one_of_two_and_its_range_is_ordered ... ok` | pass |
| C86 | `run analyses / test points_sweeps_linearly ... ok` | pass |
| C87 | `run analyses / test the_rc_corner_is_minus_3_db_and_minus_45_degrees ... ok` | pass |
| C88 | `run analyses / test the_diode_sweep_has_37_rows ... ok` | pass |
| C89 | `run analyses / test a_sweep_of_no_param_is_e0801 ... ok` | pass |
| C90 | `run analyses / test params_are_set_in_order_table_then_flags ... ok` | pass |
| C91 | `run analyses / test a_param_path_that_names_nothing_is_e0801 ... ok` | pass |
| C92 | `run analyses / test a_refused_value_is_e0802_and_nothing_runs ... ok` | pass |
| C93 | `run options / test options::the_divider_with_second_resistance_at_one_kiloohm_gives_5 ... ok` | pass |
| C94 | `run options / test csv_writes_the_table_and_prints_wrote ... ok` | pass |
| C95 | `run options / test an_existing_csv_is_replaced ... ok` | pass |
| C96 | `run options / test an_unwritable_csv_names_the_path_and_exits_1 ... ok` | pass |
| C97 | `run apilib / test table::tests::a_print_grid_has_one_row_per_multiple ... ok` | pass |
| C98 | `run apilib / test table::tests::continuous_is_interpolated_and_discrete_is_held ... ok` | pass |
| C99 | `run options / test a_relative_output_path_is_under_the_project ... ok` | pass |
| C100 | `run apilib / test table::tests::a_grid_wider_than_the_run_is_the_row_at_zero ... ok` | pass |
| C101 | `run records / test keep_matches_a_stream_name_or_its_full_path ... ok` | pass |
| C102 | `run records / test a_filter_entry_that_matches_nothing_is_e0801 ... ok` | pass |
| C103 | `run options / test records_go_to_the_file_as_json_lines_and_not_to_stdout ... ok` | pass |
| C104 | `run options / test an_existing_records_file_is_replaced ... ok` | pass |
| C105 | `run clilib / test render::json::tests::each_value_kind_has_its_json ... ok` | pass |
| C106 | `run options / test csv_and_records_leave_the_header_and_the_wrote_line ... ok` | pass |
| C107 | `run options / test the_stream_flag_keeps_only_that_stream ... ok` | pass |
| C108 | `run twins / test the_three_op_twins_run_on_both_backends ... ok` | pass |
| C109 | `run twins / test the_sweep_and_transient_twins_run_on_both_backends ... ok` | pass |
| C110 | `run twins / test the_two_backends_print_the_same_bytes ... ok` | pass |
| C111 | `run commands / test check_runs_every_stage_and_no_backend ... ok` | pass |
| C112 | `run commands / test check_prints_ok_with_the_counts ... ok` | pass |
| C113 | `run commands / test check_renders_every_diagnostic_and_exits_1 ... ok` | pass |
| C114 | `run commands / test check_without_a_run_says_type_checking_needs_one ... ok` | **no test ran** |
| C115 | `run commands / test check_takes_a_lone_file ... ok` | pass |
| C116 | `run commands / test build_prints_one_line_per_run ... ok` | pass |
| C117 | `run commands / test a_second_build_is_cached_and_compiles_nothing ... ok` | pass |
| C118 | `run commands / test verbose_prints_a_source_path_that_exists ... ok` | pass |
| C119 | `run commands / test build_goes_on_after_a_failing_run_and_exits_1 ... ok` | pass |
| C120 | `run commands / test test_runs_every_run_or_the_named_ones ... ok` | pass |
| C121 | `run commands / test test_prints_pass_with_the_check_count ... ok` | pass |
| C122 | `run apilib / test verdict::tests::no_false_and_no_unknown_pass_is_a_pass ... ok` | **no test ran** |
| C123 | `run commands / test test_prints_fail_and_the_failing_records ... ok` | pass |
| C124 | `run apilib / test verdict::tests::an_unknown_pass_fails ... ok` | **no test ran** |
| C125 | `run commands / test test_prints_no_table_and_no_other_record ... ok` | pass |
| C126 | `run commands / test a_run_that_does_not_complete_is_a_fail ... ok` | pass |
| C127 | `run commands / test the_last_line_counts_and_the_exit_code_follows ... ok` | pass |
| C128 | `run commands / test a_project_without_a_run_passes_with_zero ... ok` | pass |
| C129 | `run commands / test new_creates_the_four_files_and_says_created ... ok` | pass |
| C130 | `run commands / test new_writes_the_rc_example_under_the_new_name ... ok` | pass |
| C131 | `run commands / test new_refuses_an_existing_directory ... ok` | pass |
| C132 | `run commands / test new_refuses_a_name_the_manifest_rule_forbids ... ok` | pass |
| C133 | `run commands / test a_new_project_checks_runs_and_tests ... ok` | pass |
| C134 | `run commands / test new_without_a_name_exits_2 ... ok` | pass |
| C135 | `run commands / test clean_removes_the_target_directory ... ok` | pass |
| C136 | `run commands / test clean_cache_removes_the_compiled_cache ... ok` | pass |
| C137 | `run commands / test clean_with_nothing_to_remove_exits_0 ... ok` | pass |
| C138 | `run commands / test clean_touches_nothing_else ... ok` | pass |
| C139 | `run book / test the_cli_chapter_sits_between_compiler_and_cheatsheet ... ok` | **no test ran** |
| C140 | `run clibook / test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok` | pass |
| C141 | `run clibook / test the_chapter_shows_fmt_and_says_comments_stay ... ok` | pass |
| C142 | `run book / test the_welcome_chapter_says_a_bench_is_msl ... ok` | pass |
| C143 | `run rcpkg / test the_rc_example_resolves_with_no_diagnostic ... ok` | pass |
| C144 | `run clibook / test the_chapter_shows_the_rc_project_file_for_file ... ok` | pass |
| C145 | `run clibook / test the_rc_output_blocks_are_what_the_binary_prints ... ok` | pass |
| C146 | `run clibook_book_buck / test the_buck_block_is_what_the_binary_prints ... ok` | **fail** |
| C147 | `run clibook / test the_chapter_explains_emit_as_print ... ok` | pass |
| C148 | `run clibook / test the_chapter_lists_commands_keys_flags_codes ... ok` | pass |
| C149 | `run clibook / test the_chapter_stands_alone ... ok` | pass |
| C150 | `run book / test every_msl_block_parses ... ok` | pass |
| C151 | `run book / test the_compiler_chapter_says_the_command_line_exists ... ok` | pass |
| C152 | `run book / test the_cheat_sheet_lists_the_seven_commands ... ok` | pass |
| C153 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C154 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C155 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C156 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C157 | `run suite / test repository_records::the_buck_readme_says_how_to_run_it ... ok` | pass |
| C158 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C159 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C160 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C161 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C162 | `run spec_structure / test every_error_code_is_defined_exactly_once ... ok` | pass |
| C163 | `run options / test plot_writes_an_svg_and_prints_wrote ... ok` | pass |
| C164 | `run clilib / test render::svg::tests::one_path_per_signal_with_its_name_and_a_legend ... ok` | pass |
| C165 | `run apilib / test plot::tests::a_value_maps_linearly_onto_the_plot_area ... ok` | pass |
| C166 | `run clilib / test render::svg::tests::each_axis_has_ticks_labels_and_a_title ... ok` | pass |
| C167 | `run apilib / test plot::tests::ticks_are_1_2_5_times_a_power_of_ten ... ok` | pass |
| C168 | `run apilib / test plot::tests::a_discrete_signal_gets_a_lane_and_no_series ... ok` | pass |
| C169 | `run apilib / test plot::tests::an_ac_plot_has_a_db_panel_over_a_degree_panel_and_a_log_axis ... ok` | pass |
| C170 | `run options / test options::a_plot_of_a_gridless_run_draws_every_accepted_step ... ok` | pass |
| C171 | `run apilib / test plot::tests::an_operating_point_has_nothing_to_plot ... ok` | pass |
| C172 | `run apilib / test plot::tests::an_unknown_value_breaks_the_run ... ok` | **no test ran** |
| C173 | `run clilib / test render::svg::tests::the_same_plot_is_the_same_bytes ... ok` | pass |
| C174 | `run options / test an_unwritable_plot_names_the_path_and_exits_1 ... ok` | pass |
| C175 | `run format / test plain_comments_are_listed_with_span_text_and_line_start ... ok` | pass |
| C176 | `run format / test every_plain_comment_comes_out_once_in_order_unchanged ... ok` | pass |
| C177 | `run format / test the_guard_refuses_a_text_that_lost_a_comment ... ok` | pass |
| C178 | `run format / test the_formatted_tree_equals_the_sources ... ok` | pass |
| C179 | `run format / test formatting_twice_changes_nothing ... ok` | pass |
| C180 | `run format / test a_comment_is_anchored_before_after_or_inside ... ok` | pass |
| C181 | `run format / test a_comment_on_its_own_line_stays_before_its_node ... ok` | pass |
| C182 | `run format / test a_trailing_comment_stays_on_its_line ... ok` | pass |
| C183 | `run format / test a_comment_ending_a_block_stays_inside_it ... ok` | pass |
| C184 | `run format / test an_unreachable_comment_marks_its_statement_verbatim ... ok` | pass |
| C185 | `run format / test a_statement_with_an_inner_comment_is_kept_as_written ... ok` | pass |
| C186 | `run format / test blank_lines_collapse_to_one ... ok` | pass |
| C187 | `run format / test a_source_that_does_not_parse_gives_diagnostics_and_no_text ... ok` | pass |
| C188 | `run format / test the_corpus_keeps_every_comment ... ok` | pass |
| C189 | `run format / test the_corpus_keeps_every_tree ... ok` | pass |
| C190 | `run format / test the_corpus_is_stable_under_a_second_format ... ok` | pass |
| C191 | `run print / test print_is_idempotent_over_corpus ... ok` | pass |
| C192 | `run print / test roundtrip_ast_equal_over_corpus ... ok` | pass |
| C193 | `run commands / test fmt_rewrites_what_differs_and_names_it ... ok` | pass |
| C194 | `run commands / test fmt_takes_files ... ok` | pass |
| C195 | `run commands / test fmt_check_writes_nothing_and_exits_1_on_a_difference ... ok` | pass |
| C196 | `run commands / test fmt_skips_a_file_that_does_not_parse_and_exits_1 ... ok` | pass |
| C197 | `run commands / test fmt_on_formatted_files_is_silent ... ok` | pass |
| C198 | `run commands / test fmt_check_passes_on_the_rc_example_and_on_a_new_project ... ok` | pass |
| C199 | `run commands / test a_dc_run_of_a_design_with_records_is_refused_never_passed ... ok` | pass |
| C200 | `run commands / test clean_cache_refuses_a_directory_it_does_not_own ... ok` | pass |
| C201 | `run run / test a_transient_that_ends_before_its_stop_fails_for_table_csv_and_plot ... ok` | **no test ran** |
| C202 | `run clibook / test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok` | pass |
| Run clibook_book_buck | `cargo test -p piperine-cli --test book_buck` | **fail** - exit 101 |
| Build | `cargo build -p piperine-project -p piperine-language -p piperine-solver --all-targets 2>&1 / tee /dev/stderr /` | pass |
| Build | `test ! -f crates/piperine-api/src/failure.rs // cargo build -p piperine-api -p piperine --all-targets 2>&1 / t` | pass |
| Build | `test ! -f crates/piperine-cli/src/cli.rs // cargo build -p piperine-cli --all-targets 2>&1 / tee /dev/stderr /` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |
| Build | `cargo test -p piperine-repository-guards --test boundaries` | pass |

## Output

`Run shape` - exit 0

```
running 8 tests
test workspace_shape::a_declared_main_target_accounts_for_its_own_modules_only ... ok
test workspace_shape::default_members_are_the_green_crates ... ok
test workspace_shape::solver_manifest_has_no_in_tree_development_dependency ... ok
test workspace_shape::the_root_package_is_a_reexport_and_nothing_else ... ok
test workspace_shape::instructions_list_the_kept_crates ... ok
test workspace_shape::examples_hold_only_package_sources ... ok
test workspace_shape::state_records_the_solver_structure_decision ... ok
test workspace_shape::root_tests_hold_no_end_to_end_target ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/boundaries/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/9a7ea3ddb4a8410a/out/boundaries-9a7ea3ddb4a8410a)
```

`Run usage` - exit 0

```
running 5 tests
test usage::the_binary_is_named_piperine ... ok
test usage::version_prints_the_workspace_version ... ok
test usage::help_lists_exactly_the_eight_commands ... ok
test usage::help_lists_the_commands_and_version_prints_the_version ... ok
test usage::an_unknown_command_or_flag_exits_2 ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 101 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.23s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run clilib` - exit 0

```
test render::csv::tests::a_cell_with_a_comma_or_a_quote_is_quoted ... ok
test render::table::tests::a_table_is_left_aligned_two_spaces_no_trailing_space ... ok
test render::svg::tests::one_path_per_signal_with_its_name_and_a_legend ... ok
test cli::tests::a_param_is_kept_as_text_for_its_type ... ok
test render::svg::tests::the_same_plot_is_the_same_bytes ... ok
test render::svg::tests::each_axis_has_ticks_labels_and_a_title ... ok
test cli::tests::a_nodeset_flag_without_equals_exits_2 ... ok
test cli::tests::every_command_is_built ... ok
test cli::tests::every_run_key_has_its_flag ... ok
test render::diagnostic::tests::a_diagnostic_has_code_file_line_and_excerpt ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.16s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/347f65d050084153/out/piperine_cli-347f65d050084153)
```

`Run project` - exit 0

```
test project::a_file_under_src_is_refused_with_p0010 ... ok
test project::a_missing_bench_file_is_p0010_at_the_value ... ok
test project::the_only_run_is_run_without_a_name ... ok
test project::a_lone_file_with_no_manifest_is_a_crate_alone ... ok
test project::a_dependencys_run_table_is_ignored ... ok
test project::a_run_without_a_bench_roots_at_the_package ... ok
test project::a_file_under_a_package_is_its_bench ... ok
test project::a_bench_is_the_root_crate_over_the_package_and_its_dependencies ... ok
test project::a_dependency_crate_is_type_checked ... ok
test project::a_library_package_with_no_run_is_type_checked ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 60 filtered out; finished in 0.38s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/session/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/602b541919feb886/out/session-602b541919feb886)
```

`Run run` - exit 0

```
test run::run_prints_header_records_blank_line_and_table ... ok
test run::the_project_flag_uses_that_directory_and_never_searches ... ok
test run::a_fatal_run_prints_its_message_and_exits_1 ... ok
test run::run_of_a_top_with_a_node_port_is_e0810 ... ok
test run::an_array_of_carriers_prints_by_element_and_whole_in_every_format ... ok
test run::records_stay_when_the_analysis_fails ... ok
test run::number_widths_print_exactly_in_every_format ... ok
test run::run_prints_the_fatal_line_and_exits_1 ... ok
test run::param_of_an_integer_from_the_command_line_reads_from_the_start ... ok
test run::stdout_is_the_same_from_two_caches_and_two_directories ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 75 filtered out; finished in 14.74s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run manifest` - exit 0

```
test manifest::a_valid_manifest_reads_every_package_field ... ok
test manifest::a_rev_is_a_commit_id_of_seven_to_forty_hex_digits ... ok
test manifest::a_bad_package_name_is_e0171 ... ok
test manifest::dependencies_read_in_source_order ... ok
test manifest::git_refs_are_exclusive_and_git_only ... ok
test manifest::invalid_toml_is_e0170_at_its_span ... ok
test manifest::a_dependency_needs_exactly_one_source ... ok
test manifest::every_fault_of_a_manifest_is_reported ... ok
test manifest::a_bad_dependency_name_or_requirement_is_e0171 ... ok
test manifest::a_package_error_renders_as_a_miette_report ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 38 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/project/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-project/5caa8eaab83dc339/out/project-5caa8eaab83dc339)
```

`Run apilib` - exit 0

```
test table::tests::a_transfer_table_has_three_rows_in_order ... ok
test table::tests::a_sensitivity_table_has_a_row_per_with_respect_to ... ok
test table::tests::continuous_is_interpolated_and_discrete_is_held ... ok
test verdict::tests::a_negative_margin_does_not_fail ... ok
test verdict::tests::a_record_of_another_stream_never_decides ... ok
test verdict::tests::a_verdict_counts_checks_and_keeps_only_the_failed_as_they_arrive ... ok
test verdict::tests::only_a_false_pass_fails_a_check ... ok
test verdict::tests::the_last_record_of_each_target_is_kept_in_first_seen_order ... ok
test request::tests::option_keys_are_read_for_every_analysis ... ok
test session::tests::set_at_refuses_a_structural_param_after_the_start_before_the_run ... ok

test result: ok. 79 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.19s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/70504ba1e17960f1/out/piperine_api-70504ba1e17960f1)
```

`Run session` - exit 0

```
test session::a_session_returns_the_statistics_of_its_last_transient ... ok
test session::a_structural_enum_passed_through_a_wrapper_selects_the_variant ... ok
test session::a_structural_params_text_selects_its_variant ... ok
test session::an_option_param_set_to_a_value_or_none ... ok
test session::an_undriven_top_port_without_default_refuses_the_analysis ... ok
test session::an_unknown_variant_is_e0802_listing_the_variants ... ok
test session::an_integer_above_2_pow_53_is_set_exactly ... ok
test session::params_passed_through_a_wrappers_placement_run ... ok
test session::a_structural_param_overrides_before_the_run_and_is_refused_during_it ... ok
test session::a_structural_params_bad_text_is_e0802 ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 40 filtered out; finished in 50.26s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/session/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/602b541919feb886/out/session-602b541919feb886)
```

`Run analyses` - exit 0

```
test analyses::pss_gives_one_period_of_rows ... ok
test analyses::tf_output_naming_nothing_is_e0801 ... ok
test analyses::the_divider_mid_is_7_5_on_both_backends ... ok
test analyses::params_are_set_in_order_table_then_flags ... ok
test analyses::the_rc_corner_is_minus_3_db_and_minus_45_degrees ... ok
test analyses::tf_input_must_be_a_voltage_source ... ok
test analyses::pss_starts_its_orbit_at_tstab ... ok
test analyses::the_diode_sweep_has_37_rows ... ok
test analyses::the_rc_step_follows_one_minus_exp_on_both_backends ... ok
test analyses::a_where_holds_at_equality_and_reads_the_other_params ... ok

test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 13.54s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/analyses/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/32ac21a814f871cd/out/analyses-32ac21a814f871cd)
```

`Run probes` - exit 0

```
running 8 tests
test probes::a_signal_printed_twice_is_two_columns ... ok
test probes::a_merged_node_is_printed_as_the_node_that_survives ... ok
test probes::a_node_a_net_and_a_flow_resolve_relative_or_full ... ok
test probes::a_column_is_named_by_the_full_path ... ok
test probes::the_default_is_the_tops_own_signals_in_order ... ok
test probes::an_entry_that_names_nothing_is_e0801_before_any_analysis ... ok
test probes::a_node_a_flow_and_a_net_resolve_to_their_columns ... ok
test probes::a_probe_with_no_value_in_the_circuit_is_a_failure_naming_it ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 63 filtered out; finished in 2.37s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/session/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/602b541919feb886/out/session-602b541919feb886)
```

`Run records` - exit 0

```
test records::a_reserved_stream_keeps_its_name_and_its_site ... ok
test records::a_digital_only_run_without_finish_reaches_its_stop ... ok
test records::a_text_field_is_the_sources_literal ... ok
test records::a_stream_named_like_a_signal_of_the_same_record_size_keeps_the_signals_changes ... ok
test records::a_require_is_a_pass_or_a_fail ... ok
test records::an_emit_gives_one_record_with_time_instance_stream_and_fields ... ok
test records::a_fatal_record_ends_the_run ... ok
test records::a_run_ended_by_finish_gives_its_rows_to_the_instant ... ok
test records::records_arrive_in_time_order ... ok
test records::keep_matches_a_stream_name_or_its_full_path ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 11 filtered out; finished in 10.03s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/records/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/63d2c8e8c034f3fa/out/records-63d2c8e8c034f3fa)
```

`Run buck` - exit 0

```
running 8 tests
test the_buck_has_its_bench_and_two_runs ... ok
test idle_keeps_the_mode_off ... ok
test the_buck_runs_print_at_most_16_lines ... ok
test startup_ends_within_3_millivolts_of_0_8_volts ... ok
test startup_ends_with_the_reference_at_128 ... ok
test startup_prints_the_whole_start_on_its_grid ... ok
test piperine_test_passes_on_the_buck ... ok
test startup_prints_no_failed_check ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 37.23s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/buck.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/1d93f3f99a4995bc/out/buck-1d93f3f99a4995bc)
```

`Run options` - exit 0

```
test options::records_go_to_the_file_as_json_lines_and_not_to_stdout ... ok
test options::an_existing_records_file_is_replaced ... ok
test options::plot_writes_an_svg_and_prints_wrote ... ok
test options::a_passing_check_is_hidden_a_failing_one_shown_and_all_checks_shows_both ... ok
test options::a_relative_output_path_is_under_the_project ... ok
test options::simparam_flag_is_repeatable_and_a_non_number_is_p0010 ... ok
test options::the_divider_with_second_resistance_at_one_kiloohm_gives_5 ... ok
test options::the_stream_flag_keeps_only_that_stream ... ok
test options::a_long_transient_at_the_default_resolution_lands_its_crossings ... ok
test options::a_param_is_checked_at_equality_and_against_the_others ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 87 filtered out; finished in 12.98s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run twins` - exit 0

```
running 6 tests
test the_sweep_and_transient_twins_run_on_both_backends ... ok
test the_three_op_twins_run_on_both_backends ... ok
test the_two_backends_print_the_same_bytes ... ok
test tran_rc_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_move ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 19.70s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/twins.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/35b634ab1e585d21/out/twins-35b634ab1e585d21)
```

`Run commands` - exit 0

```
test commands::a_second_build_is_cached_and_compiles_nothing ... ok
test commands::test_prints_no_table_and_no_other_record ... ok
test commands::build_prints_one_line_per_run ... ok
test commands::test_prints_pass_with_the_check_count ... ok
test commands::test_prints_fail_and_the_failing_records ... ok
test commands::a_new_project_checks_runs_and_tests ... ok
test commands::the_last_line_counts_and_the_exit_code_follows ... ok
test commands::verbose_prints_a_source_path_that_exists ... ok
test commands::clean_cache_removes_the_compiled_cache ... ok
test commands::test_runs_every_run_or_the_named_ones ... ok

test result: ok. 42 passed; 0 failed; 0 ignored; 0 measured; 64 filtered out; finished in 14.73s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run book` - exit 0

```
test book::the_book_teaches_the_language_on_its_own_terms ... ok
/home/keslarek/Git/piperine-clarity/docs/book/index.html 888432
test book::build_python_writes_an_ignored_index ... ok
test book::the_chapter_has_a_part_per_namespace ... ok
test book::the_chapter_names_every_core_name ... ok
test book::the_chapter_explains_the_prelude_and_the_engine_items ... ok
test book::the_chapter_names_every_prelude_export ... ok
test book::packages_and_cheatsheet_name_std ... ok
test book::every_msl_block_parses ... ok
test book::chapter_blocks_build_against_std ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 2.01s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/spec_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/d156e94471890845/out/spec_structure-d156e94471890845)
```

`Run clibook` - exit 0

```
test the_chapter_shows_fmt_and_says_comments_stay ... ok
test the_chapter_shows_the_session_options ... ok
test blinky_runs_to_its_stop_in_the_book ... ok
test a_plot_draws_a_curve_and_a_legend_per_real_signal_and_a_lane_per_digital_one ... ok
test the_clipper_runs_as_the_book_prints ... ok
test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok
test the_cycle_counter_prints_three_pulses ... ok
test the_chapter_runs_each_new_analysis ... ok
test the_rc_output_blocks_are_what_the_binary_prints ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 36.11s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run rcpkg` - exit 0

```
running 7 tests
test project::a_package_error_stops_load_project ... ok
test project::the_project_root_is_the_nearest_manifest ... ok
test project::the_crate_holds_no_retired_surface ... ok
test project::the_crate_reports_exactly_the_package_phase_codes ... ok
test project::load_project_builds_the_design_of_a_package_graph ... ok
test project::a_model_error_is_a_diagnostic_not_a_package_error ... ok
test project::the_rc_example_resolves_with_no_diagnostic ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 46 filtered out; finished in 0.18s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/project/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-project/5caa8eaab83dc339/out/project-5caa8eaab83dc339)
```

`Run clibook_book_buck` - exit 101

```
5.985000e-4  128                         Regulate      8.034380e-1
5.990000e-4  128                         Regulate      8.033096e-1
5.995000e-4  128                         Regulate      8.029870e-1
6.000000e-4  128                         Regulate      8.024729e-1
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    the_buck_block_is_what_the_binary_prints

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.92s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/book_buck.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b263a1929a0551ee/out/book_buck-b263a1929a0551ee)
error: test failed, to rerun pass `-p piperine-cli --test book_buck`
```

`Run suite` - exit 0

```
test suite_hygiene::every_ignored_doc_example_is_registered ... ok
test suite_hygiene::no_ignored_tests ... ok
test suite_hygiene::no_file_scope_lint_suppression ... ok
test suite_hygiene::no_disabled_test_code ... ok
test suite_hygiene::retired_unknown_codes_are_raised_nowhere ... ok
test test_code::no_test_support_is_shared_by_path ... ok
test test_code::no_allow_in_test_code ... ok
test suite_hygiene::every_unknown_test_has_a_successor ... ok
test suite_report::the_suite_report_has_before_and_after ... ok
test target_plan::no_crate_has_more_targets_than_its_plan ... ok

test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.90s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/suite/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
```

`Run spec_structure` - exit 0

```
running 7 tests
test structure::error_code_rows_carry_a_code_and_a_replacement ... ok
test structure::construct_counts_58_constructs ... ok
test structure::appendix_methods_is_in_the_file_map_and_navigation ... ok
test structure::every_method_called_in_a_spec_fence_is_catalogued ... ok
test structure::the_revision_note_names_every_special_case_removed ... ok
test structure::every_error_code_is_defined_exactly_once ... ok
test structure::every_internal_link_of_the_specification_names_a_heading_that_exists ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 24 filtered out; finished in 0.11s

    Finished `test` profile [unoptimized] target(s) in 0.23s
     Running tests/spec_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/d156e94471890845/out/spec_structure-d156e94471890845)
```

`Run format` - exit 0

```
test format::blank_lines_collapse_to_one ... ok
test format::a_statement_with_an_inner_comment_is_kept_as_written ... ok
test format::the_guard_refuses_a_text_that_lost_a_comment ... ok
test format::the_formatted_tree_equals_the_sources ... ok
test format::formatting_twice_changes_nothing ... ok
test format::every_standard_library_file_is_in_the_formatters_form ... ok
test format::formatting_keeps_the_printed_tree_of_every_shipped_source ... ok
test format::the_corpus_keeps_every_comment ... ok
test format::the_corpus_keeps_every_tree ... ok
test format::the_corpus_is_stable_under_a_second_format ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 96 filtered out; finished in 17.67s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```

`Run print` - exit 0

```
test print::block_doc_comments_are_kept ... ok
test print::string_literals_are_printed_verbatim ... ok
test print::statement_and_hardware_docs_round_trip ... ok
test print::field_shorthand_prints_as_written ... ok
test print::raw_strings_print_as_written ... ok
test print::printer_preserves_docs_and_attributes ... ok
test print::the_printer_and_the_object_model_hold_no_removed_form ... ok
test print::roundtrip_ast_equal_over_corpus ... ok
test print::print_is_idempotent_over_corpus ... ok
test print::long_chains_print_without_overflow ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 102 filtered out; finished in 1.09s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```
