# generics proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 368 pass, 8 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run srcgen / test generic_functions_run_with_explicit_and_inferred_arguments ... ok` | pass |
| C1 | `run srcgen / test generics::a_function_bounded_by_a_derivable_trait_or_repr_runs_per_instance ... ok` | pass |
| C1 | `run srcgen / test a_hand_written_repr_runs_through_a_repr_bound ... ok` | pass |
| C1 | `run elabgen / test encode_and_decode_of_every_layout_lower_through_the_level_cast ... ok` | pass |
| C2 | `run srcgen / test a_capturing_closure_a_plain_closure_and_a_function_name_pass_for_an_fn_bound ... ok` | pass |
| C3 | `run typesgen / test an_uninferred_generic_argument_is_e0181_naming_the_parameter ... ok` | pass |
| C4 | `run elabgen / test a_false_where_is_e0127_naming_the_instantiation ... ok` | pass |
| C5 | `run elabgen / test one_ir_function_per_distinct_instantiation_named_by_its_arguments ... ok` | pass |
| C5 | `run irgen / test a_function_instance_is_built_checked_and_printed ... ok` | pass |
| C6 | `run elabgen / test the_pom_keeps_the_generic_function_as_written ... ok` | pass |
| C7 | `run srcgen / test methods_associated_functions_and_constants_run_with_rusts_meaning ... ok` | pass |
| C8 | `run typestraits / test an_impl_on_a_module_is_e0130 ... ok` | **no test ran** |
| C9 | `run typestraits / test a_method_named_like_a_carrier_method_is_e0131 ... ok` | pass |
| C10 | `run srcgen / test trait_methods_dispatch_statically_to_their_impl_default_or_blanket ... ok` | pass |
| C11 | `run srcgen / test trait_methods_dispatch_statically_to_their_impl_default_or_blanket ... ok` | pass |
| C12 | `run typestraits / test a_blanket_impl_applies_to_every_type_its_bound_admits ... ok` | pass |
| C12 | `run srcgen / test trait_methods_dispatch_statically_to_their_impl_default_or_blanket ... ok` | pass |
| C13 | `run typestraits / test a_trait_impl_missing_an_item_is_e0187_naming_trait_and_type ... ok` | pass |
| C13 | `run typestraits / test overlapping_impls_are_e0187 ... ok` | pass |
| C14 | `run typestraits / test impl_trait_for_a_bundle_is_e0134 ... ok` | pass |
| C14 | `run typestraits / test impl_trait_for_a_nature_is_accepted ... ok` | pass |
| C15 | `run srcgen / test a_hand_written_repr_carries_its_own_layout ... ok` | pass |
| C15 | `run plancomp / test a_hand_written_repr_is_one_leaf_of_its_width ... ok` | pass |
| C15 | `run irgen / test a_type_instance_and_a_hand_written_repr_are_built_checked_and_printed ... ok` | pass |
| C16 | `run srcgen / test a_decode_returning_none_is_returned_to_the_caller ... ok` | pass |
| C17 | `run srcgen / test generic_structs_and_enums_instantiate_per_argument_list ... ok` | pass |
| C18 | `run srcgen / test a_generic_repr_instance_is_laid_out_per_section_2 ... ok` | pass |
| C18 | `run typesgen / test a_generic_repr_type_over_an_argument_without_repr_is_e0110 ... ok` | pass |
| C19 | `run typesgen / test a_generic_body_is_checked_once_at_its_definition ... ok` | pass |
| C20 | `run typesgen / test a_member_no_bound_gives_is_refused_at_the_definition ... ok` | pass |
| C21 | `run elabgen / test instantiation_errors_name_the_item_and_its_arguments ... ok` | pass |
| C22 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C23 | `run typesmodel / test every_item_kind_of_every_crate_is_checked_unreached ... ok` | pass |
| C23 | `run apiproject / test a_dependency_crate_is_type_checked ... ok` | pass |
| C24 | `run apiproject / test a_library_package_with_no_run_is_type_checked ... ok` | pass |
| C24 | `run typesmodel / test an_unreached_item_has_the_code_it_has_when_reached ... ok` | pass |
| C24 | `run clicommands / test check_reports_one_error_per_unreached_item_kind ... ok` | pass |
| C25 | `run typesmodel / test an_unreached_function_with_an_error_fails_the_model_check ... ok` | pass |
| C26 | `run typesmodel / test an_unplaced_module_calling_ddt_from_a_function_is_e0350 ... ok` | pass |
| C27 | `run parityproject / test the_source_runner_checks_the_whole_model ... ok` | pass |
| C27 | `run apisession / test a_run_fails_on_an_unreached_error_with_the_check_diagnostic ... ok` | pass |
| C27 | `run clicommands / test build_and_run_fail_with_the_check_diagnostic ... ok` | pass |
| C28 | `run srchandles / test impl_thermal_celsius_reads_temp_minus_273_15 ... ok` | pass |
| C29 | `run typeshandles / test a_carrier_method_call_follows_the_lookup_order ... ok` | pass |
| C30 | `run typestraits / test a_non_function_item_in_an_impl_on_a_nature_is_e0132 ... ok` | pass |
| C31 | `run srchandles / test a_handle_is_read_probed_passed_on_and_has_carrier_methods ... ok` | pass |
| C32 | `run typeshandles / test a_handle_returned_stored_or_written_is_e0133 ... ok` | pass |
| C32 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C33 | `run srchandles / test a_discrete_handle_reads_the_value_with_its_flags ... ok` | pass |
| C34 | `run srchandles / test a_nature_generic_handle_function_instantiates_per_nature ... ok` | pass |
| C35 | `run srchandles / test a_probing_function_runs_from_analog_and_a_reaction ... ok` | pass |
| C35 | `run typeshandles / test solve_reading_functions_are_accepted_where_the_table_allows ... ok` | pass |
| C36 | `run typeshandles / test a_solve_reading_call_in_a_const_context_is_e0122 ... ok` | pass |
| C36 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C37 | `run typeshandles / test a_probe_of_a_handle_in_a_function_is_not_e0450 ... ok` | pass |
| C38 | `run interp / test each_generics_form_is_refused_by_name ... ok` | pass |
| C38 | `run elabhandles / test a_handle_call_lowers_to_its_written_out_body ... ok` | pass |
| C39 | `run typesgen / test phase_c_d_and_e_forms_stay_p0001_by_name ... ok` | **no test ran** |
| C40 | `run twins / test every_twin_prints_the_bytes_it_printed_before_the_move ... ok` | pass |
| C41 | `cargo build -p piperine-ir -p piperine-interpreter -p piperine-plan -p piperine-transpile -p piperine-language` | pass |
| C42 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C42 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C43 | `run galleries / test the_fences_generics_lifted_are_checked ... ok` | pass |
| C44 | `run elabgen / test equal_arguments_make_one_instance ... ok` | pass |
| C45 | `run srcgen / test a_const_generic_of_zero_runs_its_loops_zero_times ... ok` | pass |
| C46 | `run elabgen / test an_endless_instantiation_chain_is_e0341 ... ok` | pass |
| C47 | `run elabgen / test the_elaborator_reads_types_only_through_the_substitution ... ok` | pass |
| C48 | `run tgen / test instance_names_compile_and_nested_arguments_spell_apart ... ok` | pass |
| C49 | `run typesgen / test a_call_of_a_generic_extern_intrinsic_types_through_the_generic_path ... ok` | **no test ran** |
| C50 | `run elabgen / test generics::a_pattern_call_lowers_in_any_position ... ok` | pass |
| C50 | `run elabgen / test generics::a_logic_call_in_a_function_tail_lowers ... ok` | pass |
| C51 | `run elabgen / test encode_and_decode_of_every_layout_lower_through_the_level_cast ... ok` | pass |
| C51 | `run srcgen / test encode_and_decode_run_at_every_layout ... ok` | pass |
| C52 | `run typestraits / test a_hand_written_repr_on_a_generic_type_is_typed_per_argument ... ok` | pass |
| C52 | `run srcgen / test a_generic_hand_written_repr_is_carried_with_its_layout ... ok` | pass |
| C53 | `run srcgen / test a_carrier_of_a_hand_written_type_starts_at_its_default_levels ... ok` | pass |
| C54 | `run typesmods / test generic_module_arguments_are_explicit_or_inferred ... ok` | pass |
| C54 | `run srcmods / test generic_modules_run_with_explicit_and_inferred_arguments ... ok` | pass |
| C55 | `run typesmods / test a_behavior_block_binds_its_modules_generic_names ... ok` | pass |
| C56 | `run typesmods / test behavior_names_that_differ_are_e0403_naming_both_lists ... ok` | pass |
| C57 | `run elabmods / test a_false_module_where_is_e0304_naming_the_instance ... ok` | pass |
| C57 | `run bookmodules / test e0304_a_generic_ladder_of_zero_sections ... ok` | pass |
| C58 | `run typesmods / test const_expressions_in_written_types_are_accepted_everywhere ... ok` | pass |
| C59 | `run elabgen / test a_const_fn_and_a_generic_repeat_fold_in_a_const_context ... ok` | pass |
| C60 | `run elabmods / test one_body_per_distinct_module_instance_and_the_pom_as_written ... ok` | pass |
| C61 | `run irgen / test a_body_instance_is_built_checked_and_printed ... ok` | pass |
| C61 | `run tgen / test module_instance_names_compile_and_list_in_the_library ... ok` | pass |
| C62 | `run srcmods / test short_merges_two_nodes_of_each_nature ... ok` | pass |
| C63 | `run typesmods / test two_natures_for_one_nature_parameter_are_e0180_naming_both ... ok` | pass |
| C63 | `run srcmods / test short_over_two_natures_is_refused_naming_both ... ok` | pass |
| C64 | `run typesgenr / test generated_items_are_typed_as_arrays_by_ordinal ... ok` | pass |
| C64 | `run srcgenr / test generated_instances_run_and_read_by_ordinal ... ok` | pass |
| C65 | `run elabgenr / test generation_for_makes_arrays_and_if_keeps_the_taken_arm ... ok` | pass |
| C65 | `run srcgenr / test a_generation_if_places_the_taken_arm ... ok` | pass |
| C66 | `run typesgenr / test a_generation_range_that_is_not_const_is_e0340 ... ok` | pass |
| C66 | `run bookmodules / test e0340_a_generation_range_read_from_a_signal ... ok` | pass |
| C67 | `run elabgenr / test an_untaken_arm_or_an_index_outside_is_e0342 ... ok` | pass |
| C68 | `run typesgenr / test a_param_inside_generation_is_e0322 ... ok` | pass |
| C69 | `run elabgenr / test a_recursion_by_generation_unrolls ... ok` | pass |
| C70 | `run srcgenr / test the_generic_ladder_equals_the_ladder_written_out ... ok` | pass |
| C70 | `run bookmodules / test the_ladder_runs_for_an_operating_point_and_a_sweep ... ok` | pass |
| C71 | `run elabgenr / test a_generation_recursion_that_does_not_end_is_e0341 ... ok` | pass |
| C72 | `run typesgenr / test generation_in_a_digital_block_is_typed_per_iteration ... ok` | pass |
| C72 | `run srcgenr / test a_generated_bank_reacts_per_element ... ok` | pass |
| C72 | `run srcgenr / test generation_in_a_digital_block_runs_from_every_entry ... ok` | pass |
| C73 | `run elabgenr / test generated_reactions_are_one_per_iteration_in_source_order ... ok` | pass |
| C73 | `run bookmodules / test the_half_reactions_report_each_stage_in_time_order ... ok` | pass |
| C74 | `run elabmods / test a_param_read_by_a_generic_argument_or_a_length_is_structural ... ok` | pass |
| C75 | `run apisession / test a_structural_param_overrides_before_the_run_and_is_refused_during_it ... ok` | pass |
| C76 | `run typesmods / test a_generic_module_body_is_checked_once_at_its_definition ... ok` | pass |
| C76 | `run typesmodel / test an_unreached_generic_module_with_an_error_fails_the_model_check ... ok` | pass |
| C77 | `run interp / test each_generics_form_is_refused_by_name ... ok` | pass |
| C78 | `run typesgen / test generics::a_form_a_later_phase_delivers_stays_p0001_by_name ... ok` | pass |
| C81 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C81 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C81 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C81 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C82 | `run bookdigital / test the_flip_flop_runs_for_a_type_with_a_default ... ok` | pass |
| C82 | `run bookcheatsheet_cheat_sheet / test cheat_sheet::the_module_card_runs_for_its_const_generic_without_its_valu` | pass |
| C82 | `run bookcheatsheet_cheat_sheet / test cheat_sheet::the_module_card_runs_with_its_value_input_and_its_out_carri` | pass |
| C82 | `run bookcheatsheet_cheat_sheet / test cheat_sheet::the_body_items_card_runs_with_its_generation ... ok` | pass |
| C82 | `run bookcorestd / test the_register_with_a_setup_check_runs ... ok` | pass |
| C82 | `run bookmodules / test the_lowpass_module_runs_over_the_generic_integrator ... ok` | pass |
| C82 | `run bookmodules / test the_pi_controller_runs_with_its_generic_idt ... ok` | pass |
| C82 | `run galleries / test galleries::the_generic_module_fences_are_checked ... ok` | pass |
| C82 | `run bookinventory / test refused_rows_and_gaps_section_11_agree ... ok` | pass |
| C83 | `run elabmods / test a_chain_of_growing_module_arguments_is_e0341 ... ok` | pass |
| C84 | `run srcmods / test a_nature_parameter_takes_its_default ... ok` | pass |
| C84 | `run srcmods / test a_const_generic_of_zero_makes_an_empty_module ... ok` | pass |
| C85 | `run elabgenr / test an_empty_generation_range_makes_an_empty_array ... ok` | pass |
| C86 | `run srcgen / test cast_and_same_from_source_agree_with_the_removed_lowering ... ok` | pass |
| C86 | `run srcgen / test a_cast_to_a_tuple_holding_an_enum_runs ... ok` | pass |
| C86 | `run typesgen / test no_intrinsic_stands_for_cast_or_same ... ok` | pass |
| C86 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C120 | `run bookcorestd / test a_carrier_port_left_out_is_e0312_as_the_old_register_listing_was ... ok` | pass |
| C120 | `run bookcheatsheet_cheat_sheet / test cheat_sheet::an_array_of_bits_with_no_initial_value_is_e0187 ... ok` | pass |
| C120 | `run booknatures / test natures::the_slice_listing_bounds_time_by_default_as_gallery_example_6_does ... ok` | pass |
| C120 | `run typescarrarr / test an_array_of_carriers_without_a_default_is_judged_per_element ... ok` | pass |
| C120 | `run typescarrarr / test an_initial_value_is_the_value_of_the_elements_no_undelayed_definition_names ... ok` | pass |
| C120 | `run typescarrarr / test a_refused_whole_array_definition_is_the_driver_and_raises_no_e0187 ... ok` | pass |
| C120 | `run paritycarrarr / test an_element_given_to_an_out_port_is_driven_by_the_child ... ok` | pass |
| C121 | `run typesmodules / test a_trailing_option_value_input_passed_by_name_binds_it ... ok` | pass |
| C121 | `run typesmodules / test a_named_connection_that_is_no_trailing_option_input_is_e0140 ... ok` | pass |
| C121 | `run elabresults / test a_value_input_passed_by_name_reads_its_argument ... ok` | pass |
| C122 | `run srcgenr / test generation_in_a_digital_block_runs_from_every_entry ... ok` | pass |
| C123 | `run typesmods / test a_generic_placement_feeds_back_through_its_unknown ... ok` | pass |
| C124 | `run typesmods / test a_param_of_a_type_parameter_is_typed_under_its_bounds ... ok` | pass |
| C125 | `run bookdigital / test e0187_the_flip_flop_at_u8_has_no_default ... ok` | pass |
| C125 | `run typesmods / test a_carrier_handed_to_a_generic_out_port_needs_no_initial_value ... ok` | pass |
| C126 | `run typesmods / test an_underscore_generic_argument_is_inferred ... ok` | pass |
| C127 | `run bookmodules / test the_memory_bank_is_refused_for_its_template_and_bundle ... ok` | **no test ran** |
| C127 | `run bookcheatsheet / test the_template_card_is_refused_for_its_template_and_bundle ... ok` | **no test ran** |
| C127 | `run booknatures / test a_bundle_is_refused_where_the_solver_reaches_it ... ok` | **no test ran** |
| C127 | `run bookgenerics / test a_form_not_run_yet_is_stopped_before_the_run_with_p0001_naming_it ... ok` | pass |
| C127 | `run bookwelcome / test the_status_paragraph_lists_what_is_still_refused_and_one_item_runs ... ok` | pass |
| C127 | `run clibook / test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok` | pass |
| C128 | `run elabcarrarr / test a_generic_length_array_is_judged_per_element_at_each_instance ... ok` | pass |
| C128 | `run elabcarrarr / test a_param_length_array_is_judged_per_element_at_each_variant ... ok` | pass |
| C128 | `run elabcarrarr / test a_generation_index_names_the_elements_it_reaches ... ok` | pass |
| C129 | `run typescarrarr / test an_initial_value_is_the_value_of_the_elements_no_out_port_holds_and_e0223_once_all_are` | pass |
| C129 | `run elabcarrarr / test an_initial_value_over_elements_no_out_port_holds_is_clean_and_over_every_element_is_e02` | pass |
| C129 | `run paritycarrarr / test an_element_given_to_an_out_port_is_driven_by_the_child ... ok` | pass |
| C130 | `run elabcarrarr / test an_initial_value_beside_definitions_of_every_element_is_e0338_at_the_instance_that_fold` | pass |
| C131 | `run elabgenr / test a_carrier_declared_in_a_generation_for_is_an_array_of_one_element_per_iteration ... ok` | pass |
| C131 | `run elabgenr / test a_definition_in_generation_is_one_drive_per_iteration_its_arm_takes ... ok` | pass |
| C131 | `run elabgenr / test a_hoisted_placement_in_generation_is_one_frame_per_iteration_and_its_let_an_array ... ok` | pass |
| C131 | `run elabgenr / test a_let_in_generation_read_outside_its_loops_is_the_array_of_its_values ... ok` | pass |
| C131 | `run elabgenr / test generation::an_item_only_some_iterations_elaborate_is_refused_by_name ... ok` | pass |
| C131 | `run elabgenr / test generation::generation_in_a_hoisted_module_unrolls_under_its_frame ... ok` | pass |
| C131 | `run elabcarrarr / test a_generation_index_names_the_elements_it_reaches ... ok` | pass |
| C131 | `run srcgenr / test carriers_definitions_and_hoisted_placements_in_generation_run ... ok` | pass |
| C131 | `run srcgenr / test a_hoisted_placement_with_contributions_runs_once_per_iteration ... ok` | pass |
| C132 | `run elabcarrarr / test a_nested_array_with_a_generic_inner_length_judges_shared_elements_per_instance ... ok` | pass |
| C132 | `run elabcarrarr / test drives_written_in_generation_are_judged_where_generation_is_unrolled ... ok` | pass |
| C133 | `run paritycarrarr / test a_definition_reading_an_element_a_definition_drives_follows_it ... ok` | pass |
| C133 | `run paritycarrarr / test whole_array_run_time_element_and_reaction_readers_follow_the_elements ... ok` | pass |
| C133 | `run paritycarrarr / test an_analog_block_reads_an_element_of_an_array_of_carriers ... ok` | pass |
| C133 | `run dag / test definitions_of_different_elements_of_one_array_net_chain_without_a_cycle ... ok` | pass |
| C134 | `run elabgenr / test a_member_of_a_generated_instance_is_read_by_its_iteration_or_its_ordinal ... ok` | pass |
| C134 | `run srcgenr / test carriers_definitions_and_hoisted_placements_in_generation_run ... ok` | pass |
| C136 | `run apicarrarr / test an_analog_read_of_an_element_lists_no_internal_net ... ok` | pass |
| C137 | `run elabcarrarr / test a_run_time_element_read_in_a_definition_is_one_read_of_the_array ... ok` | pass |
| C137 | `run paritycarrarr / test a_ram_read_port_of_65536_elements_builds_and_follows_its_address_and_its_element ... ` | pass |
| C137 | `run paritycarrarr / test whole_array_run_time_element_and_reaction_readers_follow_the_elements ... ok` | pass |
| C138 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C139 | `run bookcompiler / test a_compiler_code_says_what_the_chapter_says ... ok` | pass |
| C140 | `run apicarrarr / test an_internal_net_is_no_name_a_probe_can_print ... ok` | pass |
| C141 | `run elabcarrarr / test a_loop_of_definitions_through_elements_is_e0339_naming_the_elements ... ok` | pass |
| C87 | `run typestempl / test a_template_is_a_value_of_its_modules_type ... ok` | pass |
| C87 | `run elabtempl / test templates::templates_fold_from_constants_functions_and_two_levels_of_params ... ok` | pass |
| C87 | `run elabtempl / test a_template_of_a_generic_module_names_its_arguments ... ok` | pass |
| C87 | `run elabtempl / test two_templates_of_one_generic_module_with_different_arguments_are_two_values ... ok` | pass |
| C87 | `run elabtempl / test a_template_of_a_generic_module_obeys_its_where_and_names_its_missing_arguments ... ok` | pass |
| C88 | `run typestempl / test a_template_leaving_a_required_param_is_e0319 ... ok` | pass |
| C88 | `run typestempl / test a_template_leaves_an_option_param_out_as_a_placement_does ... ok` | pass |
| C88 | `run elabtempl / test a_template_that_leaves_an_option_param_out_places_none ... ok` | pass |
| C88 | `run srctempl / test a_const_template_leaves_an_option_param_out ... ok` | pass |
| C89 | `run typestempl / test a_template_that_is_not_const_is_e0362 ... ok` | pass |
| C90 | `run typestempl / test a_template_is_never_carried_e0112 ... ok` | pass |
| C91 | `run typestempl / test a_placement_through_a_template_or_a_function_types_as_its_module ... ok` | pass |
| C91 | `run elabtempl / test a_template_placement_is_identical_to_the_written_placement ... ok` | pass |
| C91 | `run bookmodules / test a_function_that_returns_a_template_places_its_result ... ok` | pass |
| C91 | `run srctempl / test a_template_a_body_let_holds_places_its_module ... ok` | pass |
| C92 | `run typestempl / test a_param_block_on_a_template_placement_is_e0361 ... ok` | pass |
| C93 | `run elabtempl / test a_binning_function_places_the_module_it_chooses ... ok` | pass |
| C93 | `run srctempl / test binning_places_the_chosen_model ... ok` | pass |
| C94 | `run typestempl / test templates::a_module_whose_ports_match_fits_fn_parameter_names_not_counting ... ok` | pass |
| C94 | `run srctempl / test a_memory_bank_places_its_cell_template ... ok` | pass |
| C94 | `run typestempl / test a_fn_bounded_parameter_is_inferred_from_its_template_param ... ok` | pass |
| C95 | `run typestempl / test a_module_whose_ports_differ_is_e0360_naming_the_first ... ok` | pass |
| C96 | `run elabtempl / test templates::instance_name_through_a_template_param_reads_the_concrete_module ... ok` | pass |
| C96 | `run elabtempl / test a_missing_item_through_a_template_param_is_e0343 ... ok` | pass |
| C96 | `run elabtempl / test templates::instance_name_in_the_module_that_places_the_template_reads_the_concrete_module` | pass |
| C96 | `run elabtempl / test a_non_node_item_through_a_template_reads_the_concrete_module ... ok` | pass |
| C96 | `run elabtempl / test a_non_node_item_through_a_template_of_another_type_is_e0180_at_elaboration ... ok` | pass |
| C96 | `run elabtempl / test a_generated_cells_param_reads_the_iteration_its_indexes_name ... ok` | pass |
| C96 | `run typestempl / test a_non_node_item_through_a_template_takes_the_type_its_context_wants ... ok` | pass |
| C96 | `run typestempl / test a_cast_of_a_template_item_is_e0181 ... ok` | pass |
| C96 | `run elabtempl / test a_cast_of_a_template_item_is_e0181_not_a_node_conversion ... ok` | pass |
| C96 | `run typestempl / test an_unread_let_of_a_template_item_is_e0181 ... ok` | pass |
| C96 | `run elabtempl / test an_unread_let_of_a_template_item_is_e0181_not_an_elaboration_refusal ... ok` | pass |
| C96 | `run srctempl / test the_items_of_a_template_placed_child_read_as_values ... ok` | pass |
| C96 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C96 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C96 | `run elabtempl / test an_out_of_range_generated_cell_names_its_element_and_the_length_of_its_own_loop ... ok` | pass |
| C97 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C97 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C97 | `run typestraits / test an_impl_on_a_module_type_is_accepted ... ok` | pass |
| C97 | `run typestraits / test a_module_impl_function_that_reads_the_solve_is_e0122 ... ok` | pass |
| C97 | `run elabtempl / test a_module_impl_function_runs_on_a_template_at_elaboration ... ok` | pass |
| C97 | `run elabtempl / test the_trait_of_a_combined_bound_dispatches_to_the_template_modules_impl ... ok` | pass |
| C97 | `run srctempl / test the_swappable_mosfet_runs_each_model ... ok` | pass |
| C98 | `run elabimplicit / test the_temperature_call_lowers_to_the_run_read_and_nothing_is_scaled ... ok` | pass |
| C98 | `run srcimplicit / test nothing_set_reads_none ... ok` | pass |
| C99 | `run typesimplicit / test implicit::multiplicity_is_a_standard_library_function_over_simparam ... ok` | pass |
| C99 | `run elabimplicit / test multiplicity_lowers_to_the_session_parameter ... ok` | pass |
| C99 | `run elabimplicit / test a_function_that_reaches_the_session_parameter_at_any_depth_reads_it_in_the_body ... ok` | pass |
| C100 | `run srcimplicit / test an_instance_param_combined_with_the_run_multiplicity_is_four_in_parallel ... ok` | pass |
| C100 | `run srcimplicit / test multiplicity_in_a_param_default_is_e0321 ... ok` | pass |
| C101 | `run typesimplicit / test temperature_is_an_option_of_the_run ... ok` | pass |
| C101 | `run srcimplicit / test a_model_chooses_how_to_use_its_temperature ... ok` | pass |
| C101 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C101 | `run bookanalog / test the_temperature_listings_run_with_the_ambient_fallback ... ok` | pass |
| C102 | `run typesimplicit / test implicit::multiplicity_and_dtemp_are_ordinary_names ... ok` | pass |
| C102 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C102 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C103 | `run srcimplicit / test the_run_settings_hold_for_the_whole_run ... ok` | pass |
| C104 | `run bookmodules / test the_multiplicity_listing_runs_as_four_in_parallel ... ok` | pass |
| C105 | `run interp / test each_generics_form_is_refused_by_name ... ok` | pass |
| C105 | `run irgen / test run_setting_reads_are_built_checked_and_printed ... ok` | pass |
| C105 | `run tgen / test a_device_reads_whether_the_run_set_its_temperature ... ok` | pass |
| C106 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C107 | `run bookmodules / test the_swappable_mosfet_listing_runs ... ok` | pass |
| C107 | `run bookmodules / test the_memory_bank_is_refused_only_for_its_bundle ... ok` | **no test ran** |
| C107 | `run bookcheatsheet / test the_template_card_is_refused_only_for_its_bundle ... ok` | **no test ran** |
| C107 | `run bookinventory / test refused_rows_and_gaps_section_11_agree ... ok` | pass |
| C110 | `run typestempl / test a_param_default_reads_earlier_params_and_a_template_params_trait ... ok` | pass |
| C110 | `run elabparams / test a_default_that_reads_earlier_params_is_folded_per_instance ... ok` | pass |
| C110 | `run elabparams / test a_default_that_reads_itself_or_a_later_param_is_e0321 ... ok` | pass |
| C110 | `run elabtempl / test a_param_default_dispatches_the_trait_of_a_template_param ... ok` | pass |
| C110 | `run srctempl / test a_param_default_reads_the_params_before_it ... ok` | pass |
| C110 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C110 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C111 | `run typestempl / test the_type_of_a_generic_template_carries_its_arguments ... ok` | pass |
| C111 | `run typestempl / test a_placement_through_a_template_of_a_nature_generic_module_checks_its_ports ... ok` | pass |
| C111 | `run elabtempl / test a_placement_through_a_template_of_a_nature_generic_module_places_its_instance ... ok` | pass |
| C111 | `run srctempl / test a_template_of_a_nature_generic_module_runs_through_its_type ... ok` | pass |
| C111 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C112 | `run typestempl / test gnd_connects_through_a_callable_bound_as_at_a_placement ... ok` | pass |
| C112 | `run elabtempl / test gnd_at_a_placement_through_a_callable_bound_is_ground ... ok` | pass |
| C112 | `run srctempl / test gnd_connects_through_a_callable_bound ... ok` | pass |
| C113 | `run typeshandles / test a_let_bound_to_a_node_keeps_its_nature_for_a_probe ... ok` | pass |
| C113 | `run elabhandles / test a_let_bound_to_a_node_probes_the_node ... ok` | pass |
| C113 | `run srctempl / test a_let_bound_to_a_node_probes_the_node ... ok` | pass |
| C114 | `run typeshandles / test a_let_bound_to_a_node_is_a_contribution_target ... ok` | pass |
| C114 | `run elabhandles / test a_contribution_through_a_let_bound_to_a_node_is_the_nodes ... ok` | pass |
| C114 | `run srctempl / test a_let_bound_to_a_node_is_a_contribution_target ... ok` | pass |
| C115 | `run typeshandles / test an_access_a_let_bound_nodes_nature_lacks_is_refused_as_for_the_node ... ok` | pass |
| C115 | `run elabhandles / test an_access_a_let_bound_nodes_nature_lacks_is_e0206 ... ok` | pass |
| C116 | `run typeshandles / test parentheses_around_a_node_argument_name_the_node ... ok` | pass |
| C116 | `run elabhandles / test parentheses_around_a_node_argument_lower_to_the_node ... ok` | pass |
| C117 | `run typeshandles / test a_node_chosen_by_the_run_is_e0133 ... ok` | pass |
| C117 | `run typeshandles / test a_node_chosen_at_elaboration_is_typed_as_the_node ... ok` | pass |
| C117 | `run typeshandles / test a_node_chosen_at_a_node_argument_is_e0133_alone ... ok` | pass |
| C117 | `run elabhandles / test a_node_chosen_at_run_time_is_e0133_not_an_elaboration_refusal ... ok` | pass |
| C117 | `run elabhandles / test a_node_chosen_at_a_probe_or_a_target_is_e0133_alone ... ok` | pass |
| C117 | `run elabhandles / test a_node_chosen_at_elaboration_folds_to_the_node ... ok` | pass |
| C117 | `run elabhandles / test a_node_chosen_at_elaboration_connects_through_a_template ... ok` | pass |
| C117 | `run elabhandles / test a_node_chosen_through_a_function_that_reads_the_run_is_e0133 ... ok` | pass |
| C117 | `run elabhandles / test a_node_chosen_through_lets_and_arm_statements_folds_to_the_node ... ok` | pass |
| C117 | `run srctempl / test a_param_picks_the_node_a_module_probes_and_drives ... ok` | pass |
| C117 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C118 | `run typeshandles / test a_node_of_a_child_is_a_connection ... ok` | pass |
| C118 | `run elabhandles / test a_node_of_a_child_connects_to_another_placement ... ok` | pass |
| C118 | `run srctempl / test a_childs_node_connects_to_another_placement ... ok` | pass |
| C119 | `run typeshandles / test a_module_body_is_typed_in_any_order ... ok` | pass |
| C119 | `run elabhandles / test a_body_written_in_reverse_order_elaborates_as_written_forward ... ok` | pass |
| C119 | `run srctempl / test a_body_written_in_reverse_order_runs_as_forward ... ok` | pass |
| C156 | `run typeshandles / test a_cycle_of_node_connections_is_hardware ... ok` | pass |
| C156 | `run elabhandles / test a_placement_binds_the_node_of_a_child_written_after_it ... ok` | pass |
| C156 | `run elabhandles / test a_cycle_of_node_connections_binds_each_port_to_the_node_it_names ... ok` | pass |
| C156 | `run srctempl / test a_placement_connects_to_the_node_of_a_child_written_after_it ... ok` | pass |
| C156 | `run srctempl / test a_cycle_of_node_connections_runs_as_hardware ... ok` | pass |
| C156 | `run srctempl / test a_cycle_through_values_is_refused ... ok` | pass |
| C157 | `run typeshandles / test a_let_assigned_only_values_of_elaboration_chooses_a_node ... ok` | pass |
| C157 | `run elabhandles / test a_let_assigned_only_values_of_elaboration_folds_to_the_node_it_holds_there ... ok` | pass |
| C157 | `run srctempl / test a_let_assigned_from_params_picks_the_node ... ok` | pass |
| C158 | `run typeshandles / test a_cycle_of_node_connections_through_any_depth_of_reach_is_hardware ... ok` | pass |
| C158 | `run elabhandles / test a_cycle_of_node_connections_through_any_depth_of_reach_binds_each_port ... ok` | pass |
| C158 | `run srctempl / test a_cycle_of_node_connections_two_levels_deep_runs_as_hardware ... ok` | pass |
| C158 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C159 | `run elabhandles / test a_choice_whose_condition_assigns_folds_and_ends ... ok` | pass |
| C159 | `run srctempl / test a_condition_that_assigns_its_let_picks_the_node_and_ends ... ok` | pass |
| C160 | `run typeshandles / test every_site_reads_a_body_let_written_later_as_one_written_before ... ok` | pass |
| C160 | `run elabtempl / test every_callee_form_elaborates_to_what_it_names ... ok` | pass |
| C160 | `run srctempl / test every_callee_form_runs_what_it_names ... ok` | pass |
| C161 | `run typestempl / test every_callee_form_the_grammar_admits_is_called_by_its_value ... ok` | pass |
| C161 | `run elabtempl / test every_callee_form_elaborates_to_what_it_names ... ok` | pass |
| C161 | `run srctempl / test every_callee_form_runs_what_it_names ... ok` | pass |
| C161 | `run tcontrol / test a_function_value_returned_by_a_function_compiles_and_runs ... ok` | pass |
| C162 | `run typestempl / test a_bare_module_name_used_as_a_value_is_its_template_with_every_default ... ok` | pass |
| C162 | `run elabtempl / test a_bare_module_name_used_as_a_value_places_its_template_with_every_default ... ok` | pass |
| C162 | `run srctempl / test a_bare_module_name_places_its_template_with_every_default ... ok` | pass |
| C162 | `run typesgen / test generics::a_form_a_later_phase_delivers_stays_p0001_by_name ... ok` | pass |
| C163 | `run typestempl / test a_choice_of_two_modules_is_one_e0180_and_its_call_adds_none ... ok` | pass |
| C164 | `run typestempl / test a_template_param_value_may_read_the_placing_modules_params ... ok` | pass |
| C164 | `run elabtempl / test a_template_param_value_over_the_placing_modules_params_folds_per_instance ... ok` | pass |
| C164 | `run srctempl / test a_template_param_value_over_the_parents_params_places_per_instance ... ok` | pass |
| C142 | `run stdlibrary / test each_generics_group_item_resolves_to_its_std_declaration ... ok` | pass |
| C142 | `run stdlibrary / test no_generics_group_item_is_refused_because_generic ... ok` | pass |
| C143 | `run stdlibrary / test a_blocked_item_is_refused_naming_its_form ... ok` | pass |
| C144 | `run typesmodel / test the_standard_library_is_checked_whole_with_no_instantiation ... ok` | pass |
| C145 | `run srcstd_standard_library_generic / test standard_library_generic::since_reads_the_time_from_the_last_change` | pass |
| C145 | `run srcstd_standard_library_generic / test standard_library_generic::min_pulse_fails_exactly_for_a_narrow_puls` | pass |
| C145 | `run srcstd_standard_library_generic / test standard_library_generic::setup_hold_and_stable_fail_exactly_on_the` | pass |
| C145 | `run srcstd_standard_library_generic / test standard_library_generic::inertial_delays_and_swallows_short_pulses` | pass |
| C145 | `run srcstd_standard_library_generic / test standard_library_generic::short_makes_one_node_against_section_elev` | pass |
| C146 | `run srcstd_standard_library_generic / test standard_library_generic::idt_and_idtmod_integrate_against_section_` | pass |
| C146 | `run srcstd_standard_library_generic / test standard_library_generic::the_laplace_family_gives_the_closed_form_` | pass |
| C146 | `run srcstd_standard_library_generic / test standard_library_generic::an_improper_or_unpaired_laplace_is_refuse` | pass |
| C146 | `run srcstd_standard_library_generic / test standard_library_generic::the_zi_family_follows_its_difference_equa` | pass |
| C146 | `run srcstd_standard_library_generic / test standard_library_generic::noise_table_gives_the_interpolated_psd ..` | pass |
| C147 | `run srcstd_standard_library_generic / test standard_library_generic::the_water_model_boils_and_vaporizes ... o` | pass |
| C148 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C148 | `run suite / test repository_records::the_generics_checks_file_holds_every_phase ... ok` | pass |
| C148 | `run suite / test repository_records::the_generics_check_ids_are_unique_across_its_phases ... ok` | pass |
| C135 | `run elabgenr / test generation_in_a_hoisted_module_unrolls_under_its_frame ... ok` | pass |
| C135 | `run srcgenr / test a_hoisted_module_with_generation_runs ... ok` | pass |
| C149 | `run galleries / test the_fences_of_the_generic_library_are_checked ... ok` | pass |
| C149 | `run bookinventory / test refused_rows_and_gaps_section_11_agree ... ok` | pass |
| C152 | `run typesresults / test a_composite_param_of_a_module_with_a_result_checks_at_its_placement ... ok` | pass |
| C152 | `run elabresults / test a_composite_param_of_a_hoisted_placement_is_bound_to_its_constant ... ok` | pass |
| C152 | `run elabresults / test an_option_param_of_a_hoisted_placement_is_bound_to_its_constant ... ok` | pass |
| C152 | `run elabtemplates / test a_template_carrying_composite_params_places_with_and_without_a_result ... ok` | pass |
| C152 | `run elabtemplates / test two_templates_with_equal_composite_params_are_one_value ... ok` | pass |
| C152 | `run srcgenr / test a_template_carrying_composite_params_runs_through_a_placement ... ok` | pass |
| C153 | `run elabtemplates / test an_array_of_templates_places_the_element_at_an_index ... ok` | pass |
| C153 | `run elabtemplates / test an_array_of_templates_of_a_module_with_a_result_gives_each_read_its_elements_params .` | pass |
| C153 | `run typestempl / test an_array_of_templates_of_one_module_checks_and_places_its_element ... ok` | pass |
| C153 | `run srcgenr / test a_template_array_element_placed_in_generation_runs ... ok` | pass |
| C153 | `run elabtemplates / test equal_arrays_of_templates_share_one_body_keyed_by_value ... ok` | pass |
| C153 | `run elabresults / test a_module_with_a_result_placed_through_a_callable_bound_param_takes_the_templates_params` | pass |
| C153 | `run srcgenr / test a_module_with_a_result_through_a_callable_bound_param_runs ... ok` | pass |
| C153 | `run elabtemplates / test a_template_param_of_a_module_with_a_result_places_the_templates_params ... ok` | pass |
| C153 | `run elabtemplates / test an_array_of_templates_written_as_a_repeat_is_that_many_equal_templates ... ok` | pass |
| C153 | `run elabresults / test a_callable_bound_param_of_a_hoisted_module_places_its_template ... ok` | pass |
| C154 | `run elabresults / test an_option_result_of_a_hoisted_module_is_read_as_the_pair_of_its_halves ... ok` | pass |
| C154 | `run srcstd_standard_library_generic / test standard_library_generic::inertial_over_an_option_reads_its_result_` | pass |
| C155 | `run typestempl / test a_param_declared_as_an_array_of_templates_checks_its_default_and_its_placement ... ok` | pass |
| C155 | `run elabtemplates / test a_param_declared_as_an_array_of_templates_runs_by_default_and_by_override ... ok` | pass |
| C155 | `run elabtemplates / test the_params_an_array_of_templates_reads_become_structural ... ok` | pass |
| C155 | `run srcgenr / test a_param_declared_as_an_array_of_templates_runs_by_default_and_by_override ... ok` | pass |
| C155 | `run apisession / test a_module_typed_param_is_not_set_by_text ... ok` | pass |
| C155 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| Build | `cargo build -p piperine-abi -p piperine-digital-solver -p piperine-solver -p piperine-ir -p piperine-interpret` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |

