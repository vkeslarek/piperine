# spice-models proofs

**HEAD**: a90d86ff1
**Tree**: clean
**Shell**: /bin/sh
**Result**: 75 pass, 1 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `cargo test -p piperine-repository-guards --test documentation spice::map` | pass |
| C2 | `cargo test -p piperine-repository-guards --test documentation spice::map` | pass |
| C3 | `cargo test -p piperine-language --test std spice::gates` | pass |
| C4 | `cargo test -p piperine-language --test std spice::gates` | pass |
| C5 | `cargo test -p piperine-repository-guards --test documentation spice::map` | pass |
| C6 | `cargo test -p piperine-repository-guards --test documentation spice::excluded` | pass |
| C7 | `cargo test -p piperine-parity --test parity spice::scaffold` | pass |
| C8 | `cargo test -p piperine-repository-guards --test documentation spice::interface` | pass |
| C9 | `cargo test -p piperine-language --test std on_demand` | pass |
| C9 | `cargo test -p piperine-language --test std spice::skeleton` | pass |
| C10 | `cargo test -p piperine-language --test std spice::gates` | pass |
| C11 | `cargo test -p piperine-language --test std spice::gates` | pass |
| C12 | `cargo test -p piperine-language --test std spice::gates` | pass |
| C13 | `cargo test -p piperine-language --test std spice::gates` | pass |
| C14 | `cargo test -p piperine-parity --test parity spice` | pass |
| C15 | `cargo test -p piperine-parity --test parity spice` | pass |
| C16 | `cargo test -p piperine-parity --lib spice::generate` | pass |
| C16 | `cargo test -p piperine-language --test std spice::gates` | pass |
| C17 | `cargo test -p piperine-parity --test parity spice` | pass |
| C18 | `cargo test -p piperine-parity --test parity spice` | pass |
| C19 | `cargo test -p piperine-parity --test parity spice` | pass |
| C20 | `cargo test -p piperine-parity --test parity spice` | pass |
| C21 | `cargo test -p piperine-language --test std spice::skeleton` | pass |
| C21 | `cargo test -p piperine-parity --test parity spice` | pass |
| C22 | `cargo test -p piperine-language --test types_modules alias` | pass |
| C23 | `cargo test -p piperine-language --test elab_structure alias` | pass |
| C24 | `cargo test -p piperine-language --test elab_structure alias` | pass |
| C25 | `cargo test -p piperine-language --test elab_structure alias` | pass |
| C26 | `cargo test -p piperine-language --test elab_structure alias` | pass |
| C26 | `cargo test -p piperine-parity --test source_structure aliases` | pass |
| C27 | `cargo test -p piperine-language --test elab_structure alias` | pass |
| C28 | `cargo test -p piperine-language --test types_modules alias` | pass |
| C29 | `cargo test -p piperine-api --test session aliases` | pass |
| C30 | `cargo test -p piperine-language --test pom alias` | pass |
| C31 | `cargo test -p piperine-language --test msl alias` | pass |
| C31 | `cargo test -p piperine-language --test spec_structure codes` | pass |
| C32 | `cargo test -p piperine --test book modules::` | pass |
| C32 | `cargo test -p piperine-language --test spec_structure` | pass |
| C33 | `cargo test -p piperine-language --test types_analog convolve` | pass |
| C33 | `cargo test -p piperine-language --test elab_analog convolve` | pass |
| C34 | `cargo test -p piperine-analog-solver --test boundary convolution` | pass |
| C35 | `cargo test -p piperine-abi --test contract convolution` | pass |
| C35 | `cargo test -p piperine-analog-solver --test boundary convolution` | pass |
| C36 | `cargo test -p piperine-parity --test source_behavior convolve` | pass |
| C36 | `cargo test -p piperine --test book core_std::` | pass |
| C37 | `cargo test -p piperine-parity --test parity spice` | pass |
| C38 | `cargo test -p piperine-parity --test parity spice` | pass |
| C39 | `cargo test -p piperine-parity --test parity spice` | pass |
| C40 | `cargo test -p piperine-parity --test parity spice` | pass |
| C41 | `cargo test -p piperine-parity --test parity spice` | pass |
| C42 | `cargo test -p piperine-parity --test parity spice` | pass |
| C43 | `cargo test -p piperine-repository-guards --test documentation spice::notice` | pass |
| C44 | `cargo test -p piperine-parity --test source_structure capabilities` | pass |
| C44 | `cargo test -p piperine-parity --test source_execution scale` | **fail** |
| C45 | `cargo test -p piperine-parity --test parity spice::gates` | pass |
| C46 | `cargo test -p piperine-parity --test parity spice::gates` | pass |
| C47 | `cargo test -p piperine-parity --test parity spice` | pass |
| C48 | `cargo test -p piperine-parity --test parity spice::gates` | pass |
| C49 | `cargo test -p piperine-parity --test parity spice::gates` | pass |
| C50 | `cargo test -p piperine-parity --test parity spice::gates` | pass |
| C51 | `cargo test -p piperine-parity --test parity spice::gates` | pass |
| C52 | `cargo test -p piperine-parity --test parity spice::gates` | pass |
| C53 | `cargo test -p piperine-parity --test parity spice` | pass |
| C54 | `cargo test -p piperine-parity --test parity spice` | pass |
| C55 | `cargo test -p piperine-parity --test parity spice::scaffold` | pass |
| C56 | `cargo test -p piperine --test book spice` | pass |
| C57 | `cargo test -p piperine --test book spice` | pass |
| C58 | `cargo test -p piperine --test book spice` | pass |
| C59 | `cargo test -p piperine --test book spice` | pass |
| C60 | `cargo test -p piperine --test book spice` | pass |
| C61 | `cargo test -p piperine-repository-guards --test documentation spice::interface` | pass |
| C62 | `cargo test -p piperine-parity --test parity spice::gates` | pass |
| C62 | `cargo test -p piperine-repository-guards --test documentation spice::excluded` | pass |
| C63 | `cargo test -p piperine-parity --test source_structure capabilities` | pass |
| Build | `cargo build --workspace --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite` | pass |

