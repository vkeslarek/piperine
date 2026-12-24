# Questions on the text, for the user

The specification or the ABI document contradicts itself, or is silent, in each of these. No code changes for them and none is in `GAPS.md`. "Page" is the
number of the question on the amendments page the user already has, where the proposal is written out.

## Six tests stay red until these five are answered

| # | Page | The text | What the binary does | Proposal |
| --- | --- | --- | --- | --- |
| 1 | 3 | §1.4.7 lets a `let` name a node chosen by the run; the row `E0133` of Part I refuses it | refuses, `E0133` | accept: a read makes no structure |
| 2 | 33 | §3.2.18 gives `E0161` to a method by the dot with no candidate left; the row `E0180` covers an argument that does not unify | `E0180` | see the page |
| 3 | 29 | §8.1.2 and §9 rule 4: a param read by an initial value alone is not structural; B.2.1 row 10 fixes that value at the stage `param` | a `dc` sweep of it is refused, `E0803` | keep the rule and repair the compiler |
| 4 | 53 | §14.2.3: "the result of any other instance are constant", against "No form yields a silent 0" of the same rule and §8.3.16 | the tangent passes through the instance | keep the compiler, amend the sentence ; decided 2026-12-24 by delegation. The red check `14.2.3 instance` is not of this question: it is finding 94 |
| 5 | 56 | the tables of D.5 and F.2 make `ac` and `noise` at a transient's last instant singular; Part V §16.4 rule 2 solves no point there | gives a solution | the tables follow §16.4 rule 2, and the two tests with them ; decided 2026-12-24 by delegation, as proposed |

## Changes what a model or a host sees

| # | Page | The question |
| --- | --- | --- |
| 6 | 57 | §14 rules 3a and 5 allow a call of `delay`, `convolve`, `limit`, `ac_stim` or `bound_step` in a closure called through its value; it is refused (`P0001`, L122). Keep the refusal, or build it? |
| 7 | 58 | §11 rule 12: is `ac_stim` or `bound_step` in a loop of unknown count `E0416`, as a contribution is, or allowed? Refused today (`P0001`, L123) |
| 8 | 59 | §8.2.8: may a parent read an operand of a module a child places (`r.h.x`) where it reads a flow? Refused today (`E0353`, L125) |
| 9 | 66 | §16.4 says `transition` keeps its value in an analysis at a last instant; `std` follows the input when there is no rise time. Proposal: the table says "with a rise or fall time above 0" |
| 10 | 60 | §22.1.7 has no row for a period under one tick: `every(4n, 1e-17)` fires once today |
| 11 | 68 | may a `bound_step` read a `noise`, which is 0 outside a noise analysis? |
| 12 | 43 | a `ddt` that only the host prints is tested for truncation, so printing it moves the steps |
| 13 | 44 | a printed body `let` that panics fails the run, though one nothing reads is not evaluated |
| 14 | 8 | `zi_nd` with `den: []`: §22.2.12 writes `ys[0]` against its own example |
| 15 | 9 | does a param block count as arguments for inference (§3.8.7, §8.4.3)? |
| 16 | 10 | arrays and tuples have `encode` and `decode` (§2 against §22) |
| 17 | 11 | `now()` in a closure: §22.13 rule 14 gives `E0323`, B.2.1 gives `E0321` |
| 18 | 30 | an `emit` in a guard: B.2.1 row 22 against §13 rule 2 and §19 rule 10 |
| 19 | 31 | note 8.2/2 against §8.2.8: a parent reads a `pub` item of an instance with a result |
| 20 | 45 | may an inherent method be called by a primitive's path, `f64::sqrt(2.0)`? |
| 21 | 49 | an open range `0u8..` for a parameter `Range<T>`: refused only where a bound is needed |
| 22 | 71 | §8.4.5: `Fn(P)` has no syntax to say that a port is `out`, though the rule matches directions |
| 23 | 65 | §14.2.1: a closure or a recursion that holds a `ddx`, called through a local, is accepted; the rule reads as `E0416` or `E0126` |
| 61 | 61 | §7 rule 10: does the default of a bundle field hold when a port drives the field? (defect 85) |

