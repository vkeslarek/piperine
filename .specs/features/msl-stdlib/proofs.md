# msl-stdlib proofs

**HEAD**: a8e9bdbb7
**Tree**: dirty - crates/piperine-repository-guards/allowances/proof_ledger.tsv
**Shell**: /bin/sh
**Result**: 114 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C2 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C3 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C4 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C5 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C6 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C7 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C8 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C9 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C10 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C11 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C12 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C13 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C14 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C15 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C16 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C17 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C18 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C19 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C20 | `run resolve / test intrinsic_fn_is_accepted_in_std ... ok` | pass |
| C21 | `run resolve / test intrinsic_fn_outside_std_is_e0125 ... ok` | pass |
| C22 | `run resolve / test intrinsic_fn_with_a_body_is_e0125 ... ok` | pass |
| C23 | `run resolve / test is_intrinsic_reads_the_abi ... ok` | pass |
| C24 | `run resolve / test resolve::extern_abi_fn_is_not_intrinsic ... ok` | pass |
| C25 | `run resolve / test a_call_to_an_intrinsic_resolves ... ok` | pass |
| C26 | `run resolve / test self_assoc_resolves_through_repr_supertrait ... ok` | pass |
| C27 | `run resolve / test self_assoc_resolves_through_a_user_supertrait ... ok` | pass |
| C28 | `run resolve / test self_assoc_missing_everywhere_is_e0161 ... ok` | pass |
| C29 | `run resolve / test blanket_method_resolves_on_a_carrier ... ok` | pass |
| C30 | `run resolve / test blanket_method_resolves_on_self_in_a_nature_impl ... ok` | pass |
| C31 | `run resolve / test a_nature_impl_wins_over_a_blanket ... ok` | pass |
| C32 | `run resolve / test an_unlinked_member_keeps_its_slot ... ok` | pass |
| C33 | `run resolve / test a_blanket_call_is_a_reference_of_the_trait_method ... ok` | pass |
| C34 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C35 | `run std / test each_namespace_holds_its_section ... ok` | pass |
| C36 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C37 | `run std / test embedded_list_names_every_file_once ... ok` | pass |
| C38 | `run std / test every_std_file_is_embedded ... ok` | pass |
| C39 | `run std / test every_index_item_is_declared ... ok` | pass |
| C40 | `run std / test every_item_but_the_intrinsics_has_a_body ... ok` | pass |
| C41 | `run std / test intrinsics_are_exactly_the_engine_table ... ok` | pass |
| C42 | `run std / test every_intrinsic_reads_a_str ... ok` | pass |
| C43 | `run std / test every_index_item_is_pub ... ok` | pass |
| C44 | `run std / test std_declares_no_core_name ... ok` | pass |
| C45 | `run std / test library::constants_have_the_values_of_the_standard ... ok` | pass |
| C46 | `run std / test root_forms_place_their_coefficient_form ... ok` | pass |
| C47 | `run std / test root_params_carry_a_where ... ok` | pass |
| C48 | `run std / test laplace_nd_has_state_signals_and_an_analog_block ... ok` | pass |
| C49 | `run std / test noise_table_is_noise_of_table_model ... ok` | pass |
| C50 | `run std / test pure_bodies_name_no_primitive ... ok` | pass |
| C51 | `run std / test tgate_places_two_tran ... ok` | pass |
| C52 | `run std / test a_std_item_resolves_by_its_single_name ... ok` | pass |
| C53 | `run std / test prelude_exports_equal_the_index ... ok` | pass |
| C54 | `run std / test a_std_path_names_the_same_declaration ... ok` | pass |
| C55 | `run std / test a_private_std_item_is_e0161 ... ok` | pass |
| C56 | `run std / test no_export_has_a_core_name ... ok` | pass |
| C57 | `run std / test bit_rise_resolves_into_std_values ... ok` | pass |
| C58 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C59 | `run std / test converters_resolve_into_std_convert ... ok` | pass |
| C60 | `run std / test monitors_resolve_into_std_monitor ... ok` | pass |
| C61 | `run std / test embedded_std_has_no_diagnostics ... ok` | pass |
| C62 | `run std / test std_has_no_unresolved_member ... ok` | pass |
| C63 | `run std / test embedded_std_passes_check ... ok` | pass |
| C64 | `run std / test a_replaced_std_without_an_item_is_e0161 ... ok` | pass |
| C65 | `run std / test transient_is_the_kind_and_tran_the_module ... ok` | pass |
| C66 | `run excerpts / test excerpts::every_part_seven_fence_is_in_its_file ... ok` | pass |
| C67 | `run excerpts / test excerpts::part_seven_examples_are_fragments ... ok` | pass |
| C68 | `run excerpts / test excerpts::the_forward_guard_covers_part_seven ... ok` | pass |
| C69 | `run excerpts / test a_missing_fence_is_named ... ok` | pass |
| C70 | `run excerpts / test a_fence_one_character_off_is_not_found ... ok` | pass |
| C71 | `run excerpts / test every_std_item_is_in_a_fence ... ok` | pass |
| C72 | `run excerpts / test every_std_behavior_block_is_in_a_fence ... ok` | pass |
| C73 | `run excerpts / test excerpts::prelude_items_outside_part_seven_are_shown_pub ... ok` | pass |
| C74 | `run excerpts / test a_missing_item_is_named ... ok` | pass |
| C75 | `run excerpts / test the_reverse_guard_covers_std ... ok` | pass |
| C76 | `run galleries / test gallery_fixtures_exist ... ok` | pass |
| C77 | `run galleries / test every_fixture_line_is_spec_text ... ok` | pass |
| C78 | `run galleries / test the_fixture_table_covers_every_gallery ... ok` | pass |
| C79 | `run galleries / test the_fixture_table_names_only_used_models ... ok` | pass |
| C80 | `run galleries / test every_gallery_builds_with_no_diagnostics ... ok` | pass |
| C81 | `run galleries / test every_gallery_passes_check ... ok` | pass |
| C82 | `run galleries / test no_gallery_has_an_unresolved_member ... ok` | pass |
| C83 | `run galleries / test every_gallery_references_its_std_items ... ok` | pass |
| C84 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C85 | `run galleries / test a_dirty_gallery_is_reported_by_fence ... ok` | pass |
| C86 | `run galleries / test galleries_fail_against_an_empty_prelude ... ok` | pass |
| C87 | `run galleries / test every_gallery_lists_a_std_item ... ok` | pass |
| C88 | `run resolve / test the_constants_are_not_builtin ... ok` | pass |
| C89 | `run resolve / test resolve::boltzmann_constant_resolves_to_std_constants ... ok` | pass |
| C90 | `run std / test library::transient_is_the_kind_and_tran_the_module ... ok` | pass |
| C91 | `run resolve / test the_core_rows_are_unchanged ... ok` | pass |
| C92 | `run resolve / test a_model_constant_hides_the_prelude_constant ... ok` | pass |
| C93 | `run std / test the_fixture_prelude_is_gone ... ok` | pass |
| C94 | `run std / test no_pom_test_was_removed ... ok` | pass |
| C95 | `run docs / test the_builtin_table_doc_has_no_const_row ... ok` | pass |
| C96 | `run docs / test resolution_doc_describes_intrinsics ... ok` | pass |
| C97 | `run docs / test resolution_doc_describes_the_supertrait_rule ... ok` | pass |
| C98 | `run docs / test members_doc_lists_the_blanket_step ... ok` | pass |
| C99 | `cargo test -p piperine-language --doc` | pass |
| C100 | `run std / test std_root_comment_names_the_namespaces ... ok` | pass |
| C101 | `run book / test the_book_source_is_in_docs_book ... ok` | pass |
| C102 | `run book / test book::build_python_writes_an_ignored_index ... ok` | pass |
| C103 | `run book / test the_core_std_chapter_follows_packages ... ok` | pass |
| C104 | `run book / test the_chapter_names_every_core_name ... ok` | pass |
| C105 | `run book / test the_chapter_has_a_part_per_namespace ... ok` | pass |
| C106 | `run book / test the_chapter_names_every_prelude_export ... ok` | pass |
| C107 | `run book / test the_chapter_explains_the_prelude_and_the_engine_items ... ok` | pass |
| C108 | `run book / test chapter_blocks_build_against_std ... ok` | pass |
| C109 | `run book / test every_msl_block_parses ... ok` | pass |
| C110 | `run book / test packages_and_cheatsheet_name_std ... ok` | pass |
| C111 | `run book / test the_book_has_at_least_40_msl_blocks ... ok` | pass |
| C112 | `run book / test a_missing_name_is_listed ... ok` | pass |
| C113 | `run book / test the_book_says_transient ... ok` | pass |
| Build | `cargo build -p piperine-language --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^(warning/error)')` | pass |