## Output

`cargo test -p piperine-repository-guards --test documentation spice::map` - exit 0

```
running 4 tests
test spice::map::a_fresh_rendering_is_byte_identical ... ok
test spice::map::the_extractor_reads_the_files_in_a_fixed_order ... ok
test spice::map::every_row_is_a_param_or_a_row_of_the_closed_list_and_never_neither ... ok
test spice::map::parameters_has_one_row_per_settable_parameter_of_the_in_scope_devices ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 24 filtered out; finished in 0.02s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/documentation/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-repository-guards/bdf680d7206f99ad/out/documentation-bdf680d7206f99ad)
```

`cargo test -p piperine-language --test std spice::gates` - exit 0

```
running 8 tests
test spice::gates::a_parameter_with_a_name_ngspice_does_not_have_is_reported ... ok
test spice::gates::an_extern_module_or_an_intrinsic_is_reported ... ok
test spice::gates::a_name_that_abbreviates_a_word_is_reported_and_full_words_and_acronyms_are_not ... ok
test spice::gates::a_parameter_missing_from_a_module_is_reported_with_the_model_and_the_parameter ... ok
test spice::gates::a_module_or_a_param_without_a_doc_comment_is_reported ... ok
test spice::gates::a_model_absent_from_the_library_is_not_yet_delivered_by_phase ... ok
test spice::gates::the_device_table_has_a_row_for_every_device_of_the_map ... ok
test spice::gates::the_library_as_it_is_passes_every_gate_and_reports_what_is_not_yet_delivered ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 85 filtered out; finished in 0.05s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/std/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-language/53517a2bbbf30dc8/out/std-53517a2bbbf30dc8)
```

`cargo test -p piperine-repository-guards --test documentation spice::excluded` - exit 0

```
running 2 tests
test spice::excluded::a_name_without_a_row_that_says_not_provided_is_found ... ok
test spice::excluded::every_excluded_device_and_code_model_is_a_row_of_the_gaps_file_that_says_not_provided ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 26 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/documentation/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-repository-guards/bdf680d7206f99ad/out/documentation-bdf680d7206f99ad)
```

`cargo test -p piperine-parity --test parity spice::scaffold` - exit 0

