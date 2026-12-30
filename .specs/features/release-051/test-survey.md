# The twenty slowest tests of `piperine-api` (lane T, task T6)

**Status**: a list for the owner. No test was removed.

**Source of the times**: the hunt's cold run, module by module, at 300 % CPU
(`/var/tmp/hunt-notes-051/logs/session-cold.log`, 748 tests of the `session` target). A time is a test's wall time
while its neighbours ran beside it, so it ranks the tests and is not the cost of one alone. The twenty below are
all of the `session` target.

**Kinds**: *build* = the time is rustc building the test's designs (F6 makes the shared bodies hit); *size* = the
time is a large design or a large model that the behaviour needs; *twice* = another test holds the same behaviour.
None of the twenty is a long solve: none has a transient whose stop could be shortened, but for the eight F.* runs
of the gallery test, which stop at the last instant each one asserts. "Only holder" means that reading the tests of
the same subject and searching the test sources found no other; it is not a proof.

| # | s | Test (`crates/piperine-api/tests/session/`) | Kind | What it alone holds, or who holds it too |
| --- | --- | --- | --- | --- |
| 1 | 27.9 | `small_threads.rs` `a_chain_of_ten_thousand_lets_compiles_from_a_small_thread` | size | 10 000 `let`s from a small thread, in `analog`, a function and a module body. Its siblings hold constants, params and carriers, not `let`s. `let_chains.rs` uses 40 links and judges values |
| 2 | 18.7 | `gradient_corners.rs` `the_large_models_keep_their_numbers` | size, build | The gradient of the large SPICE models against a difference, on and off rest |
| 3 | 17.3 | `bound_dispatch.rs` `a_str_returned_by_a_function_is_read` | build | A `str` from a call in each position. Its `include_str(path())` row is near `a_const_path_is_read_by_include_str` (same file), where the path is a `const` and not a call: not the same rule |
| 4 | 17.2 | `bound_dispatch.rs` `a_forwarded_fn_parameter_reaches_an_adaptor_at_run_time` | build | Only holder |
| 5 | 15.5 | `bound_dispatch.rs` `a_closure_of_a_recursion_or_of_an_analog_block_writes_its_records` | build | `emit` through closures. Its neighbours hold records through bounds, methods and plain recursion |
| 6 | 15.4 | `small_threads.rs` `the_largest_module_of_the_spice_library_compiles_from_a_small_thread` | size | BSIMSOI 4 and HiSIM2 from a small thread. The Book builds the models, on a full thread |
| 7 | 14.6 | `galleries.rs` `proof02_ac2_feature_merges_buck_s_s1_3_3` | build | Every fence of Appendix F against hand-derived values; no other target runs them |
| 8 | 14.2 | `bound_dispatch.rs` `a_derived_equality_compares_each_part_through_its_own_impl_in_every_position` | build | Holds at run time what `piperine-language` `types_patterns/aggregates.rs` only types. `a_derive_over_a_part_with_a_written_impl_and_no_repr_runs` repeats its struct case; that one adds the part with no `Repr` |
| 9 | 13.8 | `bound_dispatch.rs` `an_operator_through_a_bound_runs_the_impl_the_instance_picks_in_every_position` | **twice (in part)** | See below |
| 10 | 12.2 | `gradients.rs` `the_width_of_a_bsim3v32_of_acm_0_is_written_and_has_a_gradient` | build | Only holder (§11 rule 3 under `acm` 0) |
| 11 | 12.2 | `bound_dispatch.rs` `self_in_a_generic_implementation_reads_the_item_of_the_instance` | build | `Self` under `impl<T>` per instance, and `E0161` |
| 12 | 12.1 | `bound_dispatch.rs` `self_in_a_generic_implementation_falls_to_a_trait_for_an_instance_no_inherent_item_covers` | build | The fall to rank 2 through `Self` |
| 13 | 12.0 | `instance_currents.rs` `the_current_of_two_terminals_is_what_enters_the_first_in_every_analysis` | build | Only holder: seven modules in four analyses |
| 14 | 11.7 | `bound_dispatch.rs` `a_recursion_through_a_function_value_in_analog_is_refused_by_code` | build | Recursion through a function item. `a_recursion_over_a_closure_gives_its_value_in_every_position` is over closures. **The name is wrong**: it asserts values, nothing is refused |
| 15 | 11.3 | `bound_dispatch.rs` `self_in_an_inherent_impl_reads_the_item_of_its_own_arguments` | build | `Self` in a concrete `impl G<f64>`; 11 is the generic `impl<T>` |
| 16 | 11.2 | `bound_dispatch.rs` `a_function_takes_a_range_or_an_iterator_in_every_position` | build | Only holder |
| 17 | 11.2 | `analog_reach.rs` `sm29_a_port_of_a_child_is_the_node_its_placement_connects_for_a_derivative` | build | Seventeen designs, one per way of naming the node; no other test derives against a port's node |
| 18 | 10.9 | `bound_dispatch.rs` `an_owner_with_arguments_and_no_inherent_item_reads_the_trait_implementation` | build | The fall to rank 2 from `G::<f64>::k` written at the call; 12 is the same rank read through `Self` |
| 19 | 10.6 | `instance_currents.rs` `the_current_of_a_source_with_a_waveform_is_the_one_its_load_draws` | build | The current of a source with a waveform |
| 20 | 10.4 | `bound_dispatch.rs` `a_recursion_that_emits_is_a_residual_function` | build | The residual function, `ddx` through it and the depth limit |

## Proposed removals

One, and it is not among the twenty:

- `bound_dispatch.rs` `an_operator_through_a_bound_runs_the_impl_of_a_struct_and_the_built_in_of_a_number`. The
  ordering of numbers through `T: PartialOrd` is held by number 9 above; a written `impl Neg` run by `-` in every
  position is held by `an_option_and_a_str_through_a_bound_and_a_unary_impl_run`. What only it holds is `-` through
  `T: Neg` itself (`negate`): move that one call into the latter test before removing it, or keep it. Saves one
  design of a few seconds.

No test of the twenty is a whole repeat of another. Their cost is building, so what shortens them is F6 (`bound_dispatch`
is 115 tests, each its own designs), not removals.
