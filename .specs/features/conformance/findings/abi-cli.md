# Findings of the lane `abi-cli`

One section per finding: the item, the smallest program, what the rule says, what happens. No finding is a silent wrong value.

`crates/piperine-abi-conformance/fixtures/device.c` was written from `docs/abi/` alone. Every size and offset the text gives is a `_Static_assert` in it, and all of
them hold under `cc` 14.2 on x86-64, so no layout is left open by the text. Opened by the toolchain (an `extern "cosim"` module linking it), its default shape is read
whole, and a scratch copy with one discrete port and no other bound and reached the solve. What the text does leave open:

## ABI §1.6, §10 V1: the pointer of an empty list

- **Program**: `struct List empty = { NULL, 0, sizeof(struct Limit) };` in a shape with no limits.
- **Rule**: §1.6 says of a `Str` that "the pointer is never null" and says nothing of a `Bytes` or a `List`. V1 refuses a misaligned pointer, and null is aligned.
- **Seen**: by the source, `List::is_readable` takes a null pointer (not run). A C author's first choice is null, and the text does not say it is allowed.
- **Proposal**: "the pointer of an empty `List` or `Bytes` MAY be null". The fixture points at a static object, which either reading allows.

## ABI §2.5, §8.2: who refuses a value of a wrong size

- **Program**: `create` given 16 bytes for the parameter `conductance`, whose layout has 8.
- **Rule**: §2.5: "any other size is refused at `create`, and the refusal names the parameter and the sizes it would accept". §8.2 makes the size a precondition, which
  the caller owes. The device's author cannot tell whether `create` must check.
- **Seen**: the fixture checks and answers `FAULT` with the name and the size, which satisfies both.
- **Proposal**: say in §8.2 which side refuses.

## ABI §2.1: the type of `piperine_abi_1`

- **Rule**: "a function of no argument that returns a pointer to a `Library`". Its calling convention is not written, while the table of §8 gives `extern "C"` for the six others.
- **Seen**: the loader calls it as `extern "C"`.
- **Proposal**: add the row `extern "C" fn() -> *const Library` to the table of §8.

## ABI §8.2: `Created` on `FAULT`

- **Rule**: the postconditions speak of `OK` only. What `instance` and `shape` hold on `FAULT`, and whether the caller must destroy anything, is not written.
- **Seen**: the fixture gives null for both.
- **Proposal**: "on `FAULT` the caller reads neither field and destroys nothing".