## Output

`Run srcgen` - exit 0

```
test generics::a_hand_written_repr_runs_through_a_repr_bound ... ok
test generics::a_generic_repr_instance_is_laid_out_per_section_2 ... ok
test generics::a_const_generic_of_zero_runs_its_loops_zero_times ... ok
test generics::generic_structs_and_enums_instantiate_per_argument_list ... ok
test generics::trait_methods_dispatch_statically_to_their_impl_default_or_blanket ... ok
test generics::generic_functions_run_with_explicit_and_inferred_arguments ... ok
test generics::methods_associated_functions_and_constants_run_with_rusts_meaning ... ok
test generics::cast_and_same_from_source_agree_with_the_removed_lowering ... ok
test generics::a_generic_hand_written_repr_is_carried_with_its_layout ... ok
test generics::encode_and_decode_run_at_every_layout ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 97 filtered out; finished in 21.18s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/source_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/c72a504898e11871/out/source_structure-c72a504898e11871)
```

`Run elabgen` - exit 0

```
test generics::a_struct_that_holds_a_generic_instance_has_the_instances_entry ... ok
test generics::a_bound_that_writes_the_trait_arguments_picks_the_impl_of_that_list ... ok
test generics::one_ir_function_per_distinct_instantiation_named_by_its_arguments ... ok
test generics::the_pom_keeps_the_generic_function_as_written ... ok
test generics::instantiation_errors_name_the_item_and_its_arguments ... ok
test generics::a_false_where_is_e0127_naming_the_instantiation ... ok
test generics::a_logic_call_in_a_function_tail_lowers ... ok
test generics::encode_and_decode_of_every_layout_lower_through_the_level_cast ... ok
test generics::a_pattern_call_lowers_in_any_position ... ok
test generics::an_endless_instantiation_chain_is_e0341 ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 178 filtered out; finished in 7.80s

    Finished `test` profile [unoptimized] target(s) in 0.14s
     Running tests/elab_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/1f83e3ac52934c1e/out/elab_structure-1f83e3ac52934c1e)
```

