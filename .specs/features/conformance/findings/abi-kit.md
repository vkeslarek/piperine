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

## 3. What the caller hides of a failure message (§8.1.4) — low

- Rule: `length` is at most 248, the text is UTF-8, and the message is written only with `FAULT` or `RESHAPE`.
- Seen: `RawFailureMessage::text` cuts `length` at 248 and replaces what is no UTF-8, and `DeviceHandle` drops the message of an `OK`. Through `DeviceHandle` the kit sees a bad text and neither of the other two.
- Wants: nothing of the device. To judge the whole rule the caller would have to hand out the raw message.

## 4. A write the function leaves as it was (§8.4) — text

- Rule: "A write buffer holds the bytes that the last call left in it, or the present state of the facet for a pin", and "the writes MUST depend only on the bytes read".
- The text does not say whether a function may leave a buffer untouched. If it may, its result is what the caller left there, which it did not read.
- The kit gives every call zeroed write buffers, so a function that leaves one untouched passes and is not reported.
- Wants: one sentence in the text.

## 5. Parts of rules that no test shows — low

None is known to be wrong. For each, the row of the ledger says in its note that the part is open. The lane owns none of the files where the tests belong.

| Item | The part with no test | Where the test belongs |
| --- | --- | --- |
| 1.7 | a tag of more than 64 levels (`U64`, `count` 2, the low word first); the zero leaves of the variants a record does not hold | `piperine-plan/tests/shape/composite_shape.rs`; `piperine-api/tests/records/records.rs` |
| 4.1 | `flow_tolerance` tightens the tolerance of a branch unknown: only the tolerance of a node is read by a test | `piperine-solver/tests/host/bind.rs` |
| 4.2 | a shared net has a flag when any one pin sets it; it takes the initial value of the first pin that has one and is no parameter | `piperine-solver/tests/host/bind.rs` |
| 5.1 | a port left unconnected has a net of its own (`BindPort::Open` is used by no test) | `piperine-solver/tests/host/bind.rs` |
| 5.3 | `TEMPERATURE_GIVEN` true and false: the runs with no `temp` read 300.15 K, which is also the value of a model that ignores the net; the field `known` left at 0 for an absent optional parameter, read by itself | `piperine-solver/tests/transient/operating_point.rs` |
| 6.2 | in a small-signal analysis x̂ = x | `piperine-analog-solver/tests/assembly/assembly_small_signal.rs` |
| 6.3 | a strength that no function writes is 0 | the same file |
| 8.6 | a refused commit fails the reaction even when the device ignores the status: the only device with a bad commit (`Rogue`) returns the status it got | `piperine-digital-solver/tests/engine/reactions.rs`, with a device that returns `OK` |
| 9.4 | **every where condition of every instance** is read: the tests write a parameter of the very instance whose condition fails. The code reads all (`first_false_check` in `piperine-digital-solver/src/engine.rs`) | `piperine-digital-solver/tests/engine/host.rs` |
| 9.5 | a delay or a limit that is not finite | `piperine-analog-solver/tests/assembly/assembly_eval.rs` |
| V7(b) | `maximum_delay`, `compaction_relative_tolerance` and the two tolerances of a crossing that name a pin without a real at byte 0. The planted cases are `state_tolerance` and `compaction_absolute_tolerance` | `piperine-abi/tests/contract/validate.rs` |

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

## 8. The layout test reads one constant wrong — a red test

- `layout::every_constant_has_the_value_of_the_specification` of `piperine-abi/contract` fails, on this branch and on its base. Row 1.2 cites it.
- Cause: `ConstantReader::sentence_group` (`crates/piperine-abi/tests/contract/specification_tables.rs`) takes every number after a name in backticks, so "the size and alignment of a `U32` (1.7)" in §1.6 gives `U32` = 17. The text and the constant are right.
- Wants: the reader keeps the first value of a name, or reads only a number that follows the name at once. The lane does not own the file.