```
running 8 tests
test spice::scaffold::a_cell_names_a_contract_by_its_constant ... ok
test spice::scaffold::a_cell_with_a_twin_or_a_reason_is_complete_and_a_twin_with_a_file_missing_is_not ... ok
test spice::scaffold::a_matrix_cell_with_no_twin_and_no_reason_fails_naming_the_cell ... ok
test spice::scaffold::a_number_in_a_matrix_is_refused ... ok
test spice::scaffold::the_reference_version_is_the_one_the_library_names ... ok
test spice::scaffold::with_another_ngspice_installed_the_target_says_so_and_does_not_pass ... ok
test spice::scaffold::a_matrix_over_a_module_of_the_test_walks_against_the_oracle ... ok
test spice::scaffold::a_quantity_that_differs_from_the_oracle_fails_under_the_cells_contract - should panic ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 57 filtered out; finished in 0.24s

   Compiling piperine-parity v0.4.0 (/home/keslarek/Git/piperine-spice/crates/piperine-parity)
    Finished `test` profile [unoptimized] target(s) in 1.03s
     Running tests/parity/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-parity/2896d14ef23e018c/out/parity-2896d14ef23e018c)
```

`cargo test -p piperine-repository-guards --test documentation spice::interface` - exit 0

```
running 4 tests
test spice::interface::a_family_with_a_module_and_no_page_is_refused_naming_the_family ... ok
test spice::interface::the_params_of_a_module_are_the_lines_of_its_own_level ... ok
test spice::interface::a_page_without_a_row_for_a_param_is_refused_naming_the_module_and_the_param ... ok
test spice::interface::the_standard_library_as_it_is_has_a_page_for_each_family_with_a_module ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 24 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/documentation/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-repository-guards/bdf680d7206f99ad/out/documentation-bdf680d7206f99ad)
```

`cargo test -p piperine-language --test std on_demand` - exit 0

```
running 5 tests
test on_demand::a_design_that_names_no_item_of_a_namespace_does_not_read_its_file ... ok
test on_demand::an_error_in_a_file_is_reported_when_a_path_reaches_the_file_and_only_then ... ok
test on_demand::a_path_into_a_namespace_reads_its_file_and_not_the_files_of_its_own_namespaces ... ok
test on_demand::the_library_test_reaches_every_namespace_of_the_embedded_library ... ok
test on_demand::the_elaboration_of_an_empty_design_and_of_rc_stays_within_the_bound ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 88 filtered out; finished in 1.22s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/std/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-language/53517a2bbbf30dc8/out/std-53517a2bbbf30dc8)
```

`cargo test -p piperine-language --test std spice::skeleton` - exit 0

```
running 9 tests
test spice::skeleton::appendix_i_is_in_the_file_map_and_the_navigation ... ok
test spice::skeleton::a_module_has_a_subsection_with_its_ports_and_its_params ... ok
test spice::skeleton::the_page_lists_every_constant_with_its_value ... ok
test spice::skeleton::appendix_i_is_fresh ... ok
test spice::skeleton::device_kelvin_is_a_function_of_the_temperature_namespace ... ok
test spice::skeleton::the_version_is_the_release_the_library_is_written_from ... ok
test spice::skeleton::a_constant_resolves_by_its_path_and_not_by_its_bare_name ... ok
test spice::skeleton::no_item_of_the_library_is_visible_without_its_path ... ok
test spice::skeleton::the_constants_equal_ngspice_47_to_the_last_digit ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 84 filtered out; finished in 1.00s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/std/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-language/53517a2bbbf30dc8/out/std-53517a2bbbf30dc8)
```

`cargo test -p piperine-parity --test parity spice` - exit 0

```
test spice::scaffold::the_reference_version_is_the_one_the_library_names ... ok
test spice::scaffold::with_another_ngspice_installed_the_target_says_so_and_does_not_pass ... ok
test grid::the_grid_of_tran_rc_has_a_row_at_every_time_ngspice_exports ... ok
test grid::tran_rc_on_the_grid_agrees_with_ngspice ... ok
test tran::uic_rc_runs_and_prints_the_skip_line_without_ngspice ... ok
test op::diode_series_resistance_runs_and_prints_the_skip_line_without_ngspice ... ok
test noise::noise_switch_open_agrees_with_ngspice ... ok
test spice::scaffold::a_matrix_over_a_module_of_the_test_walks_against_the_oracle ... ok
test spice::scaffold::a_quantity_that_differs_from_the_oracle_fails_under_the_cells_contract - should panic ... ok
test noise::noise_twins_run_and_print_the_skip_line_without_ngspice ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 46 filtered out; finished in 0.69s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/parity/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-parity/2896d14ef23e018c/out/parity-2896d14ef23e018c)
```