`Run typesgen` - exit 0

```
test generics::a_generic_body_is_checked_once_at_its_definition ... ok
test generics::fn_bounds_take_closures_and_function_names ... ok
test generics::no_intrinsic_stands_for_cast_or_same ... ok
test generics::generic_structs_and_enums_type_check_per_instance ... ok
test generics::written_generic_types_lower_with_their_arguments ... ok
test generics::an_unreached_method_of_a_generic_impl_is_checked_at_its_definition ... ok
test generics::multiplicity_and_dtemp_bound_in_a_param_block_are_e0320_like_any_unknown_param ... ok
test generics::a_call_of_an_extern_intrinsic_types_over_the_logic_of_std ... ok
test generics::a_form_a_later_phase_delivers_stays_p0001_by_name ... ok

test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 61 filtered out; finished in 2.72s

   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 0.82s
     Running tests/types_generics/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/fc85639d5ddd62d7/out/types_generics-fc85639d5ddd62d7)
```

`Run irgen` - exit 0

```
running 7 tests
test generics::a_body_whose_name_disagrees_with_its_instance_is_refused ... ok
test generics::an_instance_whose_name_disagrees_is_refused ... ok
test generics::a_hand_written_repr_with_wrong_signatures_is_refused ... ok
test generics::a_body_instance_is_built_checked_and_printed ... ok
test generics::a_function_instance_is_built_checked_and_printed ... ok
test generics::run_setting_reads_are_built_checked_and_printed ... ok
test generics::a_type_instance_and_a_hand_written_repr_are_built_checked_and_printed ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 142 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/model/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-ir/828a6097b4de2b79/out/model-828a6097b4de2b79)
```