## Output

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.26s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run resolve` - exit 0

```
test resolve::use_self_with_alias_and_nesting ... ok
test resolve::boltzmann_constant_resolves_to_std_constants ... ok
test resolve::unknown_repr_member_is_e0161 ... ok
test resolve::two_visible_blankets_keep_declaration_order ... ok
test resolve::embedded_std_declares_no_core_name ... ok
test resolve::self_assoc_missing_everywhere_is_e0161 ... ok
test resolve::a_blanket_trait_out_of_scope_never_links ... ok
test resolve::embedded_std_builds_clean ... ok
test resolve::prelude_source_items_are_visible_everywhere ... ok
test resolve::catalogue_traits_and_types_resolve ... ok

test result: ok. 71 passed; 0 failed; 0 ignored; 0 measured; 224 filtered out; finished in 0.80s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run std` - exit 0

```
test library::pure_bodies_name_no_primitive ... ok
test library::root_params_carry_a_where ... ok
test library::std_root_comment_names_the_namespaces ... ok
test library::std_root_declares_its_namespaces ... ok
test library::std_declares_no_core_name ... ok
test library::std_has_no_unresolved_member ... ok
test library::tgate_places_two_tran ... ok
test library::the_index_lists_stay_honest ... ok
test library::transient_is_the_kind_and_tran_the_module ... ok
test library::no_generics_group_item_is_refused_because_generic ... ok