`cargo test -p piperine-parity --lib spice::generate` - exit 0

```
running 3 tests
test spice::generate::tests::a_renamed_param_is_spelled_each_way_on_each_side ... ok
test spice::generate::tests::the_generated_twin_is_committed_and_a_fresh_generation_is_identical ... ok
test spice::generate::tests::a_generated_pair_for_a_module_of_the_tests_own_runs_in_ngspice_and_compiled_and_agrees ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 49 filtered out; finished in 0.19s

   Compiling piperine-parity v0.4.0 (/home/keslarek/Git/piperine-spice/crates/piperine-parity)
    Finished `test` profile [unoptimized] target(s) in 1.28s
     Running unittests src/lib.rs (/var/tmp/piperine-target-spice/debug/build/piperine-parity/e242a3047192fe1b/out/piperine_parity-e242a3047192fe1b)
```

`cargo test -p piperine-language --test types_modules alias` - exit 0

```
running 6 tests
test alias::a_target_that_is_no_module_or_alias_is_e0380_at_the_target ... ok
test alias::a_private_alias_is_invisible_from_another_crate ... ok
test alias::an_alias_in_a_type_position_is_e0382_at_the_path ... ok
test alias::an_alias_that_depends_on_itself_is_e0381_at_its_target ... ok
test alias::an_alias_is_imported_published_again_and_reached_by_path_as_a_module_is ... ok
test alias::a_generic_alias_gives_its_module_the_arguments_its_target_writes ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 72 filtered out; finished in 0.22s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/types_modules/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-language/9dd8ab32378f5e17/out/types_modules-9dd8ab32378f5e17)
```

`cargo test -p piperine-language --test elab_structure alias` - exit 0

```
running 8 tests
test structure::a_merged_node_keeps_its_authored_path_as_an_alias_of_its_survivor ... ok
test alias::a_function_returning_an_alias_template_places_through_a_callable_param ... ok
test alias::an_alias_of_an_alias_replaces_and_adds ... ok
test alias::a_placement_through_an_alias_binds_the_alias_then_its_own_block ... ok
test alias::the_origins_round_trip_through_the_serialized_ir ... ok
test alias::an_option_left_out_is_none_and_none_removes_what_an_alias_bound ... ok
test alias::the_instance_is_the_one_written_out_in_full_but_for_its_origins ... ok
test alias::each_refusal_has_its_code_its_span_and_the_names_the_rule_lists ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 192 filtered out; finished in 0.34s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/elab_structure/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-language/82db16e25dc8fa57/out/elab_structure-82db16e25dc8fa57)
```

`cargo test -p piperine-parity --test source_structure aliases` - exit 0

```
running 3 tests
test aliases::the_ac_response_through_an_alias_is_the_one_written_out ... ok
test aliases::the_operating_point_through_an_alias_is_the_one_written_out ... ok
test aliases::the_transient_through_an_alias_is_the_one_written_out ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 119 filtered out; finished in 1.15s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/source_structure/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-parity/b7acf6690878cc6f/out/source_structure-b7acf6690878cc6f)
```

`cargo test -p piperine-api --test session aliases` - exit 0

```
running 4 tests
test aliases::the_alias_list_names_every_instance_in_generation_loops_too ... ok
test aliases::a_set_of_an_alias_bound_param_is_checked_and_moves_its_origin_to_the_host ... ok
test aliases::the_metadata_shows_the_origin_of_every_param_of_an_instance_placed_through_a_two_level_alias ... ok
test aliases::a_dc_sweep_and_a_sensitivity_of_an_alias_bound_param_equal_those_of_the_design_written_out ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 75 filtered out; finished in 0.64s

   Compiling piperine-api v0.4.0 (/home/keslarek/Git/piperine-spice/crates/piperine-api)
    Finished `test` profile [unoptimized] target(s) in 5.33s
     Running tests/session/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-api/549001a0bb667b24/out/session-549001a0bb667b24)
```

`cargo test -p piperine-language --test pom alias` - exit 0

