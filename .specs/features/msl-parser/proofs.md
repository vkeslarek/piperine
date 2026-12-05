# msl-parser proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 28 pass, 2 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run lexer / test si_literal_scaled_value_and_raw_text ... ok` | pass |
| C2 | `run lexer / test malformed_si_literal_reports_e0902 ... ok` | pass |
| C3 | `run lexer / test dropped_token_class_reports_e0905 ... ok` | pass |
| C4 | `run lexer / test contribution_and_commit_operators_are_single_tokens ... ok` | pass |
| C5 | `run lexer / test lexer::keywords_reserved_versus_contextual ... ok` | pass |
| C6 | `run lexer / test doc_comments_are_tokens ... ok` | pass |
| C7 | `run lexer / test unterminated_comment_and_string_one_diagnostic ... ok` | pass |
| C8 | `run parser / test parser::every_production_parses_with_span ... ok` | pass |
| C9 | `run parser / test inherited_rust_forms_parse ... ok` | pass |
| C10 | `run corpus / test every_valid_spec_block_parses_clean ... ok` | pass |
| C11 | `run corpus / test every_compile_fail_block_diagnoses ... ok` | pass |
| C12 | `run parser / test contribution_commit_at_any_depth ... ok` | pass |
| C13 | `run parser / test parser::doc_comments_and_attributes_attach ... ok` | pass |
| C14 | `run errors / test parse_phase_rows_report_their_codes ... ok` | pass |
| C15 | `run errors / test every_parse_phase_row_has_a_fixture ... ok` | pass |
| C16 | `run errors / test diagnostic_has_code_message_label_help ... ok` | pass |
| C17 | `run errors / test multiple_errors_in_source_order_with_partial_ast ... ok` | pass |
| C18 | `run errors / test unexpected_token_names_found_and_expected ... ok` | pass |
| C19 | `run errors / test rendered_output_is_miette_graphical ... ok` | pass |
| C20 | `run errors / test depth_over_256_is_diagnostic_not_overflow ... ok` | pass |
| C28 | `run errors / test depth_limit_fits_8mib_stack_in_debug ... ok` | pass |
| C21 | `run print / test roundtrip_ast_equal_over_corpus ... ok` | pass |
| C22 | `run print / test print_is_idempotent_over_corpus ... ok` | pass |
| C23 | `run print / test print::printer_preserves_docs_and_attributes ... ok` | pass |
| C24 | `run errors / test empty_source_empty_file ... ok` | pass |
| C25 | `run lexer / test non_utf8_one_diagnostic ... ok` | pass |
| C26 | `run parser / test unknown_as_value_ok_as_name_e0908 ... ok` | **no test ran** |
| C27 | `run parser / test contextual_keywords_are_identifiers_outside_nature ... ok` | pass |
| Build | `cargo build -p piperine-language --all-targets 2>&1 / tee /dev/stderr / (! grep -qE '^warning')` | pass |
| Build | `cargo test -p piperine --test suite_hygiene` | **fail** - error: no test target named suite_hygiene in piperine package |

## Output

`Run lexer` - exit 0

```
test lexer::inherited_lexical_forms_tokenize ... ok
test lexer::invalid_string_escape_is_e0900 ... ok
test lexer::integer_literal_out_of_range_is_e0909 ... ok
test lexer::keywords_reserved_versus_contextual ... ok
test lexer::raw_identifier_of_an_added_keyword_is_an_identifier ... ok
test lexer::si_literal_scaled_value_and_raw_text ... ok
test lexer::malformed_si_literal_reports_e0902 ... ok
test lexer::non_utf8_one_diagnostic ... ok
test lexer::unterminated_comment_and_string_one_diagnostic ... ok
test lexer::literal_accessors_return_cooked_values ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 100 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```

`Run parser` - exit 0

```
test parser::function_pointer_types_parse ... ok
test parser::negative_literal_is_a_const_generic_argument ... ok
test parser::param_block_and_template_shorthand_keep_their_form ... ok
test parser::docs_and_attributes_attach_to_hardware_items ... ok
test parser::contribution_commit_at_any_depth ... ok
test parser::inherited_rust_forms_parse_items ... ok
test parser::unknown_is_an_ordinary_name ... ok
test parser::inherited_rust_forms_parse ... ok
test parser::inherited_rust_forms_parse_expressions ... ok
test parser::every_production_parses_with_span ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 97 filtered out; finished in 0.04s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```

`Run corpus` - exit 0

```
running 2 tests
test corpus::every_compile_fail_block_diagnoses ... ok
test corpus::every_valid_spec_block_parses_clean ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 112 filtered out; finished in 0.23s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```

`Run errors` - exit 0

```
test errors::statements_of_the_wrong_block_kind_report_e0404 ... ok
test errors::parse_phase_rows_report_their_codes ... ok
test errors::removed_rust_forms_report_targeted_messages ... ok
test errors::nesting_without_delimiters_is_also_bounded ... ok
test errors::flat_chain_past_4096_links_is_e0910 ... ok
test errors::depth_over_256_is_diagnostic_not_overflow ... ok
test errors::depth_limit_fits_8mib_stack_in_debug ... ok
test errors::comparison_lists_are_not_nesting ... ok
test errors::flat_chains_up_to_4096_links_are_not_nesting ... ok
test errors::flat_chains_survive_a_default_2_mib_thread ... ok

test result: ok. 51 passed; 0 failed; 0 ignored; 0 measured; 63 filtered out; finished in 2.27s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```

`Run print` - exit 0

```
test print::block_doc_comments_are_kept ... ok
test print::statement_and_hardware_docs_round_trip ... ok
test print::field_shorthand_prints_as_written ... ok
test print::raw_strings_print_as_written ... ok
test print::string_literals_are_printed_verbatim ... ok
test print::printer_preserves_docs_and_attributes ... ok
test print::the_printer_and_the_object_model_hold_no_removed_form ... ok
test print::roundtrip_ast_equal_over_corpus ... ok
test print::print_is_idempotent_over_corpus ... ok
test print::long_chains_print_without_overflow ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 102 filtered out; finished in 1.15s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```