`Run typestraits` - exit 0

```
test traits::the_impl_table_answers_inherent_visible_and_implementation ... ok
test traits::impl_trait_for_a_nature_is_accepted ... ok
test traits::trait_methods_resolve_on_values_through_bounds_and_by_path ... ok
test traits::a_hand_written_repr_on_a_generic_type_is_typed_per_argument ... ok
test traits::a_trait_impl_missing_an_item_is_e0187_naming_trait_and_type ... ok
test traits::a_hand_written_repr_type_checks_and_is_carried ... ok
test traits::a_non_function_item_in_an_impl_on_a_nature_is_e0132 ... ok
test traits::a_hand_written_repr_missing_an_item_is_e0187 ... ok
test traits::overlapping_impls_are_e0187 ... ok
test traits::extra_items_signatures_supertraits_crate_and_pub_are_e0187 ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 67 filtered out; finished in 3.60s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/types_generics/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/fc85639d5ddd62d7/out/types_generics-fc85639d5ddd62d7)
```

`Run plancomp` - exit 0

```
running 6 tests
test composite_shape::a_one_variant_enum_lays_out_its_payload_only ... ok
test composite_shape::two_pins_of_a_composite_net_have_equal_layouts ... ok
test composite_shape::an_empty_struct_is_carried_with_zero_levels ... ok
test composite_shape::composite_layouts_list_their_leaves ... ok
test composite_shape::a_hand_written_repr_is_one_leaf_of_its_width ... ok
test composite_shape::a_constant_is_the_bytes_the_layout_names ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/shape/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-plan/51d8e75802b97161/out/shape-51d8e75802b97161)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.76s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run typesmodel` - exit 0