```
running 8 tests
test resolve::use_self_with_alias_and_nesting ... ok
test resolve::a_trait_imported_under_an_alias_is_in_scope ... ok
test alias::an_alias_keeps_its_own_bindings_docs_and_visibility_as_written ... ok
test alias::an_alias_of_an_alias_of_a_module_is_three_items_each_walkable_to_the_next ... ok
test alias::a_generic_alias_holds_its_generics_and_its_target_arguments_as_written ... ok
test alias::an_instance_placed_through_an_alias_names_that_alias ... ok
test classify::access_alias_resolves_by_first_argument ... ok
test alias::a_design_with_aliases_rebuilds_its_tree_and_its_json ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 292 filtered out; finished in 0.20s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/pom/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-language/f9687b0b73e47d87/out/pom-f9687b0b73e47d87)
```

`cargo test -p piperine-language --test msl alias` - exit 0

```
running 6 tests
test alias::a_broken_alias_names_what_it_expected ... ok
test alias::an_alias_out_of_namespace_scope_is_e0383_at_the_alias ... ok
test alias::the_tree_keeps_the_alias_as_written ... ok
test alias::alias_stays_an_identifier_where_no_identifier_follows_it ... ok
test alias::every_alias_of_the_specification_and_the_design_parses_and_prints_back ... ok
test alias::the_formatter_leaves_a_formatted_alias_unchanged ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 114 filtered out; finished in 0.02s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/msl/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-language/6cc98e478fcd819b/out/msl-6cc98e478fcd819b)
```

`cargo test -p piperine-language --test spec_structure codes` - exit 0

```
running 5 tests
test codes::every_owned_code_names_its_owner_and_construct ... ok
test codes::no_source_spells_p0002 ... ok
test codes::this_features_codes_are_all_raised ... ok
test codes::no_owned_code_is_raised ... ok
test codes::every_spec_code_is_raised_or_owned ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 26 filtered out; finished in 0.06s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/spec_structure/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-language/c5f99832f4e867ee/out/spec_structure-c5f99832f4e867ee)
```

`cargo test -p piperine --test book modules::` - exit 0

```
test modules::a_ladder_written_out_runs_an_operating_point_and_a_dc_sweep ... ok
test modules::the_host_reads_the_origin_of_a_param_and_the_instances_of_an_alias ... ok
test modules::the_ladder_runs_for_an_operating_point_and_a_sweep ... ok
test modules::the_refusals_of_an_alias_name_what_the_section_says ... ok
test modules::the_switched_capacitor_integrator_is_a_netlist_that_runs ... ok
test modules::the_pi_controller_runs_with_its_generic_idt ... ok
test modules::the_swappable_mosfet_listing_runs ... ok
test modules::the_alias_file_runs_at_each_of_its_tops ... ok
test modules::the_memory_bank_of_bundle_cells_runs ... ok
test modules::the_multiplicity_listing_runs_as_four_in_parallel ... ok

test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 375 filtered out; finished in 1.36s

    Finished `test` profile [unoptimized] target(s) in 0.11s
     Running tests/book/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine/78627a02f3923d63/out/book-78627a02f3923d63)
```

`cargo test -p piperine-language --test spec_structure` - exit 0

```
test structure::the_revision_note_names_every_special_case_removed ... ok
/home/keslarek/Git/piperine-spice/docs/book/index.html 1012006
test book::the_chapter_has_a_part_per_namespace ... ok
test book::packages_and_cheatsheet_name_std ... ok
test structure::every_error_code_is_defined_exactly_once ... ok
test book::build_python_writes_an_ignored_index ... ok
test book::the_chapter_names_every_core_name ... ok
test structure::every_internal_link_of_the_specification_names_a_heading_that_exists ... ok
test codes::this_features_codes_are_all_raised ... ok
test book::chapter_blocks_build_against_std ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.66s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/spec_structure/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-language/c5f99832f4e867ee/out/spec_structure-c5f99832f4e867ee)
```

`cargo test -p piperine-language --test types_analog convolve` - exit 0

```
running 3 tests
test convolve::convolve_in_a_fn_is_e0350 ... ok
test convolve::a_kernel_or_a_response_of_another_shape_or_a_value_of_another_type_is_a_mismatch ... ok
test convolve::convolve_types_as_an_f64_with_its_tolerances_left_out_given_or_none ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 72 filtered out; finished in 0.06s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/types_analog/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-language/42df6ae6467eef78/out/types_analog-42df6ae6467eef78)
```