test result: ok. 42 passed; 0 failed; 0 ignored; 0 measured; 29 filtered out; finished in 5.38s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/std/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/9622a44f275d9fbd/out/std-9622a44f275d9fbd)
```

`Run excerpts` - exit 0

```
test excerpts::part_seven_examples_are_fragments ... ok
test excerpts::a_missing_item_is_named ... ok
test excerpts::the_reverse_guard_counts_only_valid_fences_by_whole_line ... ok
test excerpts::the_forward_guard_covers_part_seven ... ok
test excerpts::every_part_seven_fence_is_in_its_file ... ok
test excerpts::prelude_items_outside_part_seven_are_shown_pub ... ok
test excerpts::every_std_behavior_block_is_in_a_fence ... ok
test excerpts::the_reverse_guard_covers_std ... ok
test excerpts::every_std_item_is_in_a_fence ... ok
test excerpts::the_ahead_lists_hold_only_what_still_differs ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 59 filtered out; finished in 0.18s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/std/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/9622a44f275d9fbd/out/std-9622a44f275d9fbd)
```

`Run galleries` - exit 0

```
test galleries::the_fences_of_the_generic_library_are_checked ... ok
test galleries::a_dirty_gallery_is_reported_by_fence ... ok
test galleries::the_fences_composite_values_lifted_are_checked ... ok
test galleries::the_fences_generics_lifted_are_checked ... ok
test galleries::the_generic_module_fences_are_checked ... ok
test galleries::no_gallery_has_an_unresolved_member ... ok
test galleries::every_gallery_builds_with_no_diagnostics ... ok
test galleries::every_gallery_references_its_std_items ... ok
test galleries::every_gallery_passes_check ... ok
test galleries::the_gate_builds_20_fences ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 7.97s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/std/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/9622a44f275d9fbd/out/std-9622a44f275d9fbd)
```

`Run docs` - exit 0

```
test docs::the_pom_docs_that_wait_for_the_code_stay_honest ... ok
test docs::docs_describe_crates_and_no_prelude_sources ... ok
test docs::the_builtin_table_doc_has_no_const_row ... ok
test docs::every_production_is_mapped ... ok
test docs::every_code_the_pom_reports_is_documented ... ok
test docs::every_public_pom_type_has_a_heading ... ok
test docs::every_construct_is_mapped ... ok
test docs::msl_fences_parse_clean ... ok
test docs::every_reflection_method_is_documented ... ok
test docs::every_rust_looking_name_of_the_docs_is_declared ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 278 filtered out; finished in 0.34s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run book` - exit 0

```
test book::the_book_teaches_the_language_on_its_own_terms ... ok
/home/keslarek/Git/piperine-clarity/docs/book/index.html 888432
test book::build_python_writes_an_ignored_index ... ok
test book::the_chapter_names_every_core_name ... ok
test book::the_chapter_has_a_part_per_namespace ... ok
test book::packages_and_cheatsheet_name_std ... ok
test book::the_chapter_explains_the_prelude_and_the_engine_items ... ok
test book::the_chapter_names_every_prelude_export ... ok
test book::every_msl_block_parses ... ok
test book::chapter_blocks_build_against_std ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 1.92s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/spec_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/d156e94471890845/out/spec_structure-d156e94471890845)
```

`cargo test -p piperine-language --doc` - exit 0

```
test crates/piperine-language/src/pom/guide.rs - pom::guide::reflection (line 93) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::reflection (line 931) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::reflection (line 958) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::resolution (line 111) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::resolution (line 230) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::resolution (line 286) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::resolution (line 179) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::resolution (line 393) ... ok
test crates/piperine-language/src/pom/guide.rs - pom::guide::resolution (line 368) ... ok

test result: ok. 55 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.21s

all doctests ran in 4.80s; merged doctests compilation took 0.58s
    Finished `test` profile [unoptimized] target(s) in 0.06s
   Doc-tests piperine_language
```
