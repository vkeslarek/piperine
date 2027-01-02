# Texts of the specification still to be read by the user

Main keeps its specification free of review marks (`spec-closure/para-revisao.md`), so the join took the toolkit's out
of `docs/spec/` and lists them here. None is approved: the questions and proposals are in `review.md`.

| Where | What is to be read |
| --- | --- |
| Part III §8.5.18 | a firmware's `static` values at each start, and the limits of that (`review.md` 7a, 7b) |
| Part VII §22.15 | `std::mcu`, rewritten (`review.md` 8) |
| Part VII §22.16 | `std::bus`, new (`review.md` 9) |
| Spec index | the row of `Mcu` and `McuIo` |

## One question for each (T70)

| `review.md` | Question |
| --- | --- |
| 1 to 6, 10, 11 | Keep each text as it is? The code does what each says. (No mark is left in `docs/`.) |
| 7b | Is it fine that each start of a firmware runs in a copy of its library, with the two limits the row names? |
| 8b | `std::mcu` as rewritten, now without the ESP32 module: read and keep? |
| 9 | `std::bus`, new in §22.16: read and keep? |
| A1 | Close: the error type it amended is gone? |
| A2 to A6 | Keep each behaviour as the code has it? |
| A7 | Keep that a firmware that spins without calling the chip holds a core until the process ends, unless `isolated: true`? |