```
running 6 tests
test model::every_item_kind_of_every_crate_is_checked_unreached ... ok
test model::an_unplaced_module_calling_ddt_from_a_function_is_e0350 ... ok
test model::an_unreached_function_with_an_error_fails_the_model_check ... ok
test model::an_unreached_item_has_the_code_it_has_when_reached ... ok
test model::the_standard_library_is_checked_whole_with_no_instantiation ... ok
test model::an_unreached_generic_module_with_an_error_fails_the_model_check ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 66 filtered out; finished in 0.57s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/types_modules/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/848233e966cfd0c2/out/types_modules-848233e966cfd0c2)
```

`Run apiproject` - exit 0

```
test project::a_file_under_src_is_refused_with_p0010 ... ok
test project::the_only_run_is_run_without_a_name ... ok
test project::a_missing_bench_file_is_p0010_at_the_value ... ok
test project::a_bench_is_the_root_crate_over_the_package_and_its_dependencies ... ok
test project::a_lone_file_with_no_manifest_is_a_crate_alone ... ok
test project::a_dependencys_run_table_is_ignored ... ok
test project::a_run_without_a_bench_roots_at_the_package ... ok
test project::a_dependency_crate_is_type_checked ... ok
test project::a_file_under_a_package_is_its_bench ... ok
test project::a_library_package_with_no_run_is_type_checked ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 60 filtered out; finished in 0.91s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/session/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/602b541919feb886/out/session-602b541919feb886)
```

`Run clicommands` - exit 0

```
test commands::test_prints_target_margins_after_the_run_line ... ok
test commands::build_prints_one_line_per_run ... ok
test commands::test_prints_no_table_and_no_other_record ... ok
test commands::test_prints_fail_and_the_failing_records ... ok
test commands::test_prints_pass_with_the_check_count ... ok
test commands::a_new_project_checks_runs_and_tests ... ok
test commands::the_last_line_counts_and_the_exit_code_follows ... ok
test commands::clean_cache_removes_the_compiled_cache ... ok
test commands::verbose_prints_a_source_path_that_exists ... ok
test commands::test_runs_every_run_or_the_named_ones ... ok

test result: ok. 42 passed; 0 failed; 0 ignored; 0 measured; 64 filtered out; finished in 22.23s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run parityproject` - exit 0

```
running 3 tests
test project::a_project_with_a_dependency_crate_loads_and_runs ... ok
test project::the_source_runner_checks_the_whole_model ... ok
test project::a_diagnostic_is_returned_with_its_stage ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 8 filtered out; finished in 3.12s

    Finished `test` profile [unoptimized] target(s) in 0.45s
     Running tests/boundary/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/022cd56611a29f21/out/boundary-022cd56611a29f21)
```

`Run apisession` - exit 0

```
test session::a_run_compiles_once_and_never_during_an_analysis ... ok
test session::a_structural_enum_passed_through_a_wrapper_selects_the_variant ... ok
test session::an_option_param_set_to_a_value_or_none ... ok
test session::an_undriven_top_port_without_default_refuses_the_analysis ... ok
test session::an_integer_out_of_range_is_e0802 ... ok
test session::an_unknown_variant_is_e0802_listing_the_variants ... ok
test session::a_structural_params_bad_text_is_e0802 ... ok
test session::params_passed_through_a_wrappers_placement_run ... ok
test session::an_integer_above_2_pow_53_is_set_exactly ... ok
test session::a_session_returns_the_statistics_of_its_last_transient ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 40 filtered out; finished in 102.30s

    Finished `test` profile [unoptimized] target(s) in 0.24s
     Running tests/session/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/602b541919feb886/out/session-602b541919feb886)
```

`Run srchandles` - exit 0

```
running 6 tests
test handles::a_nature_generic_handle_function_instantiates_per_nature ... ok
test handles::impl_thermal_celsius_reads_temp_minus_273_15 ... ok
test handles::a_handle_generic_over_the_value_of_its_carrier_calls_prev ... ok
test handles::a_handle_is_read_probed_passed_on_and_has_carrier_methods ... ok
test handles::a_discrete_handle_reads_the_value_with_its_flags ... ok
test handles::a_probing_function_runs_from_analog_and_a_reaction ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 109 filtered out; finished in 4.06s

    Finished `test` profile [unoptimized] target(s) in 0.34s
     Running tests/source_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/c72a504898e11871/out/source_structure-c72a504898e11871)
```

`Run typeshandles` - exit 0

```
test handles::a_carrier_method_call_follows_the_lookup_order ... ok
test handles::a_solve_reading_call_in_a_const_context_is_e0122 ... ok
test handles::parentheses_around_a_node_argument_name_the_node ... ok
test handles::a_node_chosen_at_a_node_argument_is_e0133_alone ... ok
test handles::solve_reading_functions_are_accepted_where_the_table_allows ... ok
test handles::a_let_assigned_only_values_of_elaboration_chooses_a_node ... ok
test handles::a_node_chosen_at_elaboration_is_typed_as_the_node ... ok
test handles::a_handle_returned_stored_or_written_is_e0133 ... ok
test handles::every_site_reads_a_body_let_written_later_as_one_written_before ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 59 filtered out; finished in 11.90s

   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 1.00s
     Running tests/types_carriers/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/d90e9defa63663f6/out/types_carriers-d90e9defa63663f6)
```

`Run interp` - exit 0

```
test frozen::a_param_of_another_type_is_refused_naming_the_transpiled_backend ... ok
test frozen::a_table_expression_is_refused_by_name ... ok
test frozen::each_number_width_is_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_analog_operator_by_name ... ok
test frozen::each_generics_form_is_refused_by_name ... ok
test frozen::an_analog_body_without_new_forms_still_runs_on_the_interpreter ... ok
test frozen::the_interpreter_refuses_each_analog_structure_form_by_name ... ok
test frozen::the_level_nodes_are_refused_by_name ... ok
test frozen::each_composite_values_form_is_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_new_form_by_name ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 42 filtered out; finished in 0.02s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/interpreter/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/362de4d52f6a1a21/out/interpreter-362de4d52f6a1a21)
```

`Run elabhandles` - exit 0

```
test handles::a_placement_binds_the_node_of_a_child_written_after_it ... ok
test handles::a_node_chosen_at_a_probe_or_a_target_is_e0133_alone ... ok
test handles::a_let_bound_to_a_node_probes_the_node ... ok
test handles::a_node_of_a_child_connects_to_another_placement ... ok
test handles::a_cycle_of_node_connections_through_any_depth_of_reach_binds_each_port ... ok
test handles::a_cycle_of_node_connections_binds_each_port_to_the_node_it_names ... ok
test handles::parentheses_around_a_node_argument_lower_to_the_node ... ok
test handles::a_node_chosen_through_lets_and_arm_statements_folds_to_the_node ... ok
test handles::a_choice_whose_condition_assigns_folds_and_ends ... ok
test handles::a_let_assigned_only_values_of_elaboration_folds_to_the_node_it_holds_there ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 174 filtered out; finished in 3.33s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/elab_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/1f83e3ac52934c1e/out/elab_structure-1f83e3ac52934c1e)
```

`Run twins` - exit 0

```
running 6 tests
test the_sweep_and_transient_twins_run_on_both_backends ... ok
test tran_rc_prints_the_bytes_it_printed_before_the_long_run ... ok
test the_three_op_twins_run_on_both_backends ... ok
test the_two_backends_print_the_same_bytes ... ok
test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_move ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 20.24s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/twins.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/35b634ab1e585d21/out/twins-35b634ab1e585d21)
```

`Run galleries` - exit 0

```
test galleries::the_fences_of_the_generic_library_are_checked ... ok
test galleries::a_dirty_gallery_is_reported_by_fence ... ok
test galleries::the_fences_generics_lifted_are_checked ... ok
test galleries::the_fences_composite_values_lifted_are_checked ... ok
test galleries::the_generic_module_fences_are_checked ... ok
test galleries::every_gallery_passes_check ... ok
test galleries::no_gallery_has_an_unresolved_member ... ok
test galleries::the_gate_builds_20_fences ... ok
test galleries::every_gallery_references_its_std_items ... ok
test galleries::every_gallery_builds_with_no_diagnostics ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 8.39s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/std/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/9622a44f275d9fbd/out/std-9622a44f275d9fbd)
```

`Run tgen` - exit 0

```
running 4 tests
test generics::instance_names_compile_and_nested_arguments_spell_apart ... ok
test generics::a_hand_written_repr_round_trips_and_none_is_returned_to_the_caller ... ok
test generics::module_instance_names_compile_and_list_in_the_library ... ok
test generics::a_device_reads_whether_the_run_set_its_temperature ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 14 filtered out; finished in 2.75s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/print/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/02ae0cac36d6a80f/out/print-02ae0cac36d6a80f)
```