`cargo test -p piperine-language --test elab_analog convolve` - exit 0

```
running 7 tests
test convolve::a_tolerance_that_is_not_a_constant_or_a_param_is_p0001 ... ok
test convolve::ddx_through_a_convolve_holds_its_result_constant ... ok
test convolve::a_closure_inside_the_input_of_a_convolve_is_p0001 ... ok
test convolve::a_convolve_in_a_loop_whose_count_does_not_fold_is_e0416 ... ok
test convolve::a_convolve_is_one_site_read_as_its_output_pin ... ok
test convolve::an_option_binding_or_a_closure_inside_the_input_or_the_steady_gain_of_a_convolve_is_p0001 ... ok
test convolve::a_kernel_a_response_or_a_steady_gain_that_varies_is_e0458 ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 49 filtered out; finished in 0.44s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/elab_analog/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-language/67d63e92835a0149/out/elab_analog-67d63e92835a0149)
```

`cargo test -p piperine-analog-solver --test boundary convolution` - exit 0

```
test convolution::the_fixture_kernel_is_the_second_integral_of_its_impulse_response ... ok
test convolution::a_parameter_derivative_through_a_convolution_is_refused_naming_the_term ... ok
test convolution::a_kernel_function_that_reads_a_slot_outside_the_parameter_cone_is_refused_naming_it ... ok
test convolution::an_exponential_kernel_is_its_response_in_a_small_signal_sweep ... ok
test convolution::a_kernel_value_that_is_not_finite_fails_the_solve_naming_the_term ... ok
test convolution::an_exponential_kernel_is_its_steady_gain_in_an_equilibrium ... ok
test convolution::compaction_keeps_a_constant_signal_to_two_samples ... ok
test convolution::an_exponential_kernel_equals_the_rc_filter_it_is_in_a_transient ... ok
test convolution::compaction_moves_a_result_by_less_than_its_tolerance ... ok
test convolution::a_rejected_step_and_a_restore_leave_the_history_as_it_was ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.11s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/boundary/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-analog-solver/3c711cd354e91113/out/boundary-3c711cd354e91113)
```

`cargo test -p piperine-abi --test contract convolution` - exit 0

```
test convolution::the_convolution_constants_and_the_term_layout_hold_the_values_of_the_specification ... ok
test convolution::a_function_that_reads_the_lag_and_writes_no_kernel_value_is_refused ... ok
test convolution::a_convolution_term_without_one_writer_of_each_kernel_aspect_is_refused_at_the_term ... ok
test convolution::a_compaction_tolerance_that_names_no_real_or_no_pin_is_refused ... ok
test convolution::a_kernel_aspect_of_a_term_of_another_operator_is_refused ... ok
test convolution::a_response_written_as_one_real_is_refused_for_its_byte_length ... ok
test convolution::a_steady_gain_that_reads_the_frequency_and_a_response_that_reads_the_time_are_refused ... ok
test convolution::a_kernel_function_that_writes_more_or_declares_a_partial_is_refused ... ok
test convolution::a_kernel_function_that_reads_what_condition_four_does_not_allow_is_refused ... ok
test convolution::a_convolution_term_with_its_three_functions_freezes_and_reads_back ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 31 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/contract/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-abi/807da4ad602b0f28/out/contract-807da4ad602b0f28)
```

`cargo test -p piperine-parity --test source_behavior convolve` - exit 0

```
running 4 tests
test convolve::a_design_with_a_convolution_round_trips_through_the_serialized_ir ... ok
test convolve::a_convolve_low_pass_equals_its_rc_network_in_a_sweep ... ok
test convolve::a_convolve_low_pass_equals_its_rc_network_in_a_transient ... ok
test convolve::a_kernel_zero_before_a_lag_is_a_delay ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 72 filtered out; finished in 0.35s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/source_behavior/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-parity/c66250a97fe8c756/out/source_behavior-c66250a97fe8c756)
```

`cargo test -p piperine --test book core_std::` - exit 0