## Wording alone

| # | Page | The question |
| --- | --- | --- |
| 24 | 18 | B.2.2 rule 2 against the paragraph under B.2.1: `ddx` in a body `let` |
| 25 | 19 | B.3.3 item 12 against §8.1.7: `= expr` on an `in` port |
| 26 | 20 | B.3.7 rule 11 against B.3.2 and §12 rule 2: `signal` in a `digital` block |
| 27 | 21 | §22.6.1 rule 5 (`log`) against §19 rule 2 (`sim`) |
| 28 | 22 | §3.3.6 (`E0180`) against the table of §11 (`E0417`) for a `Logic` on the right of `+>` |
| 29 | 12 | a false `where` after the port list: `E0304` (§8 table) or `E0317` (§8.1.1) |
| 30 | 24 | §8.2.14 names `E0180` at the pattern; the fix added it |
| 31 | 34 | F.1/w10: the microsteps of a crossing a jump makes, against §15.2 rule 4 |
| 32 | 35 | §8.1.2 does not name the bound of a range, which B.2.1 row 1 marks |
| 33 | 36 | the bits of a NaN: P3.10 and C.2.4 against §1.1.8 and G.69 |
| 34 | 37 | §22: `MIN = 1 << (N - 1)` does not hold for `i1` |
| 35 | 38 | §22.2.10: the printed `slew` uses `inf` for a side left out, and warns |
| 36 | 39 | a range of an array at an `in`, `out`, node or resolved port |
| 37 | 40 | 23.1/W8: does the instant a request was made from count as the next one? |
| 38 | 48 | the code of `derive(Default)` on an enum |
| 39 | 50 | the `abstol` of the row `rate(y) +> residual`: §22.2.1 and §22.2.8 against §17.1 rule 2 |
| 40 | 51 | the note of §4 rule 11 against the rule |
| 41 | 52 | §8.2.8 (`E0188`) against B.2.1 row 8 (`E0321`) for a bound param value |
| 42 | 64 | §13 rule 22 ("true exactly at the instants that crossing is located") against Part V §15: a read in `settle` is false |
| 43 | 63 | §21 says a stream is one for the design; the host's metadata lists one for each instance pin |
| 44 | 67 | may `impl Neg for UInt<N>` be printed in §22.7? §1.5.2 and §1.5.20 give the operator, §22.7 lists `Int` and floats |
| 45 | 69 | C.2.1 has a new row, the parts of one type, which bounds a generic recursion (211389154): to be confirmed |
| 46 | 23 | the codes of `derive(Eq)` over a float field and of `sum` over a type without `Add` |
| 47 | 25 | a reference stored in an array: `E0112` or `E0133` (§3.1.5) |
| 48 | 26 | are the constants of a nature no design uses judged (`E0204`, §4)? |
| 49 | 27 | which token a diagnostic points at (§0.3 rule 4) |
| 50 | 28 | `piperine run` leaves with code 0 after a failed `require` |
| 51 | 41 | the code of a param block on a function call (B.3.3 item 9) |
| 52 | 42 | `P0010` for a `fourier` that `finish` ends in the first period |

## The ABI document

| # | Page | The question |
| --- | --- | --- |
| 53 | 13 | may the pointer of an empty `List` or `Bytes` be null (§1.6, V1)? |
| 54 | 14 | who refuses a parameter value of another size (§2.5, §8.2)? |
| 55 | 15 | may a function leave a write buffer as it was (§8.4)? |
| 56 | 16 | what `Created` holds on `FAULT` (§8.2) |
| 57 | 17 | the calling convention of `piperine_abi_1` (§2.1) |
| 58 | 32 | §6.6 rule 4 against §7.2: when a function that writes only traces runs |
| 59 | 46 | may a device write its own parameter (§5.2)? |
| 60 | 47 | Annex D: what a landing is; the wording is proposed on the page |