`Run typesmods` - exit 0

```
test generic_modules::a_nature_parameter_bound_by_resolve_is_a_resolved_carrier_in_the_body ... ok
test generic_modules::behavior_names_that_differ_are_e0403_naming_both_lists ... ok
test generic_modules::two_natures_for_one_nature_parameter_are_e0180_naming_both ... ok
test generic_modules::const_expressions_in_written_types_are_accepted_everywhere ... ok
test generic_modules::a_placement_on_a_nature_without_the_resolve_impl_is_e0187_naming_nature_and_bound ... ok
test generic_modules::a_resolve_bound_takes_one_or_two_arguments_and_a_nature ... ok
test generic_modules::generic_module_arguments_are_explicit_or_inferred ... ok
test generic_modules::a_param_of_a_type_parameter_is_typed_under_its_bounds ... ok
test generic_modules::a_behavior_block_binds_its_modules_generic_names ... ok
test generic_modules::a_generic_module_body_is_checked_once_at_its_definition ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 75 filtered out; finished in 1.96s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/types_generics/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/fc85639d5ddd62d7/out/types_generics-fc85639d5ddd62d7)
```

`Run srcmods` - exit 0

```
test generic_modules::short_over_two_natures_is_refused_naming_both ... ok
test generic_modules::a_monitor_over_a_type_reads_its_let_of_the_carrier ... ok
test generic_modules::equal_arguments_share_one_body ... ok
test generic_modules::a_low_pass_over_the_generic_integrator_settles_at_its_input ... ok
test generic_modules::a_nature_parameter_takes_its_default ... ok
test generic_modules::a_const_generic_of_zero_makes_an_empty_module ... ok
test generic_modules::short_merges_two_nodes_of_each_nature ... ok
test generic_modules::a_hoisted_generic_module_commits_to_the_carriers_its_out_ports_are_given ... ok
test generic_modules::generic_modules_run_with_explicit_and_inferred_arguments ... ok
test generic_modules::a_generic_module_takes_a_whole_array_and_a_window_of_one_at_a_port_of_length_rows ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 105 filtered out; finished in 3.67s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/source_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/c72a504898e11871/out/source_structure-c72a504898e11871)
```

`Run elabmods` - exit 0

```
running 6 tests
test generic_modules::a_false_module_where_is_e0304_naming_the_instance ... ok
test generic_modules::a_param_read_by_a_generic_argument_or_a_length_is_structural ... ok
test generic_modules::a_generic_module_passing_its_resolved_nature_on_lowers_its_inner_instances_at_the_nature ... ok
test generic_modules::a_resolved_nature_parameter_lowers_to_a_resolved_carrier_of_the_instance_nature ... ok
test generic_modules::one_body_per_distinct_module_instance_and_the_pom_as_written ... ok
test generic_modules::a_chain_of_growing_module_arguments_is_e0341 ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 187 filtered out; finished in 0.71s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/elab_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/1f83e3ac52934c1e/out/elab_structure-1f83e3ac52934c1e)
```

`Run bookmodules` - exit 0

```
test modules::a_ladder_written_out_runs_an_operating_point_and_a_dc_sweep ... ok
test modules::e0320_a_block_names_a_param_the_module_does_not_have ... ok
test modules::the_half_reactions_report_each_stage_in_time_order ... ok
test modules::e0340_a_generation_range_read_from_a_signal ... ok
test modules::the_memory_bank_of_bundle_cells_runs ... ok
test modules::the_ladder_runs_for_an_operating_point_and_a_sweep ... ok
test modules::the_pi_controller_runs_with_its_generic_idt ... ok
test modules::the_switched_capacitor_integrator_is_a_netlist_that_runs ... ok
test modules::the_swappable_mosfet_listing_runs ... ok
test modules::the_multiplicity_listing_runs_as_four_in_parallel ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 336 filtered out; finished in 10.79s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run typesgenr` - exit 0

```
running 4 tests
test generation::a_param_inside_generation_is_e0322 ... ok
test generation::a_generation_range_that_is_not_const_is_e0340 ... ok
test generation::generation_in_a_digital_block_is_typed_per_iteration ... ok
test generation::generated_items_are_typed_as_arrays_by_ordinal ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 84 filtered out; finished in 1.45s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/types_generics/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/fc85639d5ddd62d7/out/types_generics-fc85639d5ddd62d7)
```

`Run srcgenr` - exit 0

```
test generation::generation_in_a_digital_block_runs_from_every_entry ... ok
test generation::a_template_array_element_placed_in_generation_runs ... ok
test generation::a_module_with_a_result_through_a_callable_bound_param_runs ... ok
test generation::a_param_declared_as_an_array_of_templates_runs_by_default_and_by_override ... ok
test generation::generated_instances_run_and_read_by_ordinal ... ok
test generation::a_template_carrying_composite_params_runs_through_a_placement ... ok
test generation::a_generated_bank_reacts_per_element ... ok
test generation::a_hoisted_module_with_generation_runs ... ok
test generation::carriers_definitions_and_hoisted_placements_in_generation_run ... ok
test generation::the_generic_ladder_equals_the_ladder_written_out ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 102 filtered out; finished in 28.22s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/source_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/c72a504898e11871/out/source_structure-c72a504898e11871)
```

`Run elabgenr` - exit 0

```
test generation::generation_in_a_hoisted_module_unrolls_under_its_frame ... ok
test generation::a_hoisted_placement_in_generation_is_one_frame_per_iteration_and_its_let_an_array ... ok
test generation::an_untaken_arm_or_an_index_outside_is_e0342 ... ok
test generation::generated_reactions_are_one_per_iteration_in_source_order ... ok
test generation::a_carrier_declared_in_a_generation_for_is_an_array_of_one_element_per_iteration ... ok
test generation::a_member_of_a_generated_instance_is_read_by_its_iteration_or_its_ordinal ... ok
test generation::a_let_in_generation_read_outside_its_loops_is_the_array_of_its_values ... ok
test generation::a_definition_in_generation_is_one_drive_per_iteration_its_arm_takes ... ok
test generation::a_generation_recursion_that_does_not_end_is_e0341 ... ok
test generation::generation_for_makes_arrays_and_if_keeps_the_taken_arm ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 180 filtered out; finished in 1.93s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/elab_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/1f83e3ac52934c1e/out/elab_structure-1f83e3ac52934c1e)
```

`Run bookdigital` - exit 0

```
test digital::e0501_a_clock_with_no_delay_never_goes_quiet ... ok
test digital::the_library_declares_the_monitors_and_never_runs ... ok
test digital::the_phase_detector_runs_assignment_and_events_read_as_bools ... ok
test digital::the_pwm_latches_its_duty_word_at_the_wrap ... ok
test digital::the_set_reset_latch_needs_no_reaction ... ok
test digital::a_pipeline_in_one_reaction_reads_every_register_before_the_edge ... ok
test digital::the_debouncer_pwm_and_pwm_check_print_their_records ... ok
test digital::the_irq_line_runs_on_its_resolved_nature ... ok
test digital::the_emit_prints_the_same_first_in_the_middle_or_last ... ok
test digital::the_four_worked_nets_give_the_tables_of_function_4 ... ok

test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 332 filtered out; finished in 17.56s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookcheatsheet_cheat_sheet` - exit 0

```
test cheat_sheet::the_nature_card_is_the_standard_librarys ... ok
test cheat_sheet::the_module_card_runs_with_its_value_input_and_its_out_carrier ... ok
test cheat_sheet::the_module_card_runs_for_its_const_generic_without_its_value_input ... ok
test cheat_sheet::the_analog_card_runs ... ok
test cheat_sheet::the_template_card_runs ... ok
test cheat_sheet::the_body_items_card_runs_with_its_generation ... ok
test cheat_sheet::the_digital_card_runs ... ok
test cheat_sheet::the_debug_prints_card_runs_with_its_analog_trace ... ok
test cheat_sheet::the_files_card_runs ... ok
test cheat_sheet::a_name_of_yours_hides_the_library_but_not_the_core ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 347 filtered out; finished in 6.79s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookcorestd` - exit 0

```
test core_std::the_dac_ramp_scales_its_code_by_the_reference ... ok
test core_std::the_probe_writes_a_check_and_a_log_record ... ok
test core_std::a_crates_own_vt_replaces_the_library_one ... ok
test core_std::the_pad_drives_its_node_and_reads_it_back ... ok
test core_std::the_watchdog_builds_with_its_u16_param ... ok
test core_std::the_tour_module_runs_its_analog_and_digital_blocks ... ok
test core_std::the_probes_have_the_short_names_the_nature_gives ... ok
test core_std::the_watchdog_ends_the_run_at_the_fourth_edge_with_the_button_held ... ok
test core_std::the_resolved_line_runs_on_its_nature ... ok
test core_std::the_register_with_a_setup_check_runs ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 337 filtered out; finished in 9.84s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookinventory` - exit 0

```
test inventory_guard::the_owner_and_disputed_rules_name_what_they_break ... ok
test inventory_guard::the_gaps_guard_names_a_missing_and_an_extra_row ... ok
test inventory_guard::a_model_across_blocks_names_one_test ... ok
test inventory_guard::refused_rows_name_tests_that_expect_their_refusal ... ok
test inventory_guard::the_guard_names_a_block_without_a_row_and_a_row_naming_no_test ... ok
test inventory_guard::every_block_of_the_book_has_one_row ... ok
test inventory_guard::run_rows_name_tests_that_run_their_model ... ok
test inventory_guard::every_row_names_an_existing_test ... ok
test inventory_guard::the_book_reads_every_block ... ok
test inventory_guard::the_book_uses_no_removed_name ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 336 filtered out; finished in 0.12s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run booknatures` - exit 0

```
test natures::e0310_a_one_driver_port_needs_a_direction ... ok
test natures::the_book_shows_the_natures_the_standard_library_gives ... ok
test natures::a_resistor_that_heats_itself_finds_the_temperature_where_power_in_equals_power_out ... ok
test natures::behavior_crosses_freely_inside_one_module ... ok
test natures::an_out_port_gives_the_initial_value ... ok
test natures::the_alarm_prints_three_records_of_the_line ... ok
test natures::a_module_reaches_other_nodes_only_through_its_ports_and_gnd_is_everywhere ... ok
test natures::the_pulldown_alarm_prints_the_exercise_answer ... ok
test natures::the_stream_bundle_and_its_slice_run ... ok
test natures::signals_of_every_family_run ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 339 filtered out; finished in 7.20s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run typescarrarr` - exit 0

