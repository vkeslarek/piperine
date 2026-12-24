# Findings of the lane `abi-kit`

One section per finding: the item, the smallest program, what the rule says, what happens. The case stays as the rule says. No finding is a silent wrong value. Findings 1 to 7 were read in the code and the text; finding 8 was seen in a run.

## 1. No test held the size checks of a frame (§8.1.5, §11.2) — closed

- Rule: a reader does not read a field at or beyond `size`; a frame too small for the reader is answered `FAULT` (chapter 10, the paragraph after the table).
- Code: `crates/piperine-abi/src/thunk.rs` checks `size` of a function frame, of a reaction frame and of a commit queue. No test gave one of the three a smaller `size`.
- Closed by `crates/piperine-abi/tests/thunks/frame_size.rs`: three tests, one per struct, each with the whole size, four or three short ones and a longer one. A short frame is a `FAULT` with no message, a short queue one that names its size, and the device never runs. Rows 8.1.5 and 11.2 cite them.

## 2. Who refuses a parameter value of another size (§2.5, §8.2) — text

- §2.5: "Any other size is refused at `create`, and the refusal names the parameter and the sizes it would accept". §8.2 makes the size a precondition of `create`, so a caller that breaks it may expect nothing of the device.
- Seen: the Rust thunk refuses (`core04_ac2_device_gives_array_parameter_one_value_per`). `DeviceHandle::create` does not check, so a device in C gets the bytes as they are.
- The kit therefore never gives a value of another size: a device cannot be blamed for it under §8.2.
- Wants: one sentence in the text. If the device must refuse, §8.2 loses the precondition and the kit gains a check.

## 3. What the caller hid of a failure message (§8.1.4) — closed

- Rule: `length` is at most 248, the text is UTF-8, and the message is written only with `FAULT` or `RESHAPE`.
- Was: `RawFailureMessage::text` cut `length` at 248 and replaced what is no UTF-8, and `DeviceHandle` dropped the message of an `OK`. The kit saw a bad text and neither of the other two.
- Now the caller hands out the message as the device wrote it: `FunctionCall::run_with_message`, `ReactionCall::run_with_message`, `DeviceHandle::create_with_message`. A run goes on as before with a bad device, and its error text says that the message was cut or is not UTF-8. A message left with `OK` changes nothing of a run and is not told there.
- The kit judges the three parts for each function, each reaction and `create`. Four switches of `fixtures/device.c` break them: `BREAK_MESSAGE`, `BREAK_LENGTH`, `BREAK_SUCCESS`, `BREAK_CREATED`.
- Not seen by the kit: bytes a device writes into `text` while it leaves `code` and `length` at 0, which the rule leaves undefined for a reader; and the message of an irreversible reaction, which is called once, by the check of §8.5.

## 4. A write the function leaves as it was (§8.4) — text

- Rule: "A write buffer holds the bytes that the last call left in it, or the present state of the facet for a pin", and "the writes MUST depend only on the bytes read".
- The text does not say whether a function may leave a buffer untouched. If it may, its result is what the caller left there, which it did not read.
- The kit gives every call zeroed write buffers, so a function that leaves one untouched passes and is not reported.
- Wants: one sentence in the text.

## 5. Parts of rules that no test shows — closed

None was known to be wrong. Each part has its test now, and the row of the ledger cites it:

| Item | The part | The test |
| --- | --- | --- |
| 1.7 | a tag of more than 64 levels: `U64`, `count` 2, the low word first | `piperine-plan`, `composite_shape::a_tag_of_more_than_64_levels_is_two_words_with_the_low_one_first` |
| 1.7 | the zero leaves of the variants a value does not hold, in a constant and in the bytes of a record | `composite_shape::the_leaves_of_the_variants_a_value_does_not_hold_are_zero`; `piperine-api`, `records::the_leaves_of_the_variants_a_record_does_not_hold_are_zero` |
| 4.1 | `flow_tolerance` on a branch unknown | `piperine-solver`, `bind::a_flow_tolerance_tightens_the_branch_unknown_of_its_pin` |
| 4.2 | the flags and the first initial value of a shared net | `bind::a_shared_net_has_every_flag_of_its_pins_and_the_first_initial_value` |
| 5.1 | a port left unconnected | `bind::a_port_left_unconnected_has_a_net_of_its_own` |
| 5.3 | `TEMPERATURE_GIVEN` true and false; `known` 1 and 0 | `operating_point::the_temperature_is_given_only_when_the_run_sets_it`, `operating_point::a_session_parameter_says_whether_the_session_gave_it` |
| 6.2 | x̂ = x in a small-signal analysis | `piperine-analog-solver`, `assembly_small_signal::a_limit_is_not_limited_in_a_small_signal_sweep` |
| 6.3 | a strength that no function writes | `assembly_small_signal::a_strength_no_function_writes_is_zero` |
| 8.6 | a refused commit whose status the device ignores | `piperine-digital-solver`, `reactions::a_refused_commit_fails_the_reaction_that_ignores_it` |
| 9.4 | every where condition of every instance | `host::a_write_is_judged_by_every_where_condition_of_every_instance` |
| 9.5 | a proposed value that is not finite | `assembly_eval::a_proposed_value_that_is_not_finite_names_instance_entry_and_origin` |
| 9.5 | a delay and a limit that are not finite | `assembly_eval::a_delay_and_a_limit_that_are_not_finite_name_instance_entry_and_origin` |
| V7(b) | the two other bounds of a term, the two tolerances of a crossing | `piperine-abi`, `validate::each_bound_that_names_a_pin_without_a_real_is_refused_by_its_field` |

The lane ran the last one. The others were only type-checked: the lane may not build their crates.

## 6. A device may write its own parameter (§5.2) — low

- Rule: "The host writes a parameter by name; nothing else writes it".
- Seen in the code: neither the validation of a shape (chapter 10 has no such case) nor bind refuses a function write or a commit site whose target is a pin of linkage `PARAMETER`. `shadow_together` in `piperine-digital-solver/src/engine.rs` then leaves a host write of such a net out of the where conditions, because the net's writer is not the host.
- The compiler makes no such device; one written by hand can. No run was made.
- Wants: a case in chapter 10 (V8 speaks of access by aspect, not by linkage), then the check in `Validator`. The text is the user's.

## 7. When a function that writes only traces is called (§6.6 rule 4, §7.2) — text

- §6.6 rule 4: such a function "is called at every iteration, as one that writes nothing is (7.2)". §7.2 calls a function when the bytes it reads differ from those of its last call.
- Seen: one call for equal reads, as §7.2 says (`a_function_that_writes_only_traces_is_called_once_for_what_it_reads`).
- The first half of the rule, that a trace beside another write causes no call, has no test that would fail.
- Wants: one sentence, for example "is called in every iteration in which the bytes it reads differ". The code stays.

## 8. The layout test read one constant wrong — closed

- `layout::every_constant_has_the_value_of_the_specification` of `piperine-abi/contract` failed: `ConstantReader::sentence_group` took every number after a name in backticks, so "the size and alignment of a `U32` (1.7)" in §1.6 gave `U32` = 17. The text and the constant are right.
- Closed: the value of a constant is the number written directly after its name (`crates/piperine-abi/tests/contract/specification_tables.rs`).
