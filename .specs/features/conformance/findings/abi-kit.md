# Findings of the lane `abi-kit`

One section per finding: the item, the smallest program, what the rule says, what happens. The case stays as the rule says. No finding is a silent wrong value. Findings 1 to 5 were read in the code and the text; none was seen in a run.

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

## 5. Parts of two rules that no test shows (§9.4, V7) — low

- §9.4: before a host write is accepted, **every where condition of every instance** is read. The tests write a parameter of the very instance whose condition fails. The code reads all of them (`first_false_check` in `crates/piperine-digital-solver/src/engine.rs`); nothing would fail if it read one instance's alone.
- V7(b): a tolerance or bound of a term, or of a crossing, that names a pin without a real at byte 0 is refused. The planted cases are a term's `state_tolerance` and `compaction_absolute_tolerance`; `maximum_delay`, `compaction_relative_tolerance` and the two tolerances of a crossing have none.
- Ledger: the rows 9.4 and V7 say so in their notes.
- Wants: one test in `crates/piperine-digital-solver/tests/engine/host.rs` with a net shared by two instances, and four more planted cases in `crates/piperine-abi/tests/contract/validate.rs`. The lane owns neither file.