```
test carrier_arrays::a_carrier_method_on_a_whole_array_is_e0211 ... ok
test carrier_arrays::an_array_argument_of_another_length_is_e0313_naming_both_lengths ... ok
test carrier_arrays::an_array_initial_value_of_another_type_is_e0210 ... ok
test carrier_arrays::an_initial_value_is_the_value_of_the_elements_no_out_port_holds_and_e0223_once_all_are_handed ... ok
test carrier_arrays::an_initial_value_is_the_value_of_the_elements_no_undelayed_definition_names ... ok
test carrier_arrays::element_reads_history_and_probes_type_per_element ... ok
test carrier_arrays::arrays_and_elements_connect_to_ports_of_their_shape ... ok
test carrier_arrays::a_definition_and_commits_of_one_element_are_e0221 ... ok
test carrier_arrays::an_array_of_carriers_without_a_default_is_judged_per_element ... ok
test carrier_arrays::element_and_field_targets_type_their_levels ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 67 filtered out; finished in 3.64s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/types_carriers/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/d90e9defa63663f6/out/types_carriers-d90e9defa63663f6)
```

`Run paritycarrarr` - exit 0

```
test carrier_arrays::an_element_given_to_an_out_port_is_driven_by_the_child ... ok
test carrier_arrays::arrays_and_elements_connect_element_to_element ... ok
test carrier_arrays::each_element_of_an_array_of_carriers_has_its_own_events ... ok
test carrier_arrays::element_history_and_events_apply_to_that_element_only ... ok
test carrier_arrays::overlapping_commits_in_one_microstep_keep_the_last_write_per_level ... ok
test carrier_arrays::an_array_of_carriers_reads_whole_as_an_array_value ... ok
test carrier_arrays::the_shift_register_and_the_ram_give_their_expected_sequences ... ok
test carrier_arrays::an_element_commit_changes_that_element_only ... ok
test carrier_arrays::whole_array_run_time_element_and_reaction_readers_follow_the_elements ... ok
test carrier_arrays::a_definition_reading_an_element_a_definition_drives_follows_it ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 66 filtered out; finished in 19.62s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/source_carriers/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/a3df2ad65c29f96c/out/source_carriers-a3df2ad65c29f96c)
```

`Run typesmodules` - exit 0

```
test modules::integer_enum_and_option_params_type_check ... ok
test modules::a_named_connection_that_is_no_trailing_option_input_is_e0140 ... ok
test modules::params_are_f64_or_bool ... ok
test modules::a_where_on_a_module_or_fn_is_bool ... ok
test modules::an_expression_on_a_carrier_port_that_is_not_in_is_e0315 ... ok
test modules::an_environment_function_in_a_const_context_is_e0323 ... ok
test modules::a_trailing_option_value_input_passed_by_name_binds_it ... ok
test modules::ports_and_signals_are_nodes_and_gnd_fits_any ... ok
test modules::a_core_primitive_is_checked_where_it_is_written ... ok
test modules::a_placement_checks_nodes_count_and_params ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 51 filtered out; finished in 0.71s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/types_modules/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/848233e966cfd0c2/out/types_modules-848233e966cfd0c2)
```

`Run elabresults` - exit 0

```
test results::an_option_result_of_a_hoisted_module_is_read_as_the_pair_of_its_halves ... ok
test results::at_now_and_static_lower_to_their_nodes ... ok
test results::a_placement_is_hoisted_under_its_name ... ok
test results::two_placements_are_two_sets_of_carriers ... ok
test results::emit_lowers_to_a_site_with_its_texts ... ok
test results::the_standard_library_digital_to_analog_gives_transition_the_level_of_its_input ... ok
test results::value_inputs_are_substituted_at_each_read ... ok
test results::a_callable_bound_param_of_a_hoisted_module_places_its_template ... ok
test results::an_option_param_of_a_hoisted_placement_is_bound_to_its_constant ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 77 filtered out; finished in 2.82s

   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 0.83s
     Running tests/elab_digital/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/69f123a7339089c6/out/elab_digital-69f123a7339089c6)
```

`Run bookcheatsheet` - exit 0

```
running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 358 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookgenerics` - exit 0

```
running 7 tests
test generics::an_impl_is_compared_with_its_trait ... ok
test generics::e0101_e0905_and_e0903_no_dyn_no_lifetime_and_no_type_alias ... ok
test generics::e0900_a_bound_is_not_a_where_an_impl_type_or_a_qualified_path ... ok
test generics::a_closure_is_passed_to_the_methods_of_an_option ... ok
test generics::the_methods_of_a_trait_run_where_a_top_reaches_them ... ok
test generics::a_form_not_run_yet_is_stopped_before_the_run_with_p0001_naming_it ... ok
test generics::the_generic_listings_run_where_a_top_reaches_them ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 351 filtered out; finished in 9.58s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookwelcome` - exit 0

```
test welcome::e0317_a_where_that_is_false_is_refused ... ok
test welcome::e0312_a_port_must_be_connected ... ok
test welcome::si_suffixes_are_f64_and_a_plain_number_is_an_integer ... ok
test welcome::the_inverter_drives_its_output_a_propagation_delay_after_its_input ... ok
test welcome::the_delayed_bench_steps_at_one_microsecond ... ok
test welcome::a_monitor_that_checks_every_edge_writes_one_record_per_edge ... ok
test welcome::the_rc_step_charges_as_the_book_says ... ok
test welcome::the_rc_project_holds_its_operating_point_and_its_netlist ... ok
test welcome::adding_or_removing_an_emit_gives_the_same_waveforms ... ok
test welcome::the_status_paragraph_lists_what_is_still_refused_and_one_item_runs ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 345 filtered out; finished in 12.34s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run clibook` - exit 0

```
test the_chapter_shows_fmt_and_says_comments_stay ... ok
test the_chapter_shows_the_session_options ... ok
test the_clipper_runs_as_the_book_prints ... ok
test a_plot_draws_a_curve_and_a_legend_per_real_signal_and_a_lane_per_digital_one ... ok
test the_cycle_counter_prints_three_pulses ... ok
test blinky_runs_to_its_stop_in_the_book ... ok
test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok
test the_chapter_runs_each_new_analysis ... ok
test the_rc_output_blocks_are_what_the_binary_prints ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 36.18s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run elabcarrarr` - exit 0

```
test carrier_arrays::a_loop_of_definitions_through_elements_is_e0339_naming_the_elements ... ok
test carrier_arrays::node_array_contributions_unroll_to_their_nodes ... ok
test carrier_arrays::a_generic_length_array_is_judged_per_element_at_each_instance ... ok
test carrier_arrays::a_nested_array_with_a_generic_inner_length_judges_shared_elements_per_instance ... ok
test carrier_arrays::an_argument_of_another_length_than_a_param_length_is_e0313_at_elaboration ... ok
test carrier_arrays::element_and_field_commits_lower_to_their_targets ... ok
test carrier_arrays::a_generation_index_names_the_elements_it_reaches ... ok
test carrier_arrays::element_reads_and_events_lower_per_element ... ok
test carrier_arrays::an_array_of_length_zero_is_an_empty_array ... ok
test carrier_arrays::drives_written_in_generation_are_judged_where_generation_is_unrolled ... ok

test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 71 filtered out; finished in 5.52s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/elab_digital/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/69f123a7339089c6/out/elab_digital-69f123a7339089c6)
```

`Run dag` - exit 0

```
running 7 tests
test dag::readers_lists_the_functions_that_read_a_net ... ok
test dag::definitions_of_different_elements_of_one_array_net_chain_without_a_cycle ... ok
test dag::an_inner_cycle_through_no_relax_net_inside_a_relax_component_is_refused ... ok
test dag::the_order_is_stable_across_runs ... ok
test dag::a_function_runs_after_every_writer_of_its_reads ... ok
test dag::a_cycle_through_relax_nets_is_one_relax_step ... ok
test dag::a_cycle_through_no_relax_net_is_refused_naming_its_functions ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 14 filtered out; finished in 0.11s

    Finished `test` profile [unoptimized] target(s) in 0.39s
     Running tests/plan/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/92c39f3cce80eb19/out/plan-92c39f3cce80eb19)
```

`Run apicarrarr` - exit 0

```
running 9 tests
test carrier_arrays::a_name_that_is_no_element_of_the_array_is_e0801 ... ok
test carrier_arrays::an_internal_net_is_no_name_a_probe_can_print ... ok
test carrier_arrays::the_metadata_lists_the_length_of_an_array_port ... ok
test carrier_arrays::an_analog_read_of_an_element_lists_no_internal_net ... ok
test carrier_arrays::a_node_array_prints_one_column_per_node ... ok
test carrier_arrays::an_empty_array_of_a_hoisted_module_prints_under_the_placement ... ok
test carrier_arrays::a_set_of_a_param_an_array_length_reads_is_e0803 ... ok
test carrier_arrays::array_probes_read_an_element_and_the_whole_array ... ok
test carrier_arrays::a_declared_empty_array_prints_as_the_empty_array ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 52 filtered out; finished in 4.93s

    Finished `test` profile [unoptimized] target(s) in 0.85s
     Running tests/host/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/f2e8c353f6cafc30/out/host-f2e8c353f6cafc30)
```

`Run bookcompiler` - exit 0

```
running 9 tests
test compiler::every_circuit_of_the_comparison_table_has_a_twin_and_a_scenario_test ... ok
test compiler::the_intermediate_form_prints_in_a_stable_form ... ok
test compiler::a_compiler_code_says_what_the_chapter_says ... ok
test compiler::the_divider_puts_mid_at_7_5_volts_and_ngspice_prints_the_same ... ok
test compiler::the_reverse_bias_sweep_goes_down_to_minus_20_volts ... ok
test compiler::the_diode_with_a_limited_junction_settles_where_the_junction_equation_says ... ok
test compiler::the_rust_backend_prints_one_source_file_and_loads_the_library_it_builds ... ok
test compiler::the_reverse_sweep_worst_difference_is_the_one_the_book_prints ... ok
test compiler::a_digital_if_runs_the_arm_its_condition_selects_and_only_that_arm_commits ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 349 filtered out; finished in 4.74s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run typestempl` - exit 0

```
test templates::the_type_of_a_generic_template_carries_its_arguments ... ok
test templates::an_array_of_templates_of_one_module_checks_and_places_its_element ... ok
test templates::a_placement_through_a_template_or_a_function_types_as_its_module ... ok
test templates::a_template_leaves_an_option_param_out_as_a_placement_does ... ok
test templates::a_placement_through_a_template_of_a_nature_generic_module_checks_its_ports ... ok
test templates::a_template_param_value_may_read_the_placing_modules_params ... ok
test templates::gnd_connects_through_a_callable_bound_as_at_a_placement ... ok
test templates::a_param_declared_as_an_array_of_templates_checks_its_default_and_its_placement ... ok
test templates::a_bare_module_name_used_as_a_value_is_its_template_with_every_default ... ok
test templates::every_callee_form_the_grammar_admits_is_called_by_its_value ... ok

test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 65 filtered out; finished in 5.47s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/types_generics/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/fc85639d5ddd62d7/out/types_generics-fc85639d5ddd62d7)
```

`Run elabtempl` - exit 0

