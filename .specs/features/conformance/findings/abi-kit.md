# Findings of the lane `abi-kit`

One section per finding: the item, the smallest program, what the rule says, what happens. The case stays as the rule says. No finding is a silent wrong value. Findings 1 to 4 were read in the code and the text; none was seen in a run.

## 1. No test holds the size checks of a frame (§8.1.5, §11.2) — low

- Rule: a reader does not read a field at or beyond `size`; a frame too small for the reader is answered `FAULT` (chapter 10, the paragraph after the table).
- Code: `crates/piperine-abi/src/thunk.rs` checks `size` of a function frame, of a reaction frame and of a commit queue (lines 330, 377 and 401).
- Seen: no test of the workspace gives one of the three a smaller `size`. The checks may be right; nothing would fail if they were taken out.
- Ledger: 8.1.5 cites 11.2, whose row proves the list and the library alone and says so in its note.
- Wants: a test in `crates/piperine-abi/tests/thunks/` that builds the three frames short. It needs `unsafe`, and the lane does not own that folder.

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