```
test core_std::a_varying_convolve_is_e0458_and_a_late_kernel_looks_back_its_lag ... ok
test core_std::the_convolve_low_pass_follows_its_ramp_and_its_rc_response ... ok
test core_std::a_crates_own_vt_replaces_the_library_one ... ok
test core_std::the_rc_module_of_the_carriers_part_runs ... ok
test core_std::the_tour_module_runs_its_analog_and_digital_blocks ... ok
test core_std::the_watchdog_builds_with_its_u16_param ... ok
test core_std::the_watchdog_ends_the_run_at_the_fourth_edge_with_the_button_held ... ok
test core_std::the_probes_have_the_short_names_the_nature_gives ... ok
test core_std::the_resolved_line_runs_on_its_nature ... ok
test core_std::the_register_with_a_setup_check_runs ... ok

test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 377 filtered out; finished in 0.98s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine/78627a02f3923d63/out/book-78627a02f3923d63)
```

`cargo test -p piperine-repository-guards --test documentation spice::notice` - exit 0

```
running 7 tests
test spice::notice::a_file_the_notice_does_not_list_is_refused_in_the_header_and_in_the_sentence ... ok
test spice::notice::a_model_file_without_the_header_is_refused ... ok
test spice::notice::a_namespace_file_needs_no_header_but_a_module_in_it_needs_the_sentence ... ok
test spice::notice::a_module_whose_description_does_not_name_its_source_and_the_notice_is_refused ... ok
test spice::notice::the_notice_of_ngspice_and_the_library_files_pass_the_rules ... ok
test spice::notice::a_notice_without_the_terms_or_the_list_is_refused ... ok
test spice::notice::the_standard_librarys_spice_namespace_carries_the_notice ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 21 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/documentation/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-repository-guards/bdf680d7206f99ad/out/documentation-bdf680d7206f99ad)
```

`cargo test -p piperine-parity --test source_structure capabilities` - exit 0

```
running 4 tests
test capabilities::a_laplace_filter_with_coefficients_over_params_is_refused_by_name ... ok
test capabilities::a_pub_node_of_an_instance_connects_to_a_sibling ... ok
test capabilities::a_result_module_with_a_param_block_sits_inside_a_value_input_and_its_at_reads_a_param ... ok
test capabilities::a_function_returns_a_template_through_an_alias_under_fn ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 118 filtered out; finished in 0.38s

    Finished `test` profile [unoptimized] target(s) in 0.11s
     Running tests/source_structure/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-parity/b7acf6690878cc6f/out/source_structure-b7acf6690878cc6f)
```

`cargo test -p piperine-parity --test source_execution scale` - exit 101

```
ac sweep | 0.00 | 0.00 | 0.00 | 0.0 | 51 | 0
transient | 0.01 | 0.00 | 0.01 | 0.2 | 51 | 0

note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    scale::the_large_model_runs_every_analysis_and_each_stage_stays_within_its_bound

test result: FAILED. 3 passed; 1 failed; 0 ignored; 0 measured; 40 filtered out; finished in 3.33s

   Compiling piperine-parity v0.4.0 (/home/keslarek/Git/piperine-spice/crates/piperine-parity)
    Finished `test` profile [unoptimized] target(s) in 0.72s
     Running tests/source_execution/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-parity/14b4d29d485d25a7/out/source_execution-14b4d29d485d25a7)
error: test failed, to rerun pass `-p piperine-parity --test source_execution`
```

`cargo test -p piperine-parity --test parity spice::gates` - exit 0

```
running 4 tests
test spice::gates::a_model_with_a_twin_that_sets_every_param_has_no_uncovered_param ... ok
test spice::gates::a_param_no_twin_sets_is_listed_and_a_model_over_its_ceiling_fails ... ok
test spice::gates::every_matrix_of_the_tree_is_complete ... ok
test spice::gates::a_cell_with_neither_a_twin_nor_a_reason_fails_the_gate_naming_the_model_and_the_cell ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 61 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/parity/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine-parity/2896d14ef23e018c/out/parity-2896d14ef23e018c)
```

`cargo test -p piperine --test book spice` - exit 0

```
running 2 tests
test cli::the_options_carry_the_names_ngspice_gives_its_options_in_lowercase ... ok
test compiler::the_divider_puts_mid_at_7_5_volts_and_ngspice_prints_the_same ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 398 filtered out; finished in 0.18s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-target-spice/debug/build/piperine/78627a02f3923d63/out/book-78627a02f3923d63)
```