```
test templates::the_trait_of_a_combined_bound_dispatches_to_the_template_modules_impl ... ok
test templates::a_template_carrying_composite_params_places_with_and_without_a_result ... ok
test templates::a_bare_module_name_used_as_a_value_places_its_template_with_every_default ... ok
test templates::templates_fold_from_constants_functions_and_two_levels_of_params ... ok
test templates::two_templates_with_equal_composite_params_are_one_value ... ok
test templates::an_array_of_templates_places_the_element_at_an_index ... ok
test templates::a_template_placement_is_identical_to_the_written_placement ... ok
test templates::a_param_declared_as_an_array_of_templates_runs_by_default_and_by_override ... ok
test templates::an_array_of_templates_written_as_a_repeat_is_that_many_equal_templates ... ok
test templates::every_callee_form_elaborates_to_what_it_names ... ok

test result: ok. 35 passed; 0 failed; 0 ignored; 0 measured; 158 filtered out; finished in 7.54s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/elab_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/1f83e3ac52934c1e/out/elab_structure-1f83e3ac52934c1e)
```

`Run srctempl` - exit 0

```
test templates::a_cycle_of_node_connections_two_levels_deep_runs_as_hardware ... ok
test templates::a_template_param_value_over_the_parents_params_places_per_instance ... ok
test templates::binning_places_the_chosen_model ... ok
test templates::gnd_connects_through_a_callable_bound ... ok
test templates::every_callee_form_runs_what_it_names ... ok
test templates::a_cycle_of_node_connections_runs_as_hardware ... ok
test templates::a_param_default_reads_the_params_before_it ... ok
test templates::the_items_of_a_template_placed_child_read_as_values ... ok
test templates::a_placement_connects_to_the_node_of_a_child_written_after_it ... ok
test templates::the_swappable_mosfet_runs_each_model ... ok

test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 92 filtered out; finished in 2.60s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/source_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/c72a504898e11871/out/source_structure-c72a504898e11871)
```

`Run elabimplicit` - exit 0

```
running 3 tests
test implicit::multiplicity_lowers_to_the_session_parameter ... ok
test implicit::a_function_that_reaches_the_session_parameter_at_any_depth_reads_it_in_the_body ... ok
test implicit::the_temperature_call_lowers_to_the_run_read_and_nothing_is_scaled ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 74 filtered out; finished in 0.63s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/elab_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/3190945ab4cb3444/out/elab_values-3190945ab4cb3444)
```

`Run srcimplicit` - exit 0

```
running 5 tests
test implicit::multiplicity_in_a_param_default_is_e0321 ... ok
test implicit::the_run_settings_hold_for_the_whole_run ... ok
test implicit::nothing_set_reads_none ... ok
test implicit::a_model_chooses_how_to_use_its_temperature ... ok
test implicit::an_instance_param_combined_with_the_run_multiplicity_is_four_in_parallel ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 5.55s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/source_host/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/248f8134464b66e2/out/source_host-248f8134464b66e2)
```

`Run typesimplicit` - exit 0

```
running 3 tests
test implicit::multiplicity_and_dtemp_are_ordinary_names ... ok
test implicit::temperature_is_an_option_of_the_run ... ok
test implicit::multiplicity_is_a_standard_library_function_over_simparam ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 69 filtered out; finished in 0.54s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/types_modules/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/848233e966cfd0c2/out/types_modules-848233e966cfd0c2)
```

`Run bookanalog` - exit 0

```
test analog::the_noise_source_runs_and_reads_as_zero_outside_a_noise_sweep ... ok
test analog::the_clipper_prints_one_clip_record_per_period_near_0_72_volts ... ok
test analog::e0417_a_contribution_is_an_f64_and_the_fix_runs ... ok
test analog::a_source_with_ac_stim_is_its_dc_value_and_a_one_volt_phasor_in_the_sweep ... ok
test analog::the_thermal_voltage_is_about_25_9_millivolts_at_the_default_temperature ... ok
test analog::the_clipper_clips_near_the_forward_voltage_and_the_clip_record_confirms_the_hand_calculation ... ok
test analog::the_temperature_listings_run_with_the_ambient_fallback ... ok
test analog::the_nullor_drives_its_output_to_a_virtual_short_and_coupled_inductors_couple ... ok
test analog::the_sampling_time_constant_of_a_switch_is_a_tenth_of_a_nanosecond ... ok
test analog::the_switch_shorts_its_nodes_while_its_control_is_high ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 336 filtered out; finished in 10.77s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run elabparams` - exit 0

```
test params::an_option_param_left_out_is_none ... ok
test params::an_unbound_option_param_is_none ... ok
test params::an_unset_param_takes_its_default ... ok
test params::division_by_zero_is_infinity_not_an_error ... ok
test params::functions_methods_and_logic_fold ... ok
test params::count_as_f64_reaches_the_contribution ... ok
test params::option_param_methods_read_the_bound_case ... ok
test params::an_integer_param_is_bound_and_read ... ok
test params::an_option_param_bound_over_the_parents_param_reads_some_of_it ... ok
test params::an_option_param_bound_to_a_value_is_some ... ok

test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 1.90s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/elab_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/3190945ab4cb3444/out/elab_values-3190945ab4cb3444)
```

`Run tcontrol` - exit 0

```
running 6 tests
test control::a_known_loop_past_the_bound_panics_naming_it ... ok
test control::function_values_and_recursion_compile_and_run ... ok
test control::a_recursion_past_the_depth_bound_faults_by_name ... ok
test control::a_function_value_returned_by_a_function_compiles_and_runs ... ok
test control::known_control_prints_plain_rust_and_runs ... ok
test control::a_reaction_loop_commits_on_every_iteration_it_runs ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 1.37s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/print/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/02ae0cac36d6a80f/out/print-02ae0cac36d6a80f)
```

`Run stdlibrary` - exit 0

```
test library::root_params_carry_a_where ... ok
test library::no_export_has_a_core_name ... ok
test library::std_root_declares_its_namespaces ... ok
test library::std_has_no_unresolved_member ... ok
test library::std_root_comment_names_the_namespaces ... ok
test library::std_declares_no_core_name ... ok
test library::tgate_places_two_tran ... ok
test library::the_index_lists_stay_honest ... ok
test library::transient_is_the_kind_and_tran_the_module ... ok
test library::no_generics_group_item_is_refused_because_generic ... ok

test result: ok. 42 passed; 0 failed; 0 ignored; 0 measured; 29 filtered out; finished in 5.20s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/std/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/9622a44f275d9fbd/out/std-9622a44f275d9fbd)
```

`Run srcstd_standard_library_generic` - exit 0

```
test standard_library_generic::inertial_over_an_option_reads_its_result_in_a_reaction ... ok
test standard_library_generic::min_pulse_fails_exactly_for_a_narrow_pulse ... ok
test standard_library_generic::since_reads_the_time_from_the_last_change ... ok
test standard_library_generic::noise_table_gives_the_interpolated_psd ... ok
test standard_library_generic::idt_and_idtmod_integrate_against_section_22 ... ok
test standard_library_generic::the_laplace_family_gives_the_closed_form_step_response ... ok
test standard_library_generic::the_water_model_boils_and_vaporizes ... ok
test standard_library_generic::the_zi_family_follows_its_difference_equation ... ok
test standard_library_generic::inertial_delays_and_swallows_short_pulses ... ok
test standard_library_generic::setup_hold_and_stable_fail_exactly_on_their_violations ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 41 filtered out; finished in 9.90s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/source_stdlib/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/5d108c490ac032d6/out/source_stdlib-5d108c490ac032d6)
```

`Run suite` - exit 0

```
test suite_hygiene::every_ignored_doc_example_is_registered ... ok
test suite_hygiene::no_file_scope_lint_suppression ... ok
test suite_hygiene::no_ignored_tests ... ok
test suite_hygiene::retired_unknown_codes_are_raised_nowhere ... ok
test suite_hygiene::no_disabled_test_code ... ok
test test_code::no_test_support_is_shared_by_path ... ok
test suite_hygiene::every_unknown_test_has_a_successor ... ok
test target_plan::no_crate_has_more_targets_than_its_plan ... ok
test suite_report::the_suite_report_has_before_and_after ... ok
test test_code::no_allow_in_test_code ... ok

test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.11s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/suite/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
```

`Run typesresults` - exit 0

```
test results::a_placement_has_its_result_type ... ok
test results::a_composite_param_of_a_module_with_a_result_checks_at_its_placement ... ok
test results::a_bare_analog_read_of_a_carrier_has_no_diagnostic ... ok
test results::an_event_result_outside_an_event_position_is_e0354 ... ok
test results::trailing_option_inputs_may_be_left_out ... ok
test results::a_module_with_a_result_is_typed ... ok
test results::a_let_that_reads_itself_is_e0332_or_e0353 ... ok
test results::a_placement_in_a_const_context_is_e0352 ... ok
test results::an_analog_read_of_a_carrier_is_the_value ... ok
test results::now_and_analysis_static_are_typed ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 61 filtered out; finished in 3.28s

    Finished `test` profile [unoptimized] target(s) in 0.44s
     Running tests/types_modules/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/848233e966cfd0c2/out/types_modules-848233e966cfd0c2)
```

`Run elabtemplates` - exit 0

```
test templates::the_trait_of_a_combined_bound_dispatches_to_the_template_modules_impl ... ok
test templates::a_template_carrying_composite_params_places_with_and_without_a_result ... ok
test templates::a_bare_module_name_used_as_a_value_places_its_template_with_every_default ... ok
test templates::templates_fold_from_constants_functions_and_two_levels_of_params ... ok
test templates::two_templates_with_equal_composite_params_are_one_value ... ok
test templates::an_array_of_templates_places_the_element_at_an_index ... ok
test templates::a_template_placement_is_identical_to_the_written_placement ... ok
test templates::a_param_declared_as_an_array_of_templates_runs_by_default_and_by_override ... ok
test templates::an_array_of_templates_written_as_a_repeat_is_that_many_equal_templates ... ok
test templates::every_callee_form_elaborates_to_what_it_names ... ok

test result: ok. 35 passed; 0 failed; 0 ignored; 0 measured; 158 filtered out; finished in 7.54s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/elab_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/1f83e3ac52934c1e/out/elab_structure-1f83e3ac52934c1e)
```

`cargo build -p piperine-ir -p piperine-interpreter -p piperine-plan -p piperine-transpile -p piperine-language` - exit 0

```
test suite_hygiene::no_source_uses_a_removed_unknown_form ... ok
test suite_hygiene::the_walk_covers_the_three_solver_crates ... ok
test suite_hygiene::every_integration_target_declares_its_scope ... ok
test suite_hygiene::root_targets_match_the_naming_rule ... ok
test suite_hygiene::every_ignored_doc_example_is_registered ... ok
test suite_hygiene::no_file_scope_lint_suppression ... ok
test suite_hygiene::no_ignored_tests ... ok
test suite_hygiene::retired_unknown_codes_are_raised_nowhere ... ok
test suite_hygiene::no_disabled_test_code ... ok
test suite_hygiene::every_unknown_test_has_a_successor ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 10 filtered out; finished in 2.26s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/suite/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
```
