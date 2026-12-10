# Conformance scan: divergences

The decision list of the scan of 2026-12-10 (`report.md` has the method and the counts). One entry per divergence between the specification (`docs/spec/`, `docs/abi/`, the Book) and the code at `49eb5ea95`, ordered by severity tier, then by spec part. Nothing here is fixed: each entry gives options and a recommendation for the user and the orchestrator to decide. Contradictions inside the specification are in `self_contradictions.md`; an entry that is both a divergence and a contradiction is listed in both.

Each entry keeps the id of the finding it came from (`p3-1` is finding 1 of the Part III scan; `parts/<tag>.md` has that scan's coverage). Probe sources are quoted inline; the probe files were throwaway and are not in the repository. Every tier 1 entry was run again by the orchestrating agent after the scan (see `report.md`).

## Tiers

| Tier | Meaning | Entries |
| --- | --- | --- |
| 1 | wrong result (silent) | CD-1 to CD-13 (13) |
| 2 | internal error or late failure | CD-14 to CD-24 (11) |
| 3 | accepts what the specification forbids | CD-25 to CD-45 (21) |
| 4 | missing feature (refused though the specification allows it) | CD-46 to CD-79 (34) |
| 5 | wrong diagnostic | CD-80 to CD-101 (22) |
| 6 | wording only (specification against code) | CD-102 to CD-120 (19) |
| 7 | wording only (Book against specification) | CD-121 to CD-148 (28) |

## Index

| # | Tier | Divergence | Recommendation | Owner |
| --- | --- | --- | --- | --- |
| CD-1 | 1 | `place op= value` evaluates the place twice (an index with an effect runs twice, and the read and the write hit different elements) | (a), plus a parity test with an effectful index. | spec-closure |
| CD-2 | 1 | a generic over `N: Nature` is not checked at its instantiation: a flow probe on a flowless nature reads 0, a flow contribution is accepted | (a); (b) as a stopgap is still better than a silent 0. | spec-closure |
| CD-3 | 1 | a parent reads a `pub let` whose generation arm was not elaborated, and gets a value | (a). | spec-closure |
| CD-4 | 1 | commits of two reactions to one carrier are ordered by statement index, not by reaction order | (a), with a test of two reactions of unequal length. | conformance (code) + ABI §9.2 text |
| CD-5 | 1 | the operating point solves before the definitions settle: a spurious `cross` fires and one round is spent | (a); it is what steps 2-3 say and it removes the wasted round. | conformance |
| CD-6 | 1 | a `dc` sweep restarts the discrete side at every point (state does not carry, `init()` fires each point, settle commits do not land) | (a). | conformance |
| CD-7 | 1 | a hold on a node driven by a potential source is not singular; the hold overrides the source at t = 0 | (a), cheapest that keeps the clamp. | conformance |
| CD-8 | 1 | an instant that the tick clamp moves to the next tick runs on a solution up to one tick earlier (visible with a coarse `--resolution`) | (a). | conformance |
| CD-9 | 1 | `at(x)` with `x` equal to the current time fires in `op` and `dc` | (a). | conformance |
| CD-10 | 1 | a `cover` that is not hit fails the run | (a). | conformance |
| CD-11 | 1 | an instance placed inside an expression has no `<module>#<k>` path: its stream, records and params fall into the parent | (a); (b) at once as the loud interim. | conformance |
| CD-12 | 1 | `clamp` of a NaN `f64` returns the lower bound (H.2 rule 4; D.1 "Failure modes") | (a). | spec-closure |
| CD-13 | 1 | a host `--param` that breaks the `where` of a param no device pin holds is accepted | (a). | host-iii (GAPS H5 cluster, `set` and params) |
| CD-14 | 2 | a method called with a dot does not get the call rule of §3.2 for an `Option` parameter (internal error P0004) | (a). | spec-closure |
| CD-15 | 2 | float `%` is not implemented: `f64` is refused by `P0001`, `f32`/`f16`/`f128` reach an internal error `P0004` | (b) at once (the `P0004` is a fail-loud breach), (a) as the fix. | spec-closure |
| CD-16 | 2 | `<`, `<=`, `>`, `>=` on `bool` and `str` are `E0180`; on `Option<bool>` an internal error; `() == ()` is `P0001` | (a) for `bool` (cheap, and derived `PartialOrd` of a struct with a `bool` field already implies it); decide `str`/`()` with the user. | spec-closure |
| CD-17 | 2 | a wide integer (more than 64 bits) as an index or a const shift amount fails | (a); it is one conversion in each place. | spec-closure |
| CD-18 | 2 | two traits that give one type a function of the same name cannot be built (transpiler refusal, no GAPS row) | (a). | spec-closure |
| CD-19 | 2 | the result of `limit` read in a reaction is an internal error (P0004) | (a): the rule is one line and the value is defined. | spec-closure |
| CD-20 | 2 | an `at` whose argument is a continuous value input is P0004, not E0442 | (a). | spec-closure |
| CD-21 | 2 | `E0452` and `E0458` miss a `convolve` result and an element of an array of carriers | (a). | spice-models (before phase 10; `convolve` and `delay` deny-lists) |
| CD-22 | 2 | a stream name with a dot reaches another instance's stream: no `E0605`, a bind failure with no code, or a record under the wrong instance | (a). | spec-closure |
| CD-23 | 2 | printing a param whose type is not a scalar fails with an internal message | (a). | host-analyses (GAPS H4 neighbour) |
| CD-24 | 2 | a whole-array read of `DISCRETE_PIN_CHANGED` is one byte and receives a byte of the view struct | (b): the view already answers `CHANGED` per element, so a third whole read adds nothing. | new (ABI follow-up), or spec-closure |
| CD-25 | 3 | private struct fields and private `impl` items are readable from anywhere, other crates included | (a). | spec-closure |
| CD-26 | 3 | `const fn` has no meaning: a const expression calls any function, and a `const fn` body is not held to §3.9.3 | decide (b) or (a) explicitly; today the keyword is decoration. | spec-closure |
| CD-27 | 3 | an inherent `impl` is accepted in a crate that does not declare the type, and on the built-in types | (a). | spec-closure |
| CD-28 | 3 | a named argument in a call through a closure or a function value is accepted and its name ignored | (a). | spec-closure |
| CD-29 | 3 | several definition errors are reported only when the item is used | (a). | spec-closure |
| CD-30 | 3 | a trait method is found by `x.f()` without the trait being in scope | user decision; (b) is the cheap consistent one. | spec-closure |
| CD-31 | 3 | `impl Nature for T` / `impl Fn for T` and a repeated generic name are accepted | (a). | spec-closure |
| CD-32 | 3 | `= value` on an `in` port: §8.1.7 forbids it, §23.1 rule 9 uses it, the code accepts it on every `in` port and ignores it below the top | (a) plus the diagnostic on a connected `in` port. | spec-closure (user decides the rule) |
| CD-33 | 3 | an alias may target a core primitive | (a). | spice-models (`alias`) |
| CD-34 | 3 | the values of an alias block are checked only when a placement uses them | (a). | spice-models (`alias`) |
| CD-35 | 3 | an alias in the type position of an `impl`, and generic arguments nobody checks | (a). | spice-models (`alias`) |
| CD-36 | 3 | two `impl`s of one operator trait for one type and one `Rhs` are accepted when one of them leaves the arguments to their defaults | (a). | spec-closure |
| CD-37 | 3 | `cross` and `at` placed in a `fn` body are accepted | (a), unless the std library relies on it (grep `std/` for a `fn .. -> Event` that calls `cross` or `at` before deciding). | spec-closure |
| CD-38 | 3 | `ddt` and `delay` placed in a definition or an `in` argument are accepted | (a). | spec-closure |
| CD-39 | 3 | upper-case radix prefixes `0X`, `0O`, `0B` are accepted | (a): drop the three upper-case arms. | spec-closure |
| CD-40 | 3 | a prefixed literal with no digit (`0x_`, `0b_`, `0o__`) is accepted as 0 | (a). | spec-closure |
| CD-41 | 3 | `\u{...}` takes more than six digits and a leading underscore | (a). | spec-closure |
| CD-42 | 3 | value forms no production derives are accepted: `(,)`, `1..=`, `S { a, .., }` | (a). | spec-closure |
| CD-43 | 3 | hardware forms no production derives are accepted | (a). | spec-closure |
| CD-44 | 3 | an attribute's shape is not checked: `#[doc("x")]`, `#[doc]`, `#[derive = "Repr"]`, `#[repr = "u8"]` | (a). | spec-closure |
| CD-45 | 3 | a second writer of a crossing, an operating-point variable, a limit or a delay is accepted, last one wins | (a). | new (ABI follow-up), or spec-closure |
| CD-46 | 4 | an exhaustive `match` over an integer wider than 126 bits needs a `_` | (a); `u128`/`i128` are named types of §1. | spec-closure |
| CD-47 | 4 | `encode`/`decode` do not resolve on a concrete type, only through a generic `T: Repr` | (a); the hand-written `impl Repr` of §2 rule 2 (one-hot, Gray) cannot be written over its fields without it. | spec-closure |
| CD-48 | 4 | a plain enum's explicit discriminants must fit `ceil(log2(V))` bits; negative ones and `#[repr(uN)]` with N > 64 are `P0001` | ask the user; (b) is the cheapest consistent text, (a) matches §1.3.7 as written. | spec-closure |
| CD-49 | 4 | inference from uses (§1.4.4) works for an integer literal only: `None`, `[]` and a float literal do not wait for their uses | (b) is the cheapest consistent option if the user accepts annotating; otherwise (a). | spec-closure |
| CD-50 | 4 | `_` as a type is refused where §1.2.12 allows it, and is `P0001` where it is forbidden | (a) for the `E0181` half now (a code swap), (b) for the rest. | spec-closure (Unswept sweep) |
| CD-51 | 4 | a string pattern and a unit-struct pattern are refused |  | spec-closure (Unswept sweep) |
| CD-52 | 4 | a literal inside a generic struct or enum constructor defaults to `i32` against the required type | (a), with the §3.8 owner. | spec-closure |
| CD-53 | 4 | `impl ForeignTrait for LocalModule` is refused with `E0187` | (a). | spec-closure |
| CD-54 | 4 | an array length or const generic argument accepts only literals, const names and arithmetic; `if`, a block, a `const fn` call are refused | (b) now, (a) later. | spec-closure |
| CD-55 | 4 | a `const` item's name is refused as a const generic argument ("found a type") | (a). | spec-closure |
| CD-56 | 4 | `v(a, gnd)` inside a function is `E0450` | (a). | spec-closure |
| CD-57 | 4 | `Default::default()` (a trait function with no `self`, by the trait's path) is `P0001` under an Unswept form | GAPS row. | spec-closure (Unswept sweep) |
| CD-58 | 4 | `impl Resolve` on a generic nature ignores the nature's arguments | (b) now (cheap, loud), (a) when a model needs it. | spec-closure |
| CD-59 | 4 | the flow probe of a potential branch read in the reverse order (`i(b, a)`) is refused | (a), it is a sign. | spec-closure (Unswept sweep; GAPS L73 neighbour) |
| CD-60 | 4 | an access alias with `gnd` first (`v(gnd, a)`) is refused | (a). | spec-closure (Unswept sweep) |
| CD-61 | 4 | a bundle as a function parameter other than `self` is refused | (b) now, (a) with `spec-closure`. The `E0264` text "no ... argument" should not survive (a). | spec-closure (Unswept sweep) |
| CD-62 | 4 | an alias value over the alias's own const generic is refused (`P0001`) | (a), else (b). | spice-models (`alias`) |
| CD-63 | 4 | a parent cannot read a `pub` signal or `pub let` declared in a generation `for` | (a) now, (b) with `spec-closure`. | spec-closure (GAPS L94 neighbour) |
| CD-64 | 4 | `ddx`, `ac_stim` and `bound_step` are refused in a body `let`, a value input and a `fn`; the spec says three things | ask the user; (b) is the cheaper consistent option, (a) is what four spec places say. | spec-closure (user decides the rule) |
| CD-65 | 4 | a contributing loop over a param is `E0416` unless something else makes the param structural | (a): it is what `b13` and `b15` already do. | spec-closure |
| CD-66 | 4 | `changed()` on a field or an element of one carrier is not available | (b) now, (a) with `spec-closure`. | spec-closure |
| CD-67 | 4 | a tolerance of `convolve` or a `max` of `delay` that is constant during an analysis but not a literal, param or operator over them is P0001 | (a) together with p4-4; add the sentence about `max` to §14.6.2. | spice-models (`convolve`) |
| CD-68 | 4 | a record does not carry the microstep, and its time is the tick, not the time point's `t` | (a). | conformance |
| CD-69 | 4 | `None` passed to an `Option<f64>` parameter of a generic module is refused | (a). | spec-closure |
| CD-70 | 4 | `zi_nd` with an empty `den` (the spec's own example) is refused, twice over | (a), both halves. | spec-closure |
| CD-71 | 4 | const generics are not inferred from the arrays of the param block | (a): every `zi_*`/`laplace_*`/`noise_table` placement otherwise repeats lengths the arrays already give. | spec-closure |
| CD-72 | 4 | 24 of the 32 `f64` methods of H.2 are refused in every elaboration context | (a): one path for four formats, and it removes the `f64` special case. | spec-closure |
| CD-73 | 4 | `checked_add/sub/mul`, `bool::then` and `bool::then_some` are refused at elaboration | (a), together with s2-1. | spec-closure |
| CD-74 | 4 | `potential` and `flow` do not work when called by their path | (a): (b) would be a special case for one spelling (code rule 8). | spec-closure |
| CD-75 | 4 | `parse_hex` refuses an array of integers wider than 64 bits | (a) or (b); at least correct the message. | spec-closure |
| CD-76 | 4 | the range `..` is refused, and `Range<T>` has no `T` for it | (b): cheapest and consistent with §22.10 as written. | spec-closure (Unswept sweep) |
| CD-77 | 4 | forms the grammar derives are refused by `Unswept` rows with no GAPS owner | (a) for all, (b) for the literal suffix, which the type already supports. | spec-closure (Unswept sweep) |
| CD-78 | 4 | a bundle field of `Bit<Option<T>>` read as a value is refused under a form whose GAPS row describes something else | (b) now, (a) with `spec-closure`. | spec-closure (widen GAPS L92) |
| CD-79 | 4 | the Rust thunk refuses an every-element value of an array parameter, which §2.5 allows | (a), it mirrors V7(d) for `initial_value`. | new (ABI follow-up), or spec-closure |
| CD-80 | 5 | `as` to the same type is `E0182` for every non-numeric type | (b) or (a), whichever the user prefers; both are one line. | spec-closure |
| CD-81 | 5 | wrong code on forms the spec forbids or names (a cluster of `P0001` "not supported yet") | swap each for the spec's code when the forms are swept. | spec-closure |
| CD-82 | 5 | small diagnostics and wording (one line each) |  | spec-closure |
| CD-83 | 5 | four forms the spec gives an E-code are refused as `P0001` | (a) for 1 and 2 (one line each), (b) for 3 and 4. | spec-closure |
| CD-84 | 5 | an index past the end of a generated `let` array passes `check` and panics at run time | (a). | spec-closure |
| CD-85 | 5 | the `where` of a module: `E0317` when the module is not generic, `P0001` when a generic one reads a param | (a). | spec-closure |
| CD-86 | 5 | a host write of one leaf of a composite param that breaks its `where` is `E0317`, a scalar is `E0802` | decide with Part VIII; (a) is the smaller change. | host-iii |
| CD-87 | 5 | `E0311` is raised for a value input only | (a). | spec-closure |
| CD-88 | 5 | a `where` that reads a carrier or a probe is not `E0318` | (b), the cheaper consistent one. | spec-closure |
| CD-89 | 5 | the stop time is floored to a tick, not rounded to the nearest; off-grid and out-of-range stops fail with untyped errors | (a). | conformance |
| CD-90 | 5 | `E0502` names neither the `at` nor the commit, and is stamped with the step's target instead of the instant | (a). | conformance |
| CD-91 | 5 | a diagnostic whose label lies in a `std` file prints "Failed to read contents for label" | (a). | spec-closure |
| CD-92 | 5 | `expect` on `None` at elaboration drops its message | (a). | spec-closure |
| CD-93 | 5 | a method on `str`, a tuple, `()` or a function pointer is `P0001`, not `E0161` | (a). | spec-closure |
| CD-94 | 5 | a crossed `f64` `clamp` in a reaction prints Rust's own panic line and does not name `clamp` | (a). | spec-closure |
| CD-95 | 5 | `B::from(a)` with no `impl From` is `E0161` (or `P0001`), the spec says `E0180` | (a). | spec-closure |
| CD-96 | 5 | `E0910` counts the links of each `else if` condition into the chain | (a), wording only. | spec-closure |
| CD-97 | 5 | `q.0 = 1;` in a module body is `E0404`, not the parse error of a bad place | (a). | spec-closure |
| CD-98 | 5 | the owner reads the field name `known` of a layout as data, and the specification has no such rule | (a) now, it is one paragraph; (b) if the contract is touched before release. | new (ABI follow-up), or spec-closure |
| CD-99 | 5 | `Shape.size` and the `size` of the two frames are never read | (a): two comparisons, and §11.4's worked cases then hold by construction. | new (ABI follow-up), or spec-closure |
| CD-100 | 5 | an infinite crossing value fails the solve without `E0507` | (a). | new (ABI follow-up), or spec-closure |
| CD-101 | 5 | the default shape is interpreted without being validated | (a) at load: one pass per device type. | new (ABI follow-up), or spec-closure |
| CD-102 | 6 | the second parameter of a probe is not the `Option<N>` rule 4 declares | (b). | spec-closure |
| CD-103 | 6 | a quantity attribute written twice is accepted | (a). | spec-closure |
| CD-104 | 6 | the default `etol` of `cross` is the session `vntol` whatever the quantity crossed | (b) now, (a) if non-electrical crossings matter. | spec-closure |
| CD-105 | 6 | `E0806` and `E0802` raised for conditions the table does not have | (a). | spec-closure (text) + host-iii |
| CD-106 | 6 | a hex word wider than the element type is `E0706`, not `E0614` | (a). | spec-closure |
| CD-107 | 6 | `x` in a `matches_bits` pattern matches any state | (a). | spec-closure |
| CD-108 | 6 | small wording items (one entry) | delete the stale Resolution; fix the two Index cells; add the call's `file:line` to the E0705 message when cheap. | spec-closure |
| CD-109 | 6 | `parse_table` accepts numbers that are not the language's real literals | (a). | spec-closure |
| CD-110 | 6 | "No monitor fires at `(0, 0)`" while `MinPulse` writes a (passing) record there | (a). | spec-closure |
| CD-111 | 6 | what integer token a tuple index is | (a). | spec-closure |
| CD-112 | 6 | the caller does not zero `message` before `evaluate` and `react` | (a): the partial reset is a measured saving on the hot path. | spec-closure (ABI text) |
| CD-113 | 6 | no rule gives the length of a single value's `initial_value` | (a): it needs one shape only. | spec-closure (ABI text) |
| CD-114 | 6 | a function that writes nothing is checked by V4 too | (a). | spec-closure (ABI text) |
| CD-115 | 6 | a shape refused against the default shape names the parameter, not its number | "the parameter's name" in §13. | spec-closure (ABI text) |
| CD-116 | 6 | citations and names that point nowhere | fix the six comments and the row; let the guard read a `§n` that follows `ABI §m,`. | spec-closure (ABI text) |
| CD-117 | 6 | the encodability of session nets is wider and less stated than §5.3 | one sentence in §5.3: the value is encoded into the first field; the leaves each net takes, `TEMPERATURE_GIVEN` included. | spec-closure (ABI text) |
| CD-118 | 6 | P-codes are stated by the Book and raised by the binary; the spec defines none | (a), one paragraph. | spec-closure |
| CD-119 | 6 | numeric defaults the Book states that App. C.2.1 does not list | add the four rows to C.2.1 (Newton iterations, first step, longest step, attempt budget). | spec-closure |
| CD-120 | 6 | the default table "shows the top module's own signals and ports"; the binary also prints `Top.init$0.up` | say in 7718 that the signals of instances placed by the top's own expressions are listed too, or hide them. | spec-closure |
| CD-121 | 7 | "The instant" (chapter 10) describes solve-after-quiet; the spec and the binary solve first and fire a located crossing at (t, 0) | (a), together with bk1-2. | spec-closure (Book pass, user Book review) |
| CD-122 | 7 | a non-exhaustive `match` is `E0184`, the Book's mistakes table says `E0180` | (a). | spec-closure (Book pass, user Book review) |
| CD-123 | 7 | the "Try it" of chapter 4 gives a header with the bound `Copy`, which does not resolve | (a). | spec-closure (Book pass, user Book review) |
| CD-124 | 7 | "a module takes none [impl] either" contradicts §3.1.4 and the Book's own chapter 7 | (a). | spec-closure (Book pass, user Book review) |
| CD-125 | 7 | "a definition may read gmin() and source_scale()"; the spec and the binary refuse it (E0336) | (a). | spec-closure (Book pass, user Book review) |
| CD-126 | 7 | "a top's digital `in` ports are left undriven and read as unknown"; spec and binary: E0187 | (a). | spec-closure (Book pass, user Book review) |
| CD-127 | 7 | "a step that lands on a scheduled event or right after a jump is exempt from the error test" | (a). | spec-closure (Book pass, user Book review) |
| CD-128 | 7 | "what makes an instant a landing" is told as static, and "today every clock edge is a landing" | (a), with (b)'s sentence. | spec-closure (Book pass, user Book review) |
| CD-129 | 7 | the carrier method `level` ("the known flag of one level") is listed as core; it does not exist |  | spec-closure (Book pass, user Book review) |
| CD-130 | 7 | "`Bit`, `Bit<u8>`, `Bit<f64>` ... start at the value you write, or at its type's default" | "starts at the value you write; a type with a `Default` (`Logic`, `Option`) may leave it out". | spec-closure (Book pass, user Book review) |
| CD-131 | 7 | `m` and `dtemp` listed as core names | delete `m`, `dtemp` from the sentence. | spec-closure (Book pass, user Book review) |
| CD-132 | 7 | "no type aliases" rows and the keyword paragraph read confusingly beside `alias` (§8.6) | (a). | spec-closure (Book pass, user Book review) |
| CD-133 | 7 | record fields written `name = value` in prose, the syntax is `name: value` | (a). | spec-closure (Book pass, user Book review) |
| CD-134 | 7 | the stream name "must be a string literal"; the spec asks for a `str` known at elaboration | (a) in chapter 5, where "every rule of emit" is promised. | spec-closure (Book pass, user Book review) |
| CD-135 | 7 | "Fields are not assigned one at a time from outside" against §1.5.12 (a field of a place is a place) | (a). | spec-closure (Book pass, user Book review) |
| CD-136 | 7 | `clk.rise()`, `clk.fall()` called "an IEEE 1364 posedge / negedge" | (a). | spec-closure (Book pass, user Book review) |
| CD-137 | 7 | the events table lists bare `settle`; the event is `settle()` | (a). | spec-closure (Book pass, user Book review) |
| CD-138 | 7 | two lexical simplifications: float literal forms; `cross` "from negative to positive" | (a) or (b), author's choice. | spec-closure (Book pass, user Book review) |
| CD-139 | 7 | chapter 18 counts "twenty-four aspects" (sixteen facets) and omits the convolution term from the equation | "Twenty-eight aspects: twenty facets ..."; add the convolution sum and the two compaction tolerances to 10338. | spec-closure (Book pass, user Book review) |
| CD-140 | 7 | `EQUILIBRIUM` is given as the language's `analysis(Static)`; the language has no `Static` | `is_static()` in both the Book and ABI §7.1. | spec-closure (Book pass, user Book review) |
| CD-141 | 7 | the manifest "is the whole format ... any other table or key is E0171" although `[run]` is allowed | add "`[run]`, which belongs to the command (chapter 15)" to both sentences. | spec-closure (Book pass, user Book review) |
| CD-142 | 7 | "the only `!` form is `include_str`" | "there is no `!` form at all". | spec-closure (Book pass, user Book review) |
| CD-143 | 7 | a located crossing ends "on the nearest tick"; the spec rounds it up | "on the first tick at or after it". | spec-closure (Book pass, user Book review) |
| CD-144 | 7 | "A large step is damped"; the reference solver does not damp by default | drop the clause; keep the limiter half of the sentence. | spec-closure (Book pass, user Book review) |
| CD-145 | 7 | the Book disagrees with itself (and the binary) on what the command offers | update the seven places. | spec-closure (Book pass, user Book review) |
| CD-146 | 7 | convergence told as "two tests"; §17.1 has three | one clause in 12001. | spec-closure (Book pass, user Book review) |
| CD-147 | 7 | "the `= 0.0` on `vout` plays no part" in an operating point | "is no constraint here: it only seeds Newton". | spec-closure (Book pass, user Book review) |
| CD-148 | 7 | stale cross-references and statements inside the Book | fix the two numbers; reword 12143 and 12110. | spec-closure (Book pass, user Book review) |

## Tier 1: wrong result (silent)

### CD-1: `place op= value` evaluates the place twice (an index with an effect runs twice, and the read and the write hit different elements)

- **Finding**: `p1a-1`
- **Severity tier**: 1, wrong result (silent)
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: §1.5.12 "`place op= value` is `place = place op value` for the operators of level 15, with `place`
  evaluated once." (`docs/spec/part_i_values.md:523-524`)
- **Code**: const evaluator `crates/piperine-language/src/elaboration/constants/evaluator/places.rs:58`
  folds the whole target to read it (`self.fold(target, ..)`), then `:69` folds each index again to write.
  The lowering (`crates/piperine-language/src/elaboration/value/aggregate.rs:220-229`, `Statement::Assign`
  with `operator`) shows the same result in compiled code.
- **Evidence**: `[zf1]` (run):
  `fn g() -> [u8; 4] { let i = 0u8; let a = [1u8, 2, 3, 4]; a[{ i += 1; i }] += 5; a }`, `gi()` the same
  returning `i`, `const A: [u8; 4] = g(); const I: u8 = gi();`, emitted as const and as run calls:
  `ca=[1, 2, 7, 4] ci=2 ra=[1, 2, 7, 4] ri=2 h=[1, 9, 3, 4]`. The spec gives `[1, 7, 3, 4]` and `i == 1`:
  the code read `a[1]` (2), added 5 and wrote `a[2]`. `[zd1]` shows the same in a reaction
  (`a=[1, 2, 7, 4] i=2`). Plain `=` (`h`) is right.
- **Severity**: wrong result (silent). **Confidence**: high.
- **Known overlap**: none found (GAPS, STATE). `tests/value_semantics/places.msl` covers `op=` on plain
  locals only.
- **Options**: (a) evaluate the place's index operands once into temporaries in both the evaluator and
  the lowering; (b) amend the spec to say the place is evaluated twice (not recommended).
- **Recommendation**: (a), plus a parity test with an effectful index.

### CD-2: a generic over `N: Nature` is not checked at its instantiation: a flow probe on a flowless nature reads 0, a flow contribution is accepted

- **Finding**: `p2-1`
- **Severity tier**: 1, wrong result (silent)
- **Owner of the fix**: spec-closure
- **Class**: AF (wrong result, silent)
- **Spec**: §4 rule 11 (`part_ii_carriers.md:106`): "A module or function generic over `N: Nature` is checked at each
  instantiation: a probe of a field that `N` does not declare is an error there." §6 rule 10: "`flow` and its alias apply
  to a nature with `flow`." §6 Resolution: "a flow contribution to such a node is `E0413`".
- **Code**: `crates/piperine-language/src/types/analog/analog.rs:34-108` raises `E0206`/`E0243`/`E0413` only when the
  node's nature is a declared nature; no check runs when the generic is instantiated.
- **Evidence** (`a3g.msl`):
  ```
  module G<N: Nature>(a: N, o: Electrical) {}
  analog<N> for G<N> { potential(a) +> 2.0; i(o) +> v(o) - 1.0 - flow(a); }
  module Top() { signal s: VSignal; signal o: Electrical; let r = G(s, o); }
  ```
  `check` prints `ok: a3g`; `run --analysis op` prints `Top.s 2.000000e0`, `Top.o 1.000000e0` (so `flow(a)` read 0).
  The non-generic twin `a3e.msl` (`module G(a: VSignal)`) gives `E0206 a flow probe needs a nature with a flow`.
  Second variant `a3f2.msl`: `analog<N> for G<N> { flow(a) +> potential(a) - 2.0; }` on a `VSignal` that `Top` drives
  with `v(s) +> 1.0`: `ok`, runs, `Top.s 1.000000e0` (no `E0413`; the contribution vanishes).
  Third variant `a3h2.msl`: `a.inflow()` with `a: N` is `E0243` at the definition even when instantiated with `Electrical`.
- **Severity**: wrong result. **Confidence**: high.
- **Known overlap**: none found (GAPS, STATE; GAPS line 424 says the check of an unreached generic module is closed).
- **Options**: (a) check flow probes, flow contributions and `inflow()` of a nature parameter per instantiation and raise
  `E0206`/`E0413`/`E0243` there; (b) refuse a flow form on a bare `N: Nature` by name until (a) exists.
- **Recommendation**: (a); (b) as a stopgap is still better than a silent 0.

### CD-3: a parent reads a `pub let` whose generation arm was not elaborated, and gets a value

- **Finding**: `p3-1`
- **Severity tier**: 1, wrong result (silent)
- **Owner of the fix**: spec-closure
- **Class**: AF (wrong result). **Confidence**: high.
- **Spec**: §8.2.24 "An item declared in a generation `if` exists only when its arm is elaborated. A reference to
  an item that does not exist is an elaboration error." and the table row `E0342` (part_iii_structure.md:355, 445).
- **Code**: `crates/piperine-language/src/elaboration/structure/reach/demands.rs:137-147` (`visible_item_of`)
  checks that the item is declared and `pub` and nothing else; the existence check of
  `elaboration/structure/generation.rs:373` runs only for a read inside the module.
- **Evidence** (`g08f.msl`, then `run ... --top Top --analysis op`):
  ```
  module M(p: Electrical) { n: u32 = 1; if n > 0 { pub let w = 2.0; } else { pub let u = 3.0; } }
  analog for M { i(p, gnd) +> v(p, gnd); }
  module Top() { signal s: Electrical; let m = M(s); }
  analog for Top { i(s, gnd) +> v(s, gnd) * m.u - 6.0; }
  ```
  prints `Top.s   1.500000e0`, which is `6 / (3 + 1)`: `m.u` read 3.0 from the arm `n > 0` did not take.
  Second variant `g07.msl` (`n: u32 = 0; if n > 0 { pub let w = 2.0; }`, parent reads `m.w`) prints
  `Top.s   2.000000e0`. The same read inside `M` (`g07b.msl`) is `E0342: w is declared in an arm of a generation
  that was not elaborated`.
- **Severity**: wrong result (accepts silently).
- **Known overlap**: none found (L76 is about gaps in a generated array; L94-L96 are refusals).
- **Options**: (a) make the reach ask the frame of the child whether the item's arm was elaborated and raise
  `E0342`; (b) amend the spec so a `pub let` is text the parent may read whatever its arm (not consistent with
  the in-module rule).
- **Recommendation**: (a).

### CD-4: commits of two reactions to one carrier are ordered by statement index, not by reaction order

- **Finding**: `p4-1`
- **Severity tier**: 1, wrong result (silent)
- **Owner of the fix**: conformance (code) + ABI §9.2 text
- **Class**: DV
- **Spec**: §12.1.2 (part_iv_behavior.md:414): "Commits to one level of a drive that apply in the same microstep are
  ordered by the instant they were made, then by source order (statement order in a reaction, reaction order in the
  module's blocks), then by execution order of one statement. The last one is the value."
- **Code**: `crates/piperine-digital-solver/src/queue.rs:420` sorts the due commits by
  `(p.made, p.statement, p.call, order)`; `statement` is "the statement's index in the calling reaction's `writes`"
  (queue.rs:46), an index local to each reaction. So statement 1 of an earlier reaction beats statement 0 of a later
  one. ABI §9.2 (docs/abi/part_iii_code.md:326) words the same key ("the index of its commit site"), and commit sites
  are per reaction (`crates/piperine-abi/src/raw/code.rs:76`).
- **Evidence**: probe `g4`:
  ```
  module Top() { signal q: Bit<u8> = 0; signal x: Bit<u8> = 0; }
  digital for Top {
      on at(1u) { x <- 1; q <- 1; }
      on at(1u) { q <- 3; }
      on q.changed() { emit("q", q: q, t: now()); }
  }
  ```
  `run g4.msl --analysis transient --stop 5e-6` prints `@1.000000e-6 Top q q=1 t=1.000000e-6` and the final row
  `5.000000e-6  1  1`: the later reaction's `q <- 3` lost. Variant `g3` (each reaction has one commit) gives `q=3`,
  as the spec says; variant `g5` (two reactions `on clk.rise()` in a child module, first `{ q <- 1; q <- 2; }`,
  second `{ q <- 3; }`) gives `q=2`. The test `source_execution/commits.rs the_later_statement_wins` covers one
  reaction only.
- **Severity**: wrong result (silent).
- **Confidence**: high.
- **Known overlap**: none found (GAPS, STATE).
- **Options**: (a) number commit sites across the reactions of a body in source order (or sort by
  `(made, reaction, statement, call)`) and amend ABI §9.2 to say so; (b) amend §12.1.2 to the ABI's key (a rule no
  author would guess).
- **Recommendation**: (a), with a test of two reactions of unequal length.

### CD-5: the operating point solves before the definitions settle: a spurious `cross` fires and one round is spent

- **Finding**: `p5-1`
- **Severity tier**: 1, wrong result (silent)
- **Owner of the fix**: conformance
- **Class**: DV
- **Spec**: §16 procedure steps 2-3 (`part_v_execution.md:392-399`): "Commit the initial values at (0, 0) ... Definitions and `resolve`s settle and `changed()` fires (step 3.2 ...). 3. Solve the equilibrium with that state." O1 (`:413`): "`cross` needs two solutions, so it cannot fire on the first round."
- **Code**: `crates/piperine-solver/src/protocol/transient/operating_point.rs:29-50`: `discrete.start(at)` only queues the initial commits; the loop calls `analog.equilibrium()` (line 42) before `run_whole_instant` (line 50) applies them and runs the definitions. The first solve reads the analog copy seeded at bind with each net's `initial_value` (`analyses/adapters.rs:125-131`), so a carrier that has no `= value` and is driven by a definition is read as its zero bytes. The instant then settles the definition, reports it as a boundary change, and a second round solves; `cross` compares the two.
- **Evidence**: `q1.msl`
  ```
  module Src(p: Electrical, in k: Bit<f64>) {}
  analog for Src { v(p, gnd) +> k; }
  module W(a: Electrical, out hit: Bit = false, out rounds: Bit<u8> = 0) {}
  digital for W { on cross(v(a) - 1.0) { hit <- true; } }
  module Top() { g: f64 = 2.0; signal a: Electrical; signal k: Bit<f64>; signal hit: Bit; signal rounds: Bit<u8>;
      k = g * 1.0; pub let s = Src(a, k); pub let w = W(a, hit, rounds); }
  ```
  `run.sh q1 run --analysis op --print Top.a --print Top.k --print Top.hit` prints `Top.a 2.000000e0 / Top.k 2.000000e0 / Top.hit true`.
  With `--maxrounds 1`: `error: the op analysis failed: DC: E0506: the operating point did not settle in 1 rounds; nets still changing: Top.k`.
  Control `q2.msl` (same, `signal k: Bit<f64> = 2.0;` and no definition), `--maxrounds 1`: `Top.hit false`, one round.
- **Severity**: wrong result (an event fires at the operating point that the spec forbids; any `cross`/`above` watching a quantity that rises from the pre-settle solve to the real one; also one round of the `E0506` budget).
- **Confidence**: high.
- **Known overlap**: none found (GAPS, STATE).
- **Options**: (a) run steps 3.1 and 3.2 of `(0, 0)` (commits, functions, no reactions) and deliver the boundary with `Restart::None` before the first equilibrium; (b) seed the analog copy from a dry settle of the definitions at bind; (c) amend §16 to say the first solve precedes the definitions (then O1 needs an exception).
- **Recommendation**: (a); it is what steps 2-3 say and it removes the wasted round.

### CD-6: a `dc` sweep restarts the discrete side at every point (state does not carry, `init()` fires each point, settle commits do not land)

- **Finding**: `p5-2`, also reported as `s1-1` (a DC sweep resets the discrete state at every point; `init()` fires at each point)
- **Severity tier**: 1, wrong result (silent)
- **Owner of the fix**: conformance
- **Class**: DV
- **Spec**: §16.1 rule 2 (`part_v_execution.md:472-475`): "**Discrete state carries from one sweep point to the next.** Initial values are committed, and `init()` fires, at the first point only. For `settle` a sweep point is a time point (§15 S6)."; S6 (`:181`).
- **Code**: `crates/piperine-api/src/session/sweep.rs:28-36` runs `circuit.dc(..).solve()` per point; `analyses/dc.rs:288-305` builds a new `Protocol` and calls `operating_point()`, which always calls `discrete.start(at)` (`protocol/transient/operating_point.rs:29`); `EngineDigital::start_at` (`crates/piperine-digital-solver/src/engine.rs:293-344`) replaces the store and the queue, commits every initial value again and fires the `START` nets.
- **Evidence**: `d1.msl`
  ```
  module Src(p: Electrical) { dc: f64 = 0.0; }
  analog for Src { v(p, gnd) +> dc; }
  module Latch(a: Electrical, out n: Bit<u8> = 0, out starts: Bit<u8> = 0, out seen: Bit = false) {}
  digital for Latch { on init() { starts <- starts + 1; } on cross(v(a) - 0.5) { seen <- true; n <- n + 1; } }
  module Top() { signal a: Electrical; signal n: Bit<u8>; signal starts: Bit<u8>; signal seen: Bit;
      pub let src = Src(a) { dc: 0.0 }; pub let l = Latch(a, n, starts, seen); }
  ```
  `run.sh d1 run --analysis dc --sweep Top.src.dc --from 0 --to 1 --step 0.25 --print Top.a --print Top.n --print Top.starts --print Top.seen`:
  ```
  7.500000e-1  7.500000e-1  1      1           true
  1.000000e0   1.000000e0   0      1           false
  ```
  The latch set at 0.75 is lost at 1.0. Second variant `o1.msl` (`on settle() { n <- n + 1; }`), 4 sweep points: `Top.n` prints 0 at every point (S6 expects 1, 2, 3 at points 2 to 4).
  The crossing between two points itself fires (row 0.75), as `crossing_rules.rs:55` holds.
- **Severity**: wrong result (the spec's own example, a Schmitt trigger swept up and down, cannot trace its loop).
- **Confidence**: high.
- **Known overlap**: GAPS U8 says only that nothing checks a DC sweep that crosses a threshold; not listed as a divergence. `protocol_operating_point.rs:109` holds S6 on a hand-built protocol, not through the host sweep.
- **Options**: (a) start the discrete side once per sweep (`start` at the first point; later points commit only what the host changed, at microstep 0); (b) amend §16.1.2.
- **Recommendation**: (a).

### CD-7: a hold on a node driven by a potential source is not singular; the hold overrides the source at t = 0

- **Finding**: `p5-3`, also reported as `gal-1` (a hold that closes a loop of potential contributions is not singular (section 16 H4; F.5 "close high at 0"))
- **Severity tier**: 1, wrong result (silent)
- **Owner of the fix**: conformance
- **Class**: DV
- **Spec**: §16 H1 (`:428-431`): the hold is "a potential source to `gnd`"; H4 (`:438-440`): "A hold is a potential source like any other. Where it closes a loop of potential contributions the solve is singular (`E0503`) and names both, whether or not their values agree."
- **Code**: the hold is a 1e12 S conductance clamp, `UicClamp::G` (`crates/piperine-solver/src/analyses/transient/system.rs:33-46`), built from `bound.holds` (`analyses/transient.rs:259`); a conductance in parallel with a potential source is not singular. (Appendix C.2 documents the clamp; H4 is normative.)
- **Evidence**: `h4.msl`
  ```
  module Vs(p: Electrical, n: Electrical) { dc: f64 = 0.0; }
  analog for Vs { v(p, n) +> dc; }
  module Res(p: Electrical, n: Electrical) { r: f64 = 1k; }
  analog for Res { i(p, n) +> v(p, n) / r; }
  module Top() { signal a: Electrical = 1.0; pub let v1 = Vs(a, gnd) { dc: 2.0 }; pub let r1 = Res(a, gnd) { r: 1k }; }
  ```
  `run.sh h4 run --analysis transient --stop 1e-9 --print Top.a`: no error; rows `0.000000e0 1.000000e0`, `1.000000e-12 2.000000e0`. The node of an ideal 2 V source reads 1 V at the operating point.
  Variant `h4b.msl` (hold `= 2.0`, equal to the source): runs, no `E0503`.
- **Severity**: wrong diagnostic (a contradictory start is accepted) and a wrong t = 0 value.
- **Confidence**: high.
- **Known overlap**: none found. H1, H2, H3, H5 hold (probe `h5.msl`: a held node with no DC path starts at 1 V and stays; `op` of it is `E0503: ... node of Top.a, Top.c1.p`).
- **Options**: (a) detect a hold on a node whose potential is fixed by a loop of potential contributions and raise `E0503` naming the hold and the source; (b) make the hold a real potential source (a branch unknown); (c) amend H4 to the clamp's behaviour.
- **Recommendation**: (a), cheapest that keeps the clamp.

### CD-8: an instant that the tick clamp moves to the next tick runs on a solution up to one tick earlier (visible with a coarse `--resolution`)

- **Finding**: `p5-4`
- **Severity tier**: 1, wrong result (silent)
- **Owner of the fix**: conformance
- **Class**: DV
- **Spec**: §17.2 rule 2 (`:640`): "The solver lands exactly on every instant that can touch it." §15 step 3.3 (`:95-96`): a reaction "reads ... the solution at `t`". T5 (`:48`) lets a step-control time point be off the grid, not an instant run at another time.
- **Code**: `protocol/transient.rs:482`: the proposal is floored to a tick and clamped up to `now_tick + 1`; `discrete.advance(tick_c)` (`:489`) only looks at instants strictly before `tick_c`, so an instant due exactly at `tick_c` is not a landing (`:399`); `TransientSolver::target_time` (`analyses/transient/attempt.rs:486-501`) then ends the analog step at its own proposal when it lies within one tick of `to`. The protocol runs the instant of `tick_c` on that solution and sets `now = time(tick_c)`.
- **Evidence**: `r1.msl`
  ```
  module T(a: Electrical, out s1: Bit = false, out got: Bit<f64> = -1.0, out tt: Bit<f64> = -1.0) {}
  digital for T { on init() { s1 <- true after 1.0; } on s1.rise() { got <- v(a); tt <- now(); } }
  module Ramp(p: Electrical) {}
  analog for Ramp { v(p, gnd) +> now(); }
  module Top() { signal s1: Bit; signal got: Bit<f64>; signal tt: Bit<f64>; signal a: Electrical; pub let t = T(a, s1, got, tt); pub let v = Ramp(a); }
  ```
  `run.sh r1 run --analysis transient --stop 3 --resolution 1 --print Top.a --print Top.s1 --print Top.got --print Top.tt`:
  `3.000000e-3  3.000000e-3  true  3.000000e-3  1.000000e0` (the reaction at `now() == 1.0` reads `v(a) = 0.003`; the table has no row at 1.0).
  With `--resolution 1e-3`: `1.000000e0  1.000000e0  true  1.000000e0  1.000000e0`.
- **Severity**: wrong result when the tick is not far below the analog step (a user who sets `--resolution 1n` on a design with sub-ns analog steps); under one tick of error (1 fs) at the default, invisible.
- **Confidence**: high on the behaviour; medium on how often it matters.
- **Known overlap**: none found; G.10 concerns mixing resolutions only.
- **Options**: (a) when the clamp raised `tick_c` or an instant is due at `tick_c`, attempt the step as a landing on `tick_c`; (b) let `advance` test the instant at `tick_c` too; (c) document a floor on the ratio step/tick and refuse a resolution above it.
- **Recommendation**: (a).

### CD-9: `at(x)` with `x` equal to the current time fires in `op` and `dc`

- **Finding**: `p5-5`, also reported as `s1-2` (`at(0.0)` and `every(0.0, p)` fire in analyses without time)
- **Severity tier**: 1, wrong result (silent)
- **Owner of the fix**: conformance
- **Class**: DV
- **Spec**: §16.1 rule 3 (`:476`): "**What waits for time does not happen.** `at` never fires."; §16.2 second table (`:536`): "`at`, `after d` with `d > 0` | never due"; §13 rule 4.4 (`part_iv_behavior.md:607`).
- **Code**: the generated arm reaction commits with the instant's own time, whatever the analysis (`crates/piperine-transpile/src/print/digital/reaction.rs:133-144`, `commits_.arm(0, at, now)`); a time equal to now is the next microstep (`crates/piperine-digital-solver/src/tick.rs:55-61`). Nothing reads the analysis kind.
- **Evidence**: `o1.msl` (`on at(0.0) { z <- true; }`, `on init() { s1 <- true after 1.0; s3 <- true after 0.0; }`):
  `run.sh o1 run --analysis op --print Top.z --print Top.s1 --print Top.s3 --print Top.n` prints `Top.z true` (and `Top.s1 false`, correct: `after 1.0` never comes due); the `dc` sweep prints `true` in column `Top.z` at every point.
- **Severity**: wrong result (a clock built on `every(0.0, period)` takes its first edge in a `dc`/`op`/`ac` operating point).
- **Confidence**: high on the behaviour; medium on intent (O3 makes the same `at` fire at `(0, 1)` in a transient's operating point, which the code does).
- **Known overlap**: none found (GAPS line 159 lists `at(0.0)` at `(0, 1)` as running, for transients).
- **Options**: (a) arm no `at` when the analysis is not `Transient`; (b) amend §16.1.3 to "an `at` later than the current time never fires".
- **Recommendation**: (a).

### CD-10: a `cover` that is not hit fails the run

- **Finding**: `p6-1`
- **Severity tier**: 1, wrong result (silent)
- **Owner of the fix**: conformance
- **Class**: DV
- **Spec**: §22.6.3 table (`part_vii_stdlib.md:2146`): `cover(name, hit)` is "Read by the host as: a hit count"; §19 (`part_vi_io.md:107`) "A `require` record is a pass or a fail"; §23.2 rule 1 (`part_viii_host.md:179`): a constraint is a `target` or a `require`. No sentence makes a `cover` record with `pass: false` a failure.
- **Code**: `crates/piperine-api/src/verdict.rs` `RecordSink::record`: every `checks` record whose `pass` field is not `true` is pushed to `failed`, whatever its `kind`; `cover` writes `pass: hit` (`std/io.msl:30`). The unit test `only_a_false_pass_fails_a_check` pins it.
- **Evidence**: `probes/p6/covproj/benches/cov.msl`: on `clk.rise()` `require("always", true); cover("third_edge", n == 2); target("neg_margin", -1.0);`, 1 GHz clock, stop 3.2 ns (the third edge hits). `pp.sh test --project covproj`:
  ```
  FAIL cov (2 of 9 checks failed)
  @5.000000e-10 Bench.c checks kind="cover" name="third_edge" pass=false
  @1.500000e-9 Bench.c checks kind="cover" name="third_edge" pass=false
    target neg_margin margin=-1.000000e0
  1 runs, 0 passed, 1 failed
  ```
- **Severity**: wrong result (a wrong verdict; any cover that is false at one firing fails `piperine test`).
- **Confidence**: high.
- **Known overlap**: none found (X3 decides only that a `target` never fails).
- **Options**: (a) judge by `kind`: only `require` fails, `cover` counts hits; (b) amend the spec to make a missed cover fail (contradicts "worth reaching").
- **Recommendation**: (a).

### CD-11: an instance placed inside an expression has no `<module>#<k>` path: its stream, records and params fall into the parent

- **Finding**: `p6-2`
- **Severity tier**: 1, wrong result (silent)
- **Owner of the fix**: conformance
- **Class**: DV
- **Spec**: §21 rule 3 (`part_vi_io.md:226`) "An instance with no `let` of its own is named `<module>#<k>`"; §19 rule 2 "Stream names are relative to the instance"; §19 rule 1 a record carries "the instance path of its site"; §21 table: params of every instance, `list`/`get`/`set`.
- **Code**: a module with a result or a value input is hoisted into the body that places it (`crates/piperine-language/src/elaboration/structure/hoist.rs`); the hoisted placement gets no instance of its own. A non-hoisted unnamed placement is named correctly (`crates/piperine-language/tests/elab_structure/instances.rs:128` `an_unnamed_placement_is_module_hash_index`).
- **Evidence**: `probes/p6/n2.msl`:
  ```
  module Probe(in clk: Bit) -> bool { tag: u8 = 1; clk }
  digital for Probe { on clk.rise() { emit("p", tag: tag); } }
  module Bench() { ...; o = Probe(clk) && Probe(clk) { tag: 2 }; }
  ```
  `pp.sh info n2.msl` lists one stream `Bench.p  tag: u8` and no param `tag`; `run --analysis transient --stop 0.7e-9 --records` gives `{"time":5e-10,"instance":"Bench","stream":"p","fields":{"tag":1}}` and the same with `tag":2` (two sites, one stream, instance `Bench`); `--param 'Bench.Probe#1.tag=5'` is `E0801: ... no instance of that path`. Variant `n3.msl` (the parent also writes `emit("p", tag: 1.5)`): `P0004 internal error: elaboration produced an ill-formed IR: the value of an emit field must be u8, found f64`.
- **Severity**: wrong result (records of two instances are indistinguishable; params unreachable by the host) and an internal error.
- **Confidence**: high.
- **Known overlap**: GAPS L95/L96 describe the same hoisting for reads through a hoisted placement; nothing lists the path, the stream or the params.
- **Options**: (a) keep hoisting and give each hoisted placement its `<module>#<k>` prefix for streams, record instances and param paths; (b) a GAPS row and a named refusal for `emit` and host-visible params in a hoisted module.
- **Recommendation**: (a); (b) at once as the loud interim.

### CD-12: `clamp` of a NaN `f64` returns the lower bound (H.2 rule 4; D.1 "Failure modes")

- **Finding**: `gal-2`
- **Severity tier**: 1, wrong result (silent)
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: Appendix H.2 rule 4, `appendix_h_library.md:89`: "`clamp` follows H.1 rule 3. It panics if `lo > hi` or if `lo` or `hi` is NaN. A NaN value stays NaN." D.1, `appendix_d_gallery_analog.md:79`: "Two equal times make `t1 - t0` zero. The resulting non-finite value fails the solve (section 17.1)."
- **Code**: `crates/piperine-transpile/src/runtime/real.rs:127-133`: `f64::min(f64::max(self, lo), hi)`; `f64::max(NaN, lo)` is `lo`. The dual at `:352-357` does the same through `max` (`self.value >= other.value` is false for NaN, so `lo`). The unit test at `:648` pins this form (`v.max(-1.0).min(2.0)`). `piperine-numbers` has the right rule in its comment (`crates/piperine-numbers/src/arithmetic.rs:341`).
- **Evidence**: `p_c3.msl`: `module Src(p: Electrical) { z: f64 = 0.0; } analog for Src { v(p) +> (z / z).clamp(0.0, 1.0) + 0.0; } module Top() { pub signal o: Electrical; pub let s = Src(o); }`; `run p_c3.msl --analysis op` prints `Top.o 0.000000e0`. Control `p_c2.msl` (`v(p) +> z / z;`) gives `E0507: instance Top.s: term b0.eq ... is not finite: NaN`. `p_c5.msl` (`((now() - z) / (z - z)).clamp(0.0, 1.0)`) also prints 0. D.1 itself: `run b_D1.msl --analysis transient --stop 4e-9 --print-step 0.5e-9 --param 's.points[0].0=1e-9'` (first two times equal) runs to the end, `o = 0` up to 1 ns.
- **Severity**: wrong result (a NaN is turned into a number, so section 17.1's fail-loud never sees it).
- **Confidence**: high.
- **Known overlap**: none found (grep `clamp` in GAPS.md). H.2 is outside my scope; another scan may report the same.
- **Options**: (a) return `self` when it is NaN in both `clamp`s and re-pin the unit test; (b) amend H.2 rule 4.
- **Recommendation**: (a).

### CD-13: a host `--param` that breaks the `where` of a param no device pin holds is accepted

- **Finding**: `p3-2`
- **Severity tier**: 1, wrong result (silent)
- **Owner of the fix**: host-iii (GAPS H5 cluster, `set` and params)
- **Class**: AF (wrong result). **Confidence**: high.
- **Spec**: §8.1.1 "It is checked at elaboration and on every host `set`."; §8.1.23 "every dependent `where` is
  checked again. A `set` that violates a `where` is refused"; table row §23.1 `E0802` (part_iii_structure.md:166, 206, 231).
- **Code**: `crates/piperine-api/src/session.rs:366-368` ("the `where` of the param is checked where a device pin
  holds it"), `session.rs:511-513` (`unwritten`: a param with no pin that others derive from is not written, so
  the device check never runs), `session/host.rs:176-183` (same for a timed set).
- **Evidence** (`m05.msl`):
  ```
  module Resistor(p: Electrical, n: Electrical) { r: f64 = 1k; }
  analog for Resistor { i(p, n) +> v(p, n) / r - 1m; }
  module Mid(p: Electrical) { scale: f64 = 1.0 where scale >= 1.0; let r2 = Resistor(p, gnd) { r: scale * 1k }; }
  module Top() { signal a: Electrical; let m = Mid(a); }
  ```
  `piperine run m05.msl --top Top --analysis op --param Top.m.scale=0.5` prints `Top.a   5.000000e-1`: the run
  used `scale = 0.5`. The same value written in the source (`m06.msl`, `Mid(a) { scale: 0.5 }`) is
  `E0317: the where of the param Top.m.scale is false for the value 0.5`. Variant `m02.msl` (a param of the top
  itself, `top: f64 = 1.0 where top > 0.5`, `--param Top.top=0.2`) also runs. When the module's own `analog`
  reads the param (`m04.msl`) the set is refused with `E0802`.
- **Severity**: wrong result (a bound the model states is not enforced).
- **Known overlap**: GAPS H5 is the neighbour (a param nobody reads); it says a param a child derives from "is
  no longer in this case", and says nothing of its `where`. Part VIII scan may report the same.
- **Options**: (a) evaluate the `where` in the host's derive plan for every param, pin or not; (b) give each
  param with a `where` a check pin.
- **Recommendation**: (a).


## Tier 2: internal error or late failure

### CD-14: a method called with a dot does not get the call rule of §3.2 for an `Option` parameter (internal error P0004)

- **Finding**: `p1b-1`
- **Severity tier**: 2, internal error or late failure
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: §3.2 intro, `part_i_values.md:1146`: "One rule covers functions, methods, core primitives and instances." §3.2.2/.3/.4 (left out is `None`, `T` for `Option<T>` is `Some`, named).
- **Code**: the dot-call path checks arity positionally (`crates/piperine-language/src/types/value/call.rs:329-334`, "expected {n} argument(s)") and never wraps; the elaborator then refuses or emits ill-formed IR. The path call `S::o(s, ..)` goes through `bind_arguments` and works.
- **Evidence** (`c13a/b/c/j/k/l.msl`): `struct S { k: f64 }  impl S { fn o(self, a: Option<f64>) -> f64 { self.k + a.unwrap_or(10.0) } }`, in `analog`: `let s = S { k: 1.0 };`
  - `s.o(2.0)` -> `P0004 internal error: elaboration produced an ill-formed IR: calls S.m with 2 args, it takes 3 (body Top at c13a.msl:4:53)` + `P0004 ... argument of a call must be bool, found f64` (the method is named `m` in `c13a/b.msl`)
  - `s.o(a: 3.0)` -> the same two `P0004`
  - `s.o()` -> `E0141 expected 1 argument(s), found 0`
  - `s.o(Some(2.0))` and `s.o(x)` with `x: Option<f64>` -> `P0001 an expression the type checker gave no value type is not supported yet` (at elaborate)
  - `S::o(s, Some(2.0)) + S::o(s, 5.0) + S::o(s)` runs: `Top.n 2.000000e1` (correct). A trait method behaves the same (`c13f.msl`).
- **Severity**: missing feature + internal error (a user method with an `Option` parameter cannot be called as a method at all).
- **Confidence**: high.
- **Known overlap**: the `P0001` form is owned by L86 in `refusal/forms.rs:709`, but L86 is "a function with an `Option` parameter used as a value", not a method call; no GAPS row for the method call; nothing in STATE.md.
- **Options**: (a) route dot-calls through the same binder as path calls; (b) refuse by name with a GAPS row until then (the P0004 must go either way).
- **Recommendation**: (a).

### CD-15: float `%` is not implemented: `f64` is refused by `P0001`, `f32`/`f16`/`f128` reach an internal error `P0004`

- **Finding**: `p1a-2`
- **Severity tier**: 2, internal error or late failure
- **Owner of the fix**: spec-closure
- **Class**: RN (f64) + DV (other widths: internal error)
- **Spec**: §1.5.1 "The arithmetic operators `+`, `-`, `*`, `/` and `%` take two operands of one integer type
  or of one float type"; §1.5.22 "Float `%` is the remainder of the division truncated toward zero: exact,
  with the sign of the dividend." (`part_i_values.md:479-480, 555-557`)
- **Code**: `crates/piperine-language/src/types/value/expression.rs:386-401`: `%` accepts integers only and
  refuses through `ValueForm::OperatorRemainder` (`refusal/forms.rs:793`, `RefusalOwner::Unswept`). But
  `expression.rs:131` types `%` under an expected float type other than `f64`, so those pass the checker.
  Const: `evaluator/numbers.rs:441-455` has no `Rem` arm for reals.
- **Evidence**: `[e9]` `fn f(a: f64) -> f64 { a % 2.0 }` -> `P0001 operator `%` is not supported yet`.
  `[e10]` `fn f(a: f32) -> f32 { a % 2.0 }` -> `ok`. `[u1]` running `fn r32(a: f32, b: f32) -> f32 { a % b }`:
  `P0004 internal error: elaboration produced an ill-formed IR: the operands of a binary operator do not fit
  its types (function r32 at u1.msl:3:33)`; `[t3]` `[t4]` the same for `f16` and `f128`. `[t2]`
  `const C32: f32 = 7.5 % 2.0;` -> `P0001 this operator on a float in a `const` is not supported yet`.
- **Severity**: missing feature; internal error on three widths. **Confidence**: high.
- **Known overlap**: none found (no GAPS row names `%`).
- **Options**: (a) implement float `%` (checker, evaluator, IR, both backends); (b) refuse all four widths
  by name with a GAPS row and an owner until then.
- **Recommendation**: (b) at once (the `P0004` is a fail-loud breach), (a) as the fix.

### CD-16: `<`, `<=`, `>`, `>=` on `bool` and `str` are `E0180`; on `Option<bool>` an internal error; `() == ()` is `P0001`

- **Finding**: `p1a-3`
- **Severity tier**: 2, internal error or late failure
- **Owner of the fix**: spec-closure
- **Class**: DV (+ RN for `()`)
- **Spec**: §1.5.5 "The scalar types, `()`, strings, and the tuples, arrays and `Option`s of comparable types
  are comparable"; §1.5.23 "Integers compare by value and `false < true`. ... Strings order by their scalar
  values." (`part_i_values.md:487-491, 558-562`)
- **Code**: `crates/piperine-language/src/types/value/expression.rs:348-355`: the ordering operators accept
  `t.is_integer() || t.is_other_float()`, a composite with `PartialOrd`, else hold both operands to `f64`
  (`operands_of`, `:446-456`). `==` on `()` falls to `ValueForm::ComparisonOfValuesThatAreNeitherFloatBoolNorInteger`
  (`:377-380`, Unswept).
- **Evidence**: `[e1]` `fn f(a: bool, b: bool) -> bool { a < b }` -> `E0180 mismatched types: expected `f64`,
  found `bool`` (twice). `[e2]` `fn f() -> bool { "a" < "b" }` -> `E0180 ... expected `f64`, found `str``.
  `[e4]` `fn f() -> bool { () == () }` -> `P0001 comparison of values that are neither `f64`, `bool` nor an
  integer is not supported yet`. `[zk3]` (run) `emit("s", c: Some(!t) < Some(t));` -> `P0004 internal error:
  elaboration produced an ill-formed IR: operand of an operator must be f64, found bool`. Tuples and arrays of
  `bool` do order right (`[zk1]` `[zk2]`: `a=true`, `b=true`), and `"a" == "b"` checks (`[e3]`).
- **Severity**: missing feature; one internal error. **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) accept `bool` (and `str`, `()`) in the ordering operators and lower them; (b) amend
  §1.5.5/§1.5.23 to drop the order of `bool`, `str` and `()`.
- **Recommendation**: (a) for `bool` (cheap, and derived `PartialOrd` of a struct with a `bool` field
  already implies it); decide `str`/`()` with the user.

### CD-17: a wide integer (more than 64 bits) as an index or a const shift amount fails

- **Finding**: `p1a-9`
- **Severity tier**: 2, internal error or late failure
- **Owner of the fix**: spec-closure
- **Class**: DV (run: rustc refuses the generated source) + RN (const)
- **Spec**: §1.5.9 "In `e[i]`, `e` is an array and `i` has any integer type."; §1.5.4 "`<<` and `>>` take an
  integer on the left and an integer of any integer type on the right".
- **Evidence**: `[zd3]` (run) `signal big: Bit<UInt<100>> = ...; emit("s", a: a4[big]);` -> `error: rustc
  refused the generated source .../design.rs (a transpiler defect): error[E0599]: no method named `get`
  found for struct `WideUnsignedInteger<N, L>``; `[zd4]` the same for `Int<100>`. `[zf2]`
  `const X: u8 = [1u8, 2, 3, 4][1267650600228229401496703205375u100];` -> `P0001 an index that is not an
  integer in a constant expression is not supported yet` (`StructureForm::IndexThatIsNotInteger`, Unswept; a
  small `3u100` index is refused the same way, `[zf3]`). `[b3]` `const A: u8 = 3u8 << 1u128;` -> `P0001 an integer
  where an `f64` is required in a constant expression is not supported yet`
  (`ConstantForm::IntegerWhereFloatIsRequired`, Unswept; also `1u65`). At run the wide shift amount is
  right (`[b2]` `c5=0`), and a wide LEFT operand shifts right in both contexts.
- **Severity**: missing feature; one compiler crash; two misleading messages. **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) accept a wide index/amount (convert through `shift_amount`-like saturation) in the
  evaluator and the runtime; (b) refuse by name in the checker with a GAPS row.
- **Recommendation**: (a); it is one conversion in each place.

### CD-18: two traits that give one type a function of the same name cannot be built (transpiler refusal, no GAPS row)

- **Finding**: `p1b-11`
- **Severity tier**: 2, internal error or late failure
- **Owner of the fix**: spec-closure
- **Class**: RN
- **Spec**: §3.7.8: "It is also called by a path, `Tr::f(x)` or `T::f(x)`, where the trait need not be in scope."
- **Code**: `crates/piperine-transpile/src/print/library.rs:51` and `:327` ("two functions that print as `{name}`").
- **Evidence**: `j01c.msl`: `trait Tr { fn m(self) -> f64; }  trait Ur { fn m(self) -> f64; }  struct S { x: f64 }  impl Ur for S {..1.0}  impl Tr for S {..100.0}` with `v(n, gnd) +> Tr::m(S { x: 0.0 }) + Ur::m(S { x: 0.0 });`: `check` passes, `run --analysis op` -> ``error: `two functions that print as `s_dm`` has no Rust lowering yet: fn S.m @ j01c.msl:4:17``. An inherent `m` beside one trait `m` (`j01.msl`) fails the same way when both are called; the inherent one alone wins correctly (`j01b.msl`, 1.0).
- **Severity**: missing feature (refused loudly, at build, not at check).
- **Confidence**: high.
- **Known overlap**: none found in GAPS.
- **Options**: (a) mangle the trait into the printed name; (b) GAPS row + refusal at check.
- **Recommendation**: (a).

### CD-19: the result of `limit` read in a reaction is an internal error (P0004)

- **Finding**: `p4-2`
- **Severity tier**: 2, internal error or late failure
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: §14.7.5 (part_iv_behavior.md:1001): "Read in a reaction or an event argument, the result is `x`."
- **Code**: the lowering emits `Expression::Limit` into the reaction and the elaborator's own IR check refuses it:
  "limit outside the analog block of a body". In an event argument the form is refused by
  `AnalogForm::LetInArgumentOfEvent` (`crates/piperine-language/src/refusal/forms.rs:1266`, owner `Unswept`).
- **Evidence**: probe `d3`:
  ```
  module M(a: Electrical, out q: Bit<f64> = 0.0) { let lm = limit(v(a), |new, old| new); }
  analog for M { i(a) +> lm / 1k; }
  digital for M { on at(1m) { q <- lm; } }
  module Top() { signal a: Electrical; signal q: Bit<f64>; let m = M {}(a, q); }
  analog for Top { v(a) +> 2.0 + 1000.0 * now(); }
  ```
  `check d3.msl`: `P0004 internal error: elaboration produced an ill-formed IR: limit outside the analog block of a
  body (body M reaction 0 at d3.msl:2:14) ... this is a bug in the elaborator, not in the model`.
  Probe `d2` (`on cross(lm - 2.5) { .. }`): `P0001 a `let` in the argument of an event is not supported yet`.
- **Severity**: missing feature, reported as an internal error.
- **Confidence**: high.
- **Known overlap**: none found; the P0001 form is `Unswept`.
- **Options**: (a) lower a `limit` read outside `analog` to its input `x`; (b) refuse by name with a GAPS row.
- **Recommendation**: (a): the rule is one line and the value is defined.

### CD-20: an `at` whose argument is a continuous value input is P0004, not E0442

- **Finding**: `p4-3`
- **Severity tier**: 2, internal error or late failure
- **Owner of the fix**: spec-closure
- **Class**: DV (wrong diagnostic)
- **Spec**: §13 rule 11 (part_iv_behavior.md:568): "The argument of `at` MUST be a discrete expression ... The check
  is made per instance, after value inputs are substituted." Error row `E0442`.
- **Code**: `crates/piperine-language/src/types/carrier/event.rs:169` raises `E0442` on the written argument only;
  after substitution nothing checks, and the IR check fails.
- **Evidence**: probe `r3`:
  ```
  module Ev(in clk: Bit, t: f64, out q: Bit = false) { }
  digital for Ev { on at(t) { q <- true; } }
  module Top() { signal a: Electrical; signal clk: Bit = false; signal q: Bit; signal q2: Bit;
    let e = Ev {}(clk, 1u, q); let e2 = Ev {}(clk, v(a), q2); }
  analog for Top { v(a) +> 1.0; }
  ```
  `check r3.msl`: `P0004 internal error: elaboration produced an ill-formed IR: an `at` argument reads a probe: a
  discrete function reads no input (ABI §7.1) (body Top event 1 at r3.msl:3:141)`. Variant `r5` (value input
  `now() + 1.0`, the `at` in a body `let`): `P0004 ... reads time()`. The direct forms (`r6`, `h1`) give `E0442`.
  The sibling per-instance checks do work: `E0452` (`r4`), `E0458` (`w3`), `E0414` (`r2`).
- **Severity**: wrong diagnostic (internal error for a user error).
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) judge the lowered `at` argument per frame, as `delays.rs` does for `td`, and report `E0442`.
- **Recommendation**: (a).

### CD-21: `E0452` and `E0458` miss a `convolve` result and an element of an array of carriers

- **Finding**: `p4-4`
- **Severity tier**: 2, internal error or late failure
- **Owner of the fix**: spice-models (before phase 10; `convolve` and `delay` deny-lists)
- **Class**: AF (then an internal failure at build)
- **Spec**: §14.6.2 (part_iv_behavior.md:969): "Without `max`, `td` MUST be constant during an analysis: an
  expression over params, constants and the environment constant during an analysis." §14.14.1 (:1115): "A `steady`
  or a closure that reads a probe, a carrier, a core result or the environment of the solve is `E0458`".
- **Code**: `crates/piperine-language/src/elaboration/analog/delays.rs:56` (`constant_during_an_analysis`) lists the
  varying kinds and lets every other kind pass: `Expression::Convolution`, `CarrierElement`, `ElementPrevious`,
  `ElementChanged`, `ParamPrevious` and `Others` are not listed. `convolutions.rs:105` (`constant_but_its_own`)
  lists `Convolution` but not the element kinds.
- **Evidence**: probe `v4` (module `M(a, o)` with `tau`, bench `Top`):
  `analog for M { let y = convolve(v(a), K, 1.0, R); v(o) +> delay(v(a), y); }` : `check` prints `ok: v4`;
  `run v4.msl --analysis op` prints `error: the IR fails check() with 1 entries ... functions `delay0.max` (V8
  AccessNotAllowed): read 0 of aspect 1 is not allowed to DigitalFunction; check() refuses it`. Variant `v13`
  (`delay(v(a), y * 1e-3)`, `y` a body `let`): `check` ok. Probe `x1`
  (`signal ks: [Bit<f64>; 2] = [1u, 2u];` and `v(o) +> delay(v(a), ks[1]);`): `check` ok, `run` fails with
  `the analog function terms reads the array pin ks; analog code reads no array (ABI 7.3)`. Probes `x2`, `x3`
  (`steady` = `ks[1]`; closure `|lag| lag * ks[0]`): `check` ok, no `E0458`, `run` fails the same way. The scalar
  cases are refused as specified (`x4` carrier `E0452`, `v6` carrier `E0458`, `v11` `ddt`, `v12` `noise`).
- **Severity**: wrong diagnostic / accepts a forbidden form (`piperine check` passes; the build then fails with an
  internal message).
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) invert both predicates to an allow-list (literals, params, session parameters, the three constant
  environment reads, pure operators), so a new `Expression` kind is refused by default.
- **Recommendation**: (a).

### CD-22: a stream name with a dot reaches another instance's stream: no `E0605`, a bind failure with no code, or a record under the wrong instance

- **Finding**: `p6-3`
- **Severity tier**: 2, internal error or late failure
- **Owner of the fix**: spec-closure
- **Class**: AF (rule 12), with a wrong instance path (rule 1)
- **Spec**: §19 rule 12 "Within one stream, fields of the same name have the same type at every site" (`E0605`, elaboration); §19 rule 1 (instance path of the site); §19 rule 2 (names relative to the instance). The spec does not say whether a stream name may hold a `.`.
- **Code**: `crates/piperine-language/src/types/module/record.rs:181` checks `E0605` per module ("a field has one type per stream in a module"); the host splits `<instance path>.<stream>` at the pin path (`crates/piperine-api/src/record.rs`, `Streams::pins`).
- **Evidence**: `probes/p6/b12.msl`: `M` writes `emit("s", n: 1u8)`; `Bench` places `let m = M(clk)` and writes `emit("m.s", n: 2.5, extra: true)`. `pp.sh check b12.msl` is `ok`; `info` lists `Bench.m.s` twice (`n: f64, extra: bool` and `n: u8`); `run --analysis transient` ends with `error: the compiled design cannot bind: Digital: bind rule P4 broken: unequal layouts on net `Bench.m.s`: fused:0.Bench.m.s and fused:0.Bench.m.s`. With equal fields (`a1.msl`, `emit("zb.s", who: "bench", n: 0u8)` in `Bench`) the run passes and the record of the `Bench` site prints as `"instance":"Bench.zb","stream":"s"`.
- **Severity**: wrong diagnostic (no code, no location, after rustc) and a wrong instance on a record.
- **Confidence**: high on the behavior; medium on the class, since the spec is silent on `.` in a name.
- **Known overlap**: H17 (a stream named like a signal) is the neighbouring case; none for this one.
- **Options**: (a) refuse a `.` (or any non-identifier text) in a stream name by a code, with a spec sentence; (b) check `E0605` over the full stream path across modules and keep the site's instance.
- **Recommendation**: (a).

### CD-23: printing a param whose type is not a scalar fails with an internal message

- **Finding**: `p6-5`
- **Severity tier**: 2, internal error or late failure
- **Owner of the fix**: host-analyses (GAPS H4 neighbour)
- **Class**: DV
- **Spec**: §21 table: params `list`, `get`, `set`; §23.1 Resolution (`part_viii_host.md:133`) "a param no placement has given a value" is an absent cell, "an empty field in a text table"; "a host that cannot read one fails with the cause".
- **Code**: `crates/piperine-api/src/table.rs:53-62` `TableCell::decode_param` decodes `f64`, `bool` and integers up to 64 bits; any other type is `Failure::Backend("cannot decode a param of type .. from N bytes")`.
- **Evidence**: `probes/p6/m2.msl` (`opt: Option<f64>;` read by `opt.unwrap_or(1.0)`): `run --analysis op --print Bench.a --print Bench.r1.opt` and the same for `Bench.r2.opt` (bound to `2.0`) print `error: cannot decode a param of type Option<f64> from 9 bytes`. `h5.msl`: `--print Top.pat` (`Logic<4>`) gives `cannot decode a param of type t1 from 2 bytes`, `--print Top.p` (a struct) `... of type t0 from 16 bytes`, `--print Top.p.x` is `E0801`. Setting the same params works (`--param Bench.r1.opt=4.0` halves the current; `--param Top.pat=01zx` is accepted).
- **Severity**: missing feature behind an uncoded internal message (no code, a type printed as `t0`).
- **Confidence**: high.
- **Known overlap**: H4 lists what metadata lacks, not this.
- **Options**: (a) decode a param through `CompositeCell` as a carrier is decoded, an unbound `Option` an empty cell; (b) refuse by name with a GAPS row.
- **Recommendation**: (a).

### CD-24: a whole-array read of `DISCRETE_PIN_CHANGED` is one byte and receives a byte of the view struct

- **Finding**: `abi-2`
- **Severity tier**: 2, internal error or late failure
- **Owner of the fix**: new (ABI follow-up), or spec-closure
- **Class**: DV
- **Spec**: §7.1: "`Read.element` chooses an element of an array and is taken only by the three aspects of a
  discrete pin ... or `WHOLE_ARRAY` (`u64::MAX`), in which case the read holds an `ArrayView` (8.6)"
  (`part_iii_code.md:44-46`); §8.6 lets `ArrayView.read` serve `DISCRETE_PIN_CHANGED`.
- **Code**: `crates/piperine-abi/src/shape/builder.rs:319-326`: the view length (32) is given only to
  `DiscretePinValue | DiscretePinPrevious` with `WHOLE_ARRAY`; `DiscretePinChanged` is always `FLAG` (1). The
  validator accepts the read (`validate/specification.rs:271-275`). The digital solver then places it as
  `ReadPlace::Whole` (`crates/piperine-digital-solver/src/call_plan.rs:110`) and fills
  `out.copy_from_slice(&view.as_bytes()[..cell.length])` (`run.rs:359-362`): one byte, the low byte of
  `ArrayView.context`.
- **Evidence**: the three places above. Through the Rust builder the form is refused earlier
  (`read_array` records 32 bytes, `freeze` reports a byte-length mismatch), so only a raw shape reaches it; no test
  plants one (`shape/view.rs:546` holds the `VALUE` case only).
- **Severity**: wrong result (latent: no producer in the tree emits the form).
- **Confidence**: medium (not run; the text can also be read as "a view only for the two value aspects").
- **Known overlap**: none found.
- **Options**: (a) give the view length to all three aspects; (b) say in §7.1 that `WHOLE_ARRAY` is taken by
  `DISCRETE_PIN_VALUE` and `DISCRETE_PIN_PREVIOUS` only and refuse it on `DISCRETE_PIN_CHANGED` (V4).
- **Recommendation**: (b): the view already answers `CHANGED` per element, so a third whole read adds nothing.


## Tier 3: accepts what the specification forbids

### CD-25: private struct fields and private `impl` items are readable from anywhere, other crates included

- **Finding**: `p1b-2`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure
- **Class**: AF
- **Spec**: §3.4.13, `:1396`: "An item is visible in the namespace that declares it and in every namespace nested in that one. With `pub` it is visible wherever its namespace is. A field of a struct follows the same rule, field by field". §3.5.8 for crates. Not visible is `E0161` (Resolution `:1419`).
- **Code**: privacy is checked for namespace items and imports only (`pom/resolve/imports.rs:131`, `pom/resolve/context.rs:198-224`). `pom/resolve/members.rs:404-413` (`visible`) is the module-item rule of §8.2.8; no code reads `public` of a struct field or of an `impl` item at a use.
- **Evidence** (project `proj/`, `util/src/lib.msl`: `pub struct Pt { pub x: f64, y: f64 }  pub fn mk(x: f64) -> Pt {..}  impl Pt { fn priv_m(self) -> f64 { self.y } const SECRET: f64 = 5.0; fn make() -> Pt {..} }`), `app` body each alone:
  - `v(n, gnd) +> util::mk(1.0).y;` -> `ok: app (3 crates, 1 runs)`
  - `util::mk(1.0).priv_m()` -> ok; `util::Pt::SECRET + util::Pt::make().x` -> ok; `let p = util::Pt { x: 1.0, y: 2.0 };` -> ok
  - same in one crate with `mod a { .. }` (`f07b/c/d.msl`, `k03.msl`): ok. Control: `util::hidden()` (private fn) -> `E0161 hidden is private`.
- **Severity**: accepts silently (encapsulation rule not enforced).
- **Confidence**: high.
- **Known overlap**: none found (GAPS, STATE, G.n).
- **Options**: (a) enforce at member resolution (field access, struct expression, pattern, method, associated item) with `E0161`; (b) amend the spec to make fields and impl items always as visible as the type.
- **Recommendation**: (a).

### CD-26: `const fn` has no meaning: a const expression calls any function, and a `const fn` body is not held to §3.9.3

- **Finding**: `p1b-3`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure
- **Class**: AF
- **Spec**: §3.9.3 `:1798`: "A const expression **MUST NOT** ... call a function that is not `const fn`". §3.9.4 "Its body holds only what rule 2 allows." Error row `E0188`: "a `const fn` whose body holds a form rule 3 forbids".
- **Code**: `FnData.is_const` (`pom/declaration.rs:235`) is read only by the printer and reflection (`msl/print/items.rs:147`, `pom/reflect/items.rs:78`); no file of `types/` or `elaboration/` reads it.
- **Evidence**: `g03.msl`: `fn plain(x: f64) -> f64 { x * 2.0 }  const fn cf(x: f64) -> f64 { plain(x) }  const K: f64 = plain(1.0);  const L: f64 = cf(1.0);` with `v(n, gnd) +> K + L;`, `run --analysis op` -> `Top.n 4.000000e0`. `g05.msl`: `const fn bad(a: Electrical) -> f64 { v(a) }  const fn bad2() -> f64 { now() }` -> `ok: g05`.
- **Severity**: accepts silently.
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) check `const fn` bodies at definition and require `const fn` callees in const contexts (`E0188`); (b) amend the spec: every function elaboration can evaluate is callable, `const` is optional documentation.
- **Recommendation**: decide (b) or (a) explicitly; today the keyword is decoration.

### CD-27: an inherent `impl` is accepted in a crate that does not declare the type, and on the built-in types

- **Finding**: `p1b-4`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure
- **Also a self-contradiction**: listed in `self_contradictions.md`
- **Class**: AF (+ SC)
- **Spec**: §3.7.7 `:1638`: "`impl T { … }`, without a trait, is written in the crate that declares `T`; the built-in types of §1 take no such `impl`." `E0187` row: "an `impl` in a crate that §3.7.7 does not allow".
- **Code**: `types/traits/coherence.rs:56-58` runs `impl_crate_rule` (`:160`) for trait impls only; an inherent impl has no crate check.
- **Evidence**: `b10.msl`: `impl f64 { fn twice(self) -> f64 { self * 2.0 } }` with `v(n, gnd) +> (1.5).twice();`, run -> `Top.n 3.000000e0`. Project `proj/app`: `use util::Pt; impl Pt { fn twice(self) -> f64 { self.x * 2.0 } }` with `util::mk(1.0).twice()`, `run` -> `Top.n 2.000000e0`. Control: `impl Default for bool {..}` -> `E0187 ... neither the trait nor the type (§3.7.7)`.
- **SC**: the spec's own std writes `impl bool { .. }`, `impl<const N: usize> Float<N>`, `impl<T, const N: usize> [T; N]` (`part_vii_stdlib.md:2782`, `std/numbers.msl:185`), which §3.7.7 forbids without an exception for `std` (§3 rule 10 only says "a function of an inherent `impl` of `std` may be `extern \"intrinsic\"`").
- **Severity**: accepts silently (the Resolution at `:1670` gives the reason the rule exists).
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) `E0187` for an inherent impl on a value type of another crate or a built-in type outside `std`, and one spec sentence exempting `std`; (b) drop the rule from the spec.
- **Recommendation**: (a).

### CD-28: a named argument in a call through a closure or a function value is accepted and its name ignored

- **Finding**: `p1b-6`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure
- **Class**: AF
- **Spec**: §3.2.16 `:1195`: "A call through a closure or a generic `Fn` bound is positional only." (`E0140` is what the `Fn` bound case raises.)
- **Code**: the `Fn`-bound case is refused (`E0140 a call through an Fn bound takes its arguments by position (§3.2.16)`, `c10b.msl`); the call of a local holding a closure or a function has no such check.
- **Evidence**: `c10c.msl`: `let g = |x: f64, y: f64| x - y; v(n, gnd) +> g(1.0, zzz: 2.0);`, run -> `Top.n -1.000000e0`. `c10d.msl`: `fn h(x: f64, y: f64) -> f64 { x - y }` ... `let g = h; ... g(1.0, y: 2.0)` -> `-1.000000e0`.
- **Severity**: accepts silently (a misspelled or misordered name binds by position).
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) `E0140` as for the `Fn` bound.
- **Recommendation**: (a).

### CD-29: several definition errors are reported only when the item is used

- **Finding**: `p1b-9`, also reported as `p1a-5` (a struct or enum that nothing names is not checked at all), also reported as `p2-8` (the declaration rules of a nature that need elaboration are raised only when a reached module uses the nature), also reported as `s1-10` (`#[derive(PartialEq)]` on a struct with a `Logic` field is refused only where the struct is used), also reported as `s2-9` (a declaration nothing reads is not judged: a `const` that panics or names a missing file, a derive that breaks H.8)
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure
- **Class**: AF
- **Spec**: `E0187` row `:1677` ("a generic parameter list in which a parameter without a default follows one with a default, or a const parameter is neither an integer nor `bool`"; "`#[derive(Default)]` on a type with a field that does not"); `E0188` ("a constant that depends on itself"); `E0104` (a panic while a const expression is evaluated); §0.3 rule 3 (an implementation MUST reject). The repo's own bar is `crates/piperine-cli/tests/projects/unreached_errors` (one error per unreached item kind).
- **Evidence** (each file has nothing else but the usual `Top`, all print `ok`):
  - `h05.msl`: `struct P1<T = bool, U> { a: T, b: U }  struct P2<const X: f64> { a: f64 }  struct P3<T, T> { a: T }` -> ok. Used (`h05a/b/d.msl`) -> `E0187 the generic parameter U has no default but follows T ... (§3.8.4)`, `E0187 the const parameter X has a type that is neither an integer nor bool (§3.8.3)`.
  - `e05b.msl`: `#[derive(Default)] struct S { a: bool }` -> ok. With `S::default()` (`e05c.msl`) -> `E0187 #[derive(Default)] on struct S: the field a of type bool does not implement Default (H.8 rule 4)`.
  - `g01.msl`: `const C: f64 = C + 1.0;` -> ok; `g02.msl`: `const Z: u32 = 1 / 0;` -> ok. Read from `Top` -> `E0188 ... depends on itself` (`f12b.msl`), `E0104 ... division by zero` (`k05.msl`).
- **Severity**: accepts silently (until first use; a library crate ships the error to its user).
- **Confidence**: high.
- **Known overlap**: GAPS S3 (closed) was the same class for generic modules; nothing for these.
- **Options**: (a) check generic lists and derives at every declaration and evaluate every `const` item of the crate once; (b) document as lazy.
- **Recommendation**: (a).

### CD-30: a trait method is found by `x.f()` without the trait being in scope

- **Finding**: `p1b-10`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure
- **Class**: AF
- **Spec**: §3.7.8 `:1641`: "A function of a trait is called as a method, `x.f()`, where the trait is in scope: declared in, imported into, or reached through the prelude from the namespace of the call."
- **Evidence**: `k01.msl`: `mod a { pub trait Hid { fn hid(self) -> f64; } pub struct P { pub x: f64 } impl Hid for P { fn hid(self) -> f64 { 4.0 } } }` and in `Top`: `let p = a::P { x: 1.0 }; v(n, gnd) +> p.hid();` (no `use a::Hid;`) -> `ok`. Across crates (`proj/`, `util::mk(1.0).hid()` with `Hid` not imported) -> `ok: app (3 crates, 1 runs)`.
- **Code**: method lookup goes over every impl of the receiver's type (trait table), with no scope filter; no path:line pinned.
- **Severity**: accepts silently; also makes G.67 (two traits in scope) reachable without either in scope.
- **Confidence**: high on behavior, medium on impact.
- **Known overlap**: G.67 is adjacent (ambiguity), not this.
- **Options**: (a) filter trait candidates by scope (`E0161` naming the trait to import); (b) amend §3.7.8 to "wherever an impl applies".
- **Recommendation**: user decision; (b) is the cheap consistent one.

### CD-31: `impl Nature for T` / `impl Fn for T` and a repeated generic name are accepted

- **Finding**: `p1b-13`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure
- **Class**: AF
- **Spec**: §3.7.12 `:1655`: "The bounds of the language itself are `Nature` and the `Fn` bounds; they take no `impl`." §3.8.4: "The names of one list are distinct".
- **Evidence**: `h04b.msl`: `struct S { x: f64 }  impl Nature for S { }  impl Fn for S { }` -> `ok`. (`k04.msl`: the impl has no effect, `f::<S>()` for `W: Nature` is still `E0187`.) `h05.msl`: `struct P3<T, T> { a: T }` -> ok; used (`h05c.msl`, with `fn f3<T, T>(x: T) -> T`) it gives only follow-on `E0180`/`E0181`, nothing about the duplicate.
- **Severity**: accepts silently / wrong diagnostic. The spec gives neither a code (SS for the code: `E0187` and `E0162` are the natural ones).
- **Confidence**: medium-high.
- **Known overlap**: none found.
- **Options**: (a) `E0187` for the impl, `E0162` for the repeated name, and name both codes in the spec tables.
- **Recommendation**: (a).

### CD-32: `= value` on an `in` port: §8.1.7 forbids it, §23.1 rule 9 uses it, the code accepts it on every `in` port and ignores it below the top

- **Finding**: `p2-3`, also reported as `p3-3` (`= value` on an `in` port: §8.1.7 forbids it, §23.1 rule 9 uses it, the code accepts it on every `in` port)
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure (user decides the rule)
- **Also a self-contradiction**: listed in `self_contradictions.md`
- **Class**: SC + AF
- **Spec**: §8.1.7 (`part_iii_structure.md:135`): "`= expr` in a port ... is allowed on an `out` port and on a port of a
  resolved nature. It is an error on an `in` port" (`E0311`). §23.1 rule 9 (`part_viii_host.md:83`): "A top-level `in`
  port starts as §3.3.4 says: its `= value`, else the value the host gave it". §5.2.3 (`part_ii_carriers.md:280`): "A
  carrier's initial value is given once, by its driver. For a top-level `in` port the driver is the host". `E0223`: "an
  initial value given by a module that does not hold the drive".
- **Code**: `crates/piperine-language/src/types/module/module.rs:62-66` type-checks the default of any `in` or `out`
  carrier port ("An `in` port of a top level starts at its written value too"), top or not.
- **Evidence** (`k6c.msl`):
  ```
  module C(in a: Bit = true) {}
  digital for C { on a.changed() { emit("a", now: a, before: a.prev()); } }
  module Top() { signal s: Bit = false; let c = C(s); }
  ```
  `ok: k6c`; the run prints `@0 Top.c a now=false before=false`: the port's `= true` is dropped without a diagnostic.
  `k6b.msl` (`in a: Bit = false` beside other ports) is accepted the same way.
- **Severity**: spec contradiction; silent accept. **Confidence**: high (behavior), medium-high (contradiction; Part III
  and VIII are other scans' scope, cross-check with them).
- **Known overlap**: none found in GAPS/STATE; G-list line 401 cites §23.1 rule 9 as in force.
- **Options**: (a) amend §8.1.7: allowed on an `in` port as the value it starts at when it is a top-level port, and
  `E0311` (or `E0223`) when an instance connects it; (b) keep §8.1.7, drop the `= value` clause of §23.1 rule 9 and raise `E0311`.
- **Recommendation**: (a) plus the diagnostic on a connected `in` port.

### CD-33: an alias may target a core primitive

- **Finding**: `p3-5`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spice-models (`alias`)
- **Class**: AF. **Confidence**: high.
- **Spec**: §8.6.2 "A core primitive, a function, a type or a nature is not a target (`E0380`)."
  (part_iii_structure.md:852-853).
- **Code**: `crates/piperine-language/src/pom/resolve/names.rs:252` returns for any `DeclarationKind::Module`,
  and `ddt`, `cross`, ... are `extern "intrinsic"` modules of `std`.
- **Evidence** (`i02b.msl`): `alias A = ddt { };` with `let t = A;` in a body: `ok`. `i02.msl`
  (`alias A = ddt; alias C = cross;`, then `A(v(s, gnd))` in `analog`) gives no `E0380`, and the placement is
  `P0001 this expression is not supported yet`. A `fn`, `struct`, `enum`, `const`, `trait` and nature target are
  `E0380` (`h02.msl`).
- **Severity**: wrong diagnostic / accepts silently. **Known overlap**: none found.
- **Options**: (a) `E0380` when the target module is `extern "intrinsic"`; (b) allow it in the spec (a core
  module has no params, so the alias is a rename) and make the placement work.
- **Recommendation**: (a).

### CD-34: the values of an alias block are checked only when a placement uses them

- **Finding**: `p3-7`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spice-models (`alias`)
- **Class**: AF. **Confidence**: medium-high.
- **Spec**: §8.6.4 "Each value is a const expression ... of the param's type under the call rule" and "a bound
  value never reads one (`E0321`)" (part_iii_structure.md:856-859); the rule is on the alias, not on its use.
- **Code**: the bindings are typed and folded at the placement
  (`crates/piperine-language/src/elaboration/structure/reach/placement_params.rs`); only names (`E0320`, `E0161`)
  are checked at the alias.
- **Evidence**: `i01.msl` `alias K3 = Resistor { r: true };` with no placement: `ok`. `i01e.msl`
  (`alias K3 = Resistor { r: true }; alias K4 = Resistor { r: now() };` placed as `K3(s, gnd) { r: 1k }` and
  `K4(s, gnd) { r: 1k }`): `ok`. Placed without the replacement, `i01b.msl` is `E0180` and `i01d.msl` `E0352`/`E0321`.
- **Severity**: accepts silently; a card library (`std::spice`) would ship an ill-typed alias unseen.
- **Known overlap**: none found. §8.6.8 gives a MAY for `where` only.
- **Options**: (a) type and fold each alias block once at the alias; (b) state in §8.6.4 that the check is per
  placement.
- **Recommendation**: (a).

### CD-35: an alias in the type position of an `impl`, and generic arguments nobody checks

- **Finding**: `p3-10`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spice-models (`alias`)
- **Class**: AF. **Confidence**: medium (impl), high (arguments).
- **Spec**: §8.6.11 "An alias is not a type ... an alias there is `E0382`"; §8.6.12 "Their bounds are checked as
  a module's are (§3.8)" (part_iii_structure.md:881-885); §3.8.7 `E0187` for a wrong number of arguments.
- **Code**: `crates/piperine-language/src/pom/resolve/names.rs:262-272` is not reached for an `impl` target; the
  generic arguments are checked against the module of the alias, so with a module that is not generic nothing
  is checked.
- **Evidence**: `h19.msl` `alias K = Resistor { r: 1k }; impl K { fn f() -> f64 { 1.0 } }`: `ok`. `h14.msl`
  `impl Tr for K { }`: `P0001 alias item used as a type is not supported yet`. `h22b.msl`
  (`alias K<const N: u32> = Resistor { r: 1k };` placed as `K::<3, 4> { }(s, gnd)`, `K(s, gnd)` and
  `K::<true>(s, gnd)`): `ok`. `h17.msl` `K::<u8>(s, gnd)` on an alias with no generics: `ok`; `h18.msl`
  `Resistor::<u8>(s, gnd) { r: 1k }` on a module with no generics: `ok`. With a generic module the count is
  checked (`h22c.msl`: `E0187 K takes at most 1 generic arguments, found 2`).
- **Severity**: accepts silently. **Known overlap**: none found; the `Resistor::<u8>` case belongs to §3.8.7.
- **Options**: (a) `E0382` on both `impl` forms; check the arguments of an alias against the alias's own
  parameter list, and reject arguments on an item that has none; (b) none.
- **Recommendation**: (a).

### CD-36: two `impl`s of one operator trait for one type and one `Rhs` are accepted when one of them leaves the arguments to their defaults

- **Finding**: `s2-3`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure
- **Class**: AF
- **Spec**: H.10 rule 2, `appendix_h_library.md:268`: "For one operator trait, one type and one `Rhs`, at most one `impl` exists (`E0187`), so `Out` follows from the operands." §22.7 rule 4: "an `impl` that writes none (`impl BitAnd for Logic<N>`) is `BitAnd<Logic<N>, Logic<N>>`".
- **Code**: `crates/piperine-language/src/types/traits/coherence.rs:93-99`: `overlap_rule` compares the first *written* trait argument of the two impls (`entry.trait_arguments[..min(1)]`, lowered as written). `impl BitAnd for S` has `[]`, `impl BitAnd<S, bool> for S` has `[S]`; they differ, so no `E0187`. For `Not`, whose only parameter is `Out`, the first argument is not an `Rhs` at all.
- **Evidence**: probe `q_169`: `struct S { a: u8 } impl BitAnd for S { fn bitand(self, rhs: S) -> S { .. } } impl BitAnd<S, bool> for S { fn bitand(self, rhs: S) -> bool { true } }` with `let z = s & s;` in a reaction: `ok: q_169`. Control, probe `q_182`: the same two impls written `BitAnd<S, S>` and `BitAnd<S, u8>` give `E0187 × two `impl`s of `BitAnd` apply to `S`: at most one may (§3.7.6)`. Probe `q_184`: `impl Not for S` plus `impl Not<bool> for S` gives no `E0187`; the use `!s` then fails with `E0180 × mismatched types: no `impl Not` of `S` takes `the right operand` as its right operand`. Probe `q_183`: `#[derive(PartialEq)]` plus `impl PartialEq<S, u8> for S` gives no `E0187` either (the use reports `expected `bool`, found `u8``).
- **Severity**: accepts silently; which `impl` an operator then calls is not defined by the spec.
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) apply the defaults (§3.8.7) before comparing, and compare `Rhs` only for the traits that have one (every impl of `Not` for one type overlaps); count a derive as an impl; (b) none other consistent with H.10 rule 2.
- **Recommendation**: (a).

### CD-37: `cross` and `at` placed in a `fn` body are accepted

- **Finding**: `ab-1`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure

**Class**: AF
**Spec**: B.2.2 row "placing `cross`, `at`" has `fn`: **no** (`appendix_b_grammar.md:140`); section
8.3.4 "a `fn`, a method, a closure | no | a function places no instance" (`part_iii_structure.md:514`);
`E0350` "a placement in a `fn`, a method, a closure or a reaction body" (`part_iii_structure.md:583`).
**Code**: `crates/piperine-language/src/types/analog/analog.rs:126-158` (`judge_core_place`) refuses a
`Structure`-class core module in `TypeCheckContext::Function` with `E0350`; `cross` and `at` do not
reach that arm (`ddt` in the same position does: probe `b2/fn_ddt.msl` gives `E0350`).
**Evidence**: `b2/fn_cross.msl`
```
fn f(x: f64) -> Event { cross(x) }
nature Bit { value: bool }
module M(p: Electrical, in a: Bit) { }
digital for M { on f(v(p)) { } }
module Top() { signal x: Electrical; signal a: Bit = false; let m = M(x, a); }
```
prints `ok: fn_cross (2 crates, 0 runs)`. Variant `b3/fn_at.msl` (`fn f() -> Event { at(1n) }`, used
as `on f() { }`) prints `ok: fn_at (2 crates, 0 runs)`. A closure in a reaction is refused
(`b3/fn_cross_closure.msl`: `E0443`, `E0450`).
**Severity**: accepts silently (what the placed event does at run time was not run).
**Confidence**: high that it is accepted; medium-high that the spec forbids it (footnote 4 of B.2.2
opens a `fn` that returns `Event` only to `s.changed()` and `settle()`).
**Known overlap**: GAPS section 10 row "A lexical, B grammar": "the placement matrix B.2 is enforced
for the subset only" (no L-row names this cell).
**Options**: (a) refuse with `E0350` as section 8.3.4 says; (b) amend B.2.2 and section 8.3.4 so a
`fn` that returns `Event` may place `cross`/`at` (one instance per call site).
**Recommendation**: (a), unless the std library relies on it (grep `std/` for a `fn .. -> Event` that
calls `cross` or `at` before deciding).

### CD-38: `ddt` and `delay` placed in a definition or an `in` argument are accepted

- **Finding**: `ab-2`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure

**Class**: AF
**Spec**: B.2.2 row "placing `ddt`, `delay`, `limit`, `noise`, `convolve`", column "definition, `in`
argument": **no** (footnote 3) (`appendix_b_grammar.md:138`) and the Resolution "`inertial` may appear
in a definition; `since` and `ddt` may not" (`appendix_b_grammar.md:154`). Section 8.3.4 says a
placement in a definition is allowed when "the result MUST be a discrete expression (§8.2.5)"
(`part_iii_structure.md:510`).
**Code**: `types/analog/analog.rs:132`: `(CoreFunctionClass::Structure, TypeCheckContext::Analog |
TypeCheckContext::Module) => {}`: the module body is one context, a `let` and a definition are not
told apart.
**Evidence**: `b2/def_ddt.msl`
```
nature Bit { value: bool }
module M(p: Electrical, out y: Bit = false) { y = ddt(1.0) > 0.5 after 1n; }
module Top() { signal x: Electrical; signal y: Bit; let m = M(x, y); }
```
prints `ok: def_ddt (2 crates, 0 runs)`. Variants: `b3/def_delay.msl`
(`y = delay(r, 1n) > 0.5 after 1n;`) and `b3/in_arg_ddt.msl` (`G(ddt(1.0))` for an `in` port of a
discrete nature) both print `ok`. A probe or `now()` in the same position is refused (`E0336`).
**Severity**: accepts silently.
**Confidence**: medium (the cell reads "no" with a footnote that begins "Only when", so the cell itself
is awkward; the Resolution is plain for `ddt`).
**Known overlap**: GAPS section 10, "B.2 is enforced for the subset only".
**Options**: (a) refuse with the code of section 8.2.5 (`E0336`); (b) state in B.2.2 that the cell is
"yes" when the argument is constant, and drop "and `ddt`" from the Resolution.
**Recommendation**: (a).

### CD-39: upper-case radix prefixes `0X`, `0O`, `0B` are accepted

- **Finding**: `ab-4`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure

**Class**: AF
**Spec**: A.8 rule 1 "The prefix is lower case." and `INT_LITERAL ::= ... '0x' HEX_DIGITS | '0o' ... |
'0b' ...` (`appendix_a_lexical.md:285,315`).
**Code**: `msl/lexer.rs:903-906` and `:1022-1025` match `"0x" | "0X"`, `"0o" | "0O"`, `"0b" | "0B"`.
**Evidence**: `v/v_upper_prefix.msl`
```
fn f() -> u8 { 0XfF + 0B1 + 0O7 }
module Top() { let a = f(); }
```
prints `ok: v_upper_prefix (2 crates, 0 runs)`; `l1/upper_hex.msl`, `upper_bin.msl`, `upper_oct.msl`
pass one by one.
**Severity**: accepts silently (Rust rejects these too). **Confidence**: high.
**Known overlap**: none found (GAPS, STATE, tests).
**Options**: (a) `E0900` unknown literal suffix; (b) amend rule 1.
**Recommendation**: (a): drop the three upper-case arms.

### CD-40: a prefixed literal with no digit (`0x_`, `0b_`, `0o__`) is accepted as 0

- **Finding**: `ab-5`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure

**Class**: AF
**Spec**: A.8 rule 2 "a prefixed literal has at least one digit after the prefix";
`HEX_DIGITS ::= ( HEX_DIGIT | '_' )* HEX_DIGIT ( HEX_DIGIT | '_' )*` (`appendix_a_lexical.md:292,316`).
**Code**: `msl/lexer.rs:1031-1038` (`classify_with_base`): `_` counts as a digit, so `digits_end` is
not 0 for `0x_`; `integer_value` (`:923-927`) then folds no digit to 0.
**Evidence**: `v/v_bin_underscore.msl`
```
fn f() -> u8 { 0b_ + 0o__ + 0x_u8 }
module Top() {}
```
prints `ok: v_bin_underscore (2 crates, 0 runs)`. `0x` alone is `E0900` (`l1/hex_empty.msl`).
**Severity**: accepts silently, value 0. **Confidence**: high.
**Known overlap**: none found.
**Options**: (a) require one real digit (`E0900`). **Recommendation**: (a).

### CD-41: `\u{...}` takes more than six digits and a leading underscore

- **Finding**: `ab-7`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure

**Class**: AF
**Spec**: A.8 rule 11 "`\u{H…}` ... (one to six digits). Any other escape is `E0900`"; `ESCAPE ::=
... '\u{' HEX_DIGIT ( HEX_DIGIT | '_' )* '}'` (`appendix_a_lexical.md:302,348`). (The production has
no upper count, the rule has: a small gap inside A.8.)
**Code**: `msl/lexer.rs:842-851`: strips every `_`, parses any number of hex digits, checks only
`char::from_u32`.
**Evidence**: `v/v_u8digits.msl` (`fn f() -> str { "\u{00000041}" }`, eight digits): `ok: v_u8digits
(2 crates, 0 runs)`; `l2/esc_u7digits.msl` (seven digits) and `l2/esc_u_lead_underscore.msl`
(`"\u{_41}"`) pass. `\u{}`, `\u{D800}`, `\u{110000}`, `A`, `\x80`, `\q` are `E0900` as the rule says.
**Severity**: accepts silently. **Confidence**: high.
**Known overlap**: none found.
**Options**: (a) count the digits (1 to 6) and require the first to be a digit. **Recommendation**: (a).

### CD-42: value forms no production derives are accepted: `(,)`, `1..=`, `S { a, .., }`

- **Finding**: `ab-8`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure

**Class**: AF
**Spec**: index section 0.4 rule 2 "Source text that no production derives is a parse error";
B.3.7 `primary ::= '(' ')' | '(' expr ',' ...`, `type ::= '(' ')' | ...`,
`range_expr ::= or_expr ( '..' or_expr? | '..=' or_expr )? | '..' or_expr? | '..=' or_expr`,
`pat1 ::= pat_bound ( '..' pat_bound? | '..=' pat_bound )?`,
`path '{' ( IDENT ( ':' pat )? ',' )* '..'? '}'`.
**Code**: `parser/expression.rs:456-470` (zero elements then an optional comma);
`parser/expression.rs:244-262` (`range_operator().then(operand.or_not())` for both operators);
`parser/pattern.rs:69-72` and `:118-125`.
**Evidence**: `v/v_empty_tuple_let.msl` (`let t: () = (,);`): `ok`; `g2/af_empty_tuple_comma.msl` and
`v/v_empty_tuple_ty.msl` (`fn f(a: (,))`) pass. `v/range_open.msl`
```
fn f() -> u8 { let r = 1..=; 0 }
fn g(a: u8) -> u8 { match a { 1..= => 0, _ => 1 } }
module Top() { let k = f() + g(1); }
```
prints `ok: range_open (2 crates, 0 runs)`. `v/v_struct_pat_rest_comma.msl`
(`match s { S { a, .., } => a }`): `ok`.
**Severity**: accepts silently (Rust rejects all three). **Confidence**: high.
**Known overlap**: none found.
**Options**: (a) reject at parse (`E0900`). **Recommendation**: (a).

### CD-43: hardware forms no production derives are accepted

- **Finding**: `ab-9`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure

**Class**: AF
**Spec**: B.3.2 `behavior_block ::= 'analog' names? 'for' ... '{' ( stmt | contribution )* '}'` (no
`attrs`, no tail expression); A.4 rule 1 lists where a doc comment or attribute goes and a behavior
block is not in the list; `names ::= '<' IDENT ( ',' IDENT )* '>'`; `sigtype ::= 'flip'? path
generic_args? | ...`.
**Code**: `parser/item.rs:531-533` (every item kind takes `meta`; only `pub` is refused for a behavior
block); `parser/msl.rs:513-518` (`allow_trailing`); `parser/type_syntax.rs:201-203` (`flip` prefixes
any type, itself included); `parser/expression.rs:853` (`StatementTail::Last` in every block).
**Evidence**: `v/beh_doc.msl`
```
module R(p: Electrical, n: Electrical) { }
/// doc
analog for R { }
#[doc = "x"]
digital for R { }
module Top() { let r = R(gnd, gnd); }
```
prints `ok: beh_doc (2 crates, 0 runs)`. `v/v_names_trailing.msl` (`analog<T, U,> for Inv<T, U> { }`)
passes; `v/v_flipflip.msl` (`module M(b: flip flip B) {}`): `ok`; `b2/analog_tail_expr.msl`
(`analog for M { v(p) }`): `ok: analog_tail_expr (2 crates, 0 runs)`.
**Severity**: accepts silently; the doc comment on a block is the one a user would write on purpose.
**Confidence**: high for the acceptance; medium that the doc comment is meant to be refused.
**Known overlap**: none found.
**Options**: (a) add `attrs` to `behavior_block` and to A.4 rule 1 (and say where the doc goes in
metadata), refuse the other three; (b) refuse all four.
**Recommendation**: (a).

### CD-44: an attribute's shape is not checked: `#[doc("x")]`, `#[doc]`, `#[derive = "Repr"]`, `#[repr = "u8"]`

- **Finding**: `ab-10`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: spec-closure

**Class**: AF
**Spec**: A.1 attribute table lists `#[derive(…)]`, `#[repr(uN)]`, `#[derivative(f, …)]`, `#[link(…)]`,
`#[doc = "…"]`; "An attribute that is not in this table is an error" (`appendix_a_lexical.md:102-112`);
A.6 `E0904`.
**Code**: `types/attributes.rs:55-63,99`: the catalogue keys on the attribute's name and the kind of
item; the argument form is not looked at.
**Evidence**: `v/v_doc_attr_forms.msl`
```
#[doc("x")]
fn f() -> u8 { 0 }
#[derive = "Repr"]
struct S { a: u8 }
#[repr = "u8"]
enum E { A }
#[doc]
fn g() -> u8 { 0 }
module Top() { let a = f() + g(); }
```
prints `ok: v_doc_attr_forms (2 crates, 0 runs)`. `#[doc = 1 + 2]` passes too (`l3/attr_expr_arg.msl`).
Unknown names and wrong items are `E0904` (`#[cfg(test)]`, `#[allow(..)]`, `#[inline]`,
`#[derive(Repr)]` on a `fn`, `#[repr(u8)]` on a `struct`). Side note: in a lone file with no top the
check stops at `P0011` before `E0904` is reported.
**Severity**: accepts silently (a `#[derive = "Repr"]` derives nothing). **Confidence**: medium (the
table can be read as naming attributes, not shapes).
**Known overlap**: none found.
**Options**: (a) check the shape per row, `E0904`; (b) say in A.1 that only the name and the item are
checked.
**Recommendation**: (a).

### CD-45: a second writer of a crossing, an operating-point variable, a limit or a delay is accepted, last one wins

- **Finding**: `abi-8`
- **Severity tier**: 3, accepts what the specification forbids
- **Owner of the fix**: new (ABI follow-up), or spec-closure
- **Class**: SS
- **Spec**: §6.3 and §10 name one writer for a term's value and for a strength only ("one writer per term value and
  per strength of a small-signal source"); condition 5 covers the kernel aspects. Nothing is said for
  `CROSSING_VALUE`, `OPERATING_POINT_VARIABLE_VALUE`, `LIMIT_VALUE`, `LIMIT_PROPOSED`, `TERM_DELAY`.
- **Code**: `crates/piperine-analog-solver/src/device/plan.rs:912-926`: `... .value = at`, `.proposed = at`,
  `.limited = at`, `.delay = at` overwrite; only `TermValue` (`918-922`) and the strength (`935-943`) refuse.
- **Evidence**: the code above; no test plants two writers of a crossing.
- **Severity**: wording only.
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) extend the bind rule of §10 to every written facet of an analog table and refuse; (b) state
  that the last function in table order wins.
- **Recommendation**: (a).


## Tier 4: missing feature (refused though the specification allows it)

### CD-46: an exhaustive `match` over an integer wider than 126 bits needs a `_`

- **Finding**: `p1a-4`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: §1.8.6 "for an integer type, every value of its range, by literals and ranges"
  (`part_i_values.md:763-766`); §1.1.2 "it has no upper limit".
- **Code**: `crates/piperine-language/src/types/pattern/cover.rs:110-111`: the integer cover runs only for
  `n <= 126` (it holds bounds in `i128`); wider types fall to the "cannot list" case.
- **Evidence**: `[zc5]` `fn f(c: u128) -> u8 { match c { 0..=5 => 1, 6.. => 2 } }` -> `E0184 a `match` over
  `u128` is not exhaustive: `_` is not covered (§1.8.6)`; the same for `i128` `[zc7]`, `UInt<127>` `[zc10]`,
  `Int<127>` `[zc11]`, `UInt<200>` `[zc8]`. `UInt<65>` `[zc4]`, `Int<65>` `[zc12]`, `u64` `[zc1]` pass.
- **Severity**: missing feature (a valid program is refused with the wrong reason). **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) run the cover over `DynamicInteger` bounds; (b) say in §1.8.6 and Appendix C.2 that
  widths past 126 need a `_`.
- **Recommendation**: (a); `u128`/`i128` are named types of §1.

### CD-47: `encode`/`decode` do not resolve on a concrete type, only through a generic `T: Repr`

- **Finding**: `p1a-6`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: DV (E0161 for a method that exists) / RN on tuples
- **Spec**: §2: `Repr` declares `fn encode(self)` and `fn decode(levels)`; rule 1 "The built-in layouts are
  those of the table"; rule 8 "The built-in and derived `encode` and `decode` move levels unchanged";
  §1.5.10 method lookup includes "the functions of the traits in scope that the type implements".
- **Code**: method lookup has no row for `encode` on built-in or derived types; a tuple refuses through
  `ValueForm::MethodOn` (`refusal/forms.rs:764`, Unswept).
- **Evidence**: `[r1]` `fn f(x: u8) -> [bool; 8] { x.encode() }` -> `E0161 no method `encode` on `u8``; the
  same on `bool` `[r2]`, `f64` `[r3]`, `[u8; 2]` `[r5]`, `Option<u8>` `[r6]`, a `#[derive(Repr)]` struct
  `[r7]` and enum `[r8]`. `[r4]` tuple -> `P0001 method `encode` on `(u8, bool)` is not supported yet`.
  `[r9]` `S::decode(l)` on a derived struct -> `E0187 `[bool; 8]` does not implement the trait that gives
  `decode`` + `E0188`. `[q16]` `u8::decode(l)` -> `P0001 an unresolved name`. `[r16]` a hand-written
  `impl Repr for S` whose `encode` calls `self.a.encode()` -> `P0001 method `encode` on `u8``. Through a
  generic it works: `[r12]` `fn g<T: Repr>(x: T) -> [bool; T::WIDTH] { x.encode() }` called with a `u8` is
  `ok`, and `[y1]` `[z3]` `[z4]` give the layouts of the table (below).
- **Severity**: missing feature with a misleading code (`E0161` says the method does not exist).
  **Confidence**: high.
- **Known overlap**: none found (GAPS has no row for `encode`/`decode`; `generics/levels.msl` tests only
  the generic path).
- **Options**: (a) resolve `encode`/`decode`/`WIDTH` on every type with `Repr`; (b) refuse by name with a
  GAPS owner.
- **Recommendation**: (a); the hand-written `impl Repr` of §2 rule 2 (one-hot, Gray) cannot be written over
  its fields without it.

### CD-48: a plain enum's explicit discriminants must fit `ceil(log2(V))` bits; negative ones and `#[repr(uN)]` with N > 64 are `P0001`

- **Finding**: `p1a-7`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: DV (+ RN, + SS for the derived case)
- **Spec**: §1.3.7 "A variant may carry a discriminant ... The discriminant is a const expression of an
  integer type." (no bound); `E0111` row: "`#[repr(uN)]` with a discriminant that does not fit `N` levels, or
  two equal discriminants"; §2 rule 5 gives `ceil(log2(V))` to "a derived enum without `#[repr(uN)]`" and
  does not say what an explicit discriminant past it is (silent).
- **Code**: `crates/piperine-language/src/types/value/enums.rs:86-128`: every enum, derived or not, gets
  `tag_levels` (`:132-134`) and `value >> levels != 0` is `E0111` (`:116-118`); the discriminant folds as
  `u128` (`:104`), else `GenericsForm::DiscriminantOfThatIsNotIntegerLiteral`; `repr_width` keeps `1..=64`
  (`:150`), else `GenericsForm::ReprOtherThanSizedInteger` (both Unswept).
- **Evidence**: `[q1]` `enum Op { Add = 4, Sub = 5 } fn f() -> u8 { Op::Sub as u8 }` -> `E0111 the
  discriminant 4 of `Add` does not fit the 1 levels of the tag (§2 rule 5)` (no `Repr`, no `#[repr]`).
  `[o14]` `enum Op { Add = -1, B }` -> `P0001 a discriminant of `Add` that is not an integer literal, a
  `const` or integer arithmetic of them is not supported yet`. `[q3]` `#[repr(u100)]` -> `P0001 `#[repr(..)]`
  other than `#[repr(uN)]` with `N` from 1 to 64`. With `#[repr(u8)]` the same enum checks (`[q4]`).
- **Severity**: a valid program refused with a wrong code. **Confidence**: high for the plain enum, medium
  for what the spec wants of a derived enum without `#[repr]`.
- **Known overlap**: none found.
- **Options**: (a) bound discriminants only where a tag exists (derived `Repr`), and let the widest
  discriminant choose the tag ("`#[repr(uN)]` and explicit discriminants choose the tag", §2 rule 2);
  (b) state in §1.3.7/§2 rule 5 that without `#[repr(uN)]` a discriminant fits `ceil(log2(V))` bits and is
  not negative.
- **Recommendation**: ask the user; (b) is the cheapest consistent text, (a) matches §1.3.7 as written.

### CD-49: inference from uses (§1.4.4) works for an integer literal only: `None`, `[]` and a float literal do not wait for their uses

- **Finding**: `p1a-8`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: §1.4.4 "Where the initializer does not fix its own type (a literal without a suffix, `None`, an
  empty array `[]`, a closure parameter), the uses of the binding in the same body fix it. A type that the
  body does not fix ... is `E0181`." (`part_i_values.md:368-373`)
- **Evidence**: `[j5]` `fn f() -> u8 { let x = 1; let y: u8 = x; y }` -> `ok` (integer literal waits).
  `[j6]` `fn f() -> f32 { let x = 1.5; let y: f32 = x; y }` -> `E0180 mismatched types: expected `f32`,
  found `f64``. `[j2]` `fn f() -> Option<u8> { let x = None; let y: Option<u8> = x; y }` -> `E0180
  mismatched types: `None` has no type here: write it where an `Option<T>` is expected` (also `[j3]` as an
  argument, `[zi5]` in a reaction). `[h37]` `let x = []; let y: [u8; 0] = x;` -> `E0181 an empty array has no
  element type: write the type where it is used`. An unused `let x = None;` is `E0180`, not `E0181` (`[h35]`).
- **Code**: not read line by line; only bare integer literals are typed late (`expression.rs`
  `literal_last`, `block_waits`), and the `None` and `[]` messages are raised at the `let`.
- **Severity**: missing feature / wrong code. **Confidence**: high (four variants).
- **Known overlap**: none found.
- **Options**: (a) defer `None`, `[]` and unsuffixed float literals as integer literals are; (b) narrow
  §1.4.4 to "an integer literal without a suffix and a closure parameter".
- **Recommendation**: (b) is the cheapest consistent option if the user accepts annotating; otherwise (a).

### CD-50: `_` as a type is refused where §1.2.12 allows it, and is `P0001` where it is forbidden

- **Finding**: `p1a-11`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure (Unswept sweep)
- **Class**: RN (+ wrong code)
- **Spec**: §1.2.12 "`_` in a type ... is allowed in the annotation of a `let` or of a closure parameter and
  in the generic arguments of an expression, and nowhere in the signature of an item"; `E0181` row "or `_` in
  the signature of an item".
- **Evidence**: `[h32]` `fn f() -> u8 { let x: _ = 1u8; x }`, `[h33]` `let x: [_; 2] = [1u8, 2];`, `[j7]`
  `|x: _| x` -> `P0001 inferred type `_` is not supported yet` (`ValueForm::InferredType`, Unswept).
  `[h28]` `fn f(a: _) -> u8`, `[h29]` `-> _`, `[h30]` `const C: _ = 1;` -> the same `P0001`, where the spec
  wants `E0181`. `g::<_>(1u8)` works (`[j8]`).
- **Severity**: missing feature / wrong diagnostic. **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) implement `_` in `let` and closure annotations and raise `E0181` in signatures; (b) GAPS
  row with an owner.
- **Recommendation**: (a) for the `E0181` half now (a code swap), (b) for the rest.

### CD-51: a string pattern and a unit-struct pattern are refused

- **Finding**: `p1a-13`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure (Unswept sweep)
- **Class**: RN
- **Spec**: §1.6.3 "A literal pattern is an integer, a float, a string, `true` or `false`"; §1.6.5 "A path
  pattern names a `const`, a unit struct or a variant without fields"; §1.8.6 names "a string" among the
  types that need a final `_`.
- **Evidence**: `[k19]` `fn f(c: str) -> u8 { match c { "a" => 1, _ => 0 } }` -> `P0001 `match` expression
  over `str` is not supported yet` plus a stray `E0180 mismatched types: expected `str`, found `str``
  (`ValueForm::MatchExpressionOver`, Unswept). `[k48]` `struct U; fn f(c: U) -> u8 { match c { U => 1 } }`
  -> `P0001 `struct` item as a pattern is not supported yet` (`PatternForm::AsPattern`, Unswept).
- **Severity**: missing feature (and one nonsense secondary message). **Confidence**: high.
- **Known overlap**: none found. **Options/Recommendation**: GAPS rows with owners; drop the `str`/`str`
  secondary diagnostic.

### CD-52: a literal inside a generic struct or enum constructor defaults to `i32` against the required type

- **Finding**: `p1a-14`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: §1.4.2 "Without a suffix it takes the integer type its position requires, and `i32` when the
  position requires none."
- **Evidence**: `[x3]` `struct W<T> { v: T } fn f() -> W<u8> { W { v: 1 } }` -> `E0180 mismatched types:
  expected `struct `W<u8>``, found `struct `W<i32>``; `[x1]` `[x2]` the same for
  `enum Maybe<T> { Nothing, Just(T) }` and `Maybe::Just(1)`, also under `let m: Maybe<u8> = ..`. The prelude
  `Option` is right (`[x4]` `fn f() -> Option<u8> { Some(1) }` is `ok`), so a model's own generic type is
  typed by another path (§1.2.8 says a model's `Option` is "another enum", yet it should type alike).
- **Severity**: a valid program refused. **Confidence**: medium (borders §3.8 inference; I did not read
  that code).
- **Known overlap**: GAPS §9 lists "generic enums" as a hole of Part I, without an L-row.
- **Options**: (a) pass the expected type into generic constructor inference; (b) GAPS row.
- **Recommendation**: (a), with the §3.8 owner.

### CD-53: `impl ForeignTrait for LocalModule` is refused with `E0187`

- **Finding**: `p1b-5`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: §3.7.4 "`impl Tr for T` implements the trait `Tr` for the value type, nature or module type `T`"; §3.7.7 "written in the crate that declares `Tr` or in the crate that declares `T`".
- **Code**: `types/traits/coherence.rs:162-165`: `type_crate` is computed only for `Struct | Enum | Nature`; a module type gives `None`, so only the trait's crate passes.
- **Evidence** (project `proj/`, util: `pub trait Sized2 { fn size(self) -> f64; }`; app): `use util::Sized2; module Mine(a: Electrical) { }  impl Sized2 for Mine { fn size(self) -> f64 { 1.0 } }` -> `E0187 impl Sized2 for module Mine is written in a crate that declares neither the trait nor the type (§3.7.7)` (lib.msl:6:1). `Mine` is declared in `app`.
- **Severity**: wrong diagnostic on a legal form (swappable modules across packages, §8.4).
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) add `DeclarationKind::Module(_)` to the match at `coherence.rs:163`.
- **Recommendation**: (a).

### CD-54: an array length or const generic argument accepts only literals, const names and arithmetic; `if`, a block, a `const fn` call are refused

- **Finding**: `p1b-7`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: §3.9.2 `:1792`: a const expression is built from "... blocks, `if`, `match` and loops, closures, the methods of Appendix H, and calls of `const fn` functions"; `E0188` is for "an array length ... or a const argument that is not a const expression".
- **Code**: `types/value/lengths.rs:59-96` (`fold_length`, `ConstFolder::fold`: a POM-only integer folder following const names); failure is `E0180 expected a constant array length` (`types/value/aggregate.rs:430`) or `E0188 ... must be one the checker folds` (`types/generics/substitution.rs`, `const_term`).
- **Evidence**: `g08d.msl`: `const M: usize = if true { 2 } else { 3 };  const K: usize = { let a = 1; a + 1 };` with `let b = [1.0; M]; let c = [1.0; K];` -> `E0180 mismatched types: expected a constant array length, found M` (and `K`). `g08b.msl`: `const fn dbl(x: usize) -> usize { x * 2 }  const M: usize = dbl(1);  [1.0; M]` -> same `E0180`. `g08e.msl`: `fill::<{ dbl(1) }>()` -> `E0188 a generic argument that is a constant must be one the checker folds`. Control `g08a.msl`: `const M: usize = 1 + 1;` runs. The same consts used as values evaluate fine (`g07.msl` runs a `for`, a closure and a `match` in consts).
- **Severity**: missing feature, and the wrong code (`E0180` type mismatch for a legal const expression).
- **Confidence**: high on behavior; medium-high on the reading (the spec names no subset for lengths).
- **Known overlap**: none found in GAPS/STATE (H9 only mentions lengths read from params).
- **Options**: (a) fold lengths and const arguments with the elaboration evaluator; (b) keep the subset and refuse by name (`P0001`) with a GAPS row.
- **Recommendation**: (b) now, (a) later.

### CD-55: a `const` item's name is refused as a const generic argument ("found a type")

- **Finding**: `p1b-8`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: §3.8.5 `:1735`: "A const argument is a literal, a literal with `-`, a single name, or a block `{ N + 1 }` for any other const expression."
- **Code**: `types/generics/substitution.rs:266-276`: a lone name parses as a type node and is accepted only when it names a const *parameter* (`const_parameter_named_by`, `:300`); any other name is `E0187 takes a constant here, found a type`.
- **Evidence**: `h11_3.msl`: `fn f<const N: i32>() -> f64 { N as f64 }  const K: i32 = 4;` `f::<K>()` -> `E0187 N takes a constant here, found a type (§3.8.5)`. `h12a.msl`: `struct Z<const N: usize> { a: [f64; N] }  const K: usize = 2;  let z: Z<K> = ..` -> same. Controls: `f::<{ K + 1 }>()` runs (5), `f::<M>()` with `M` a const parameter runs (`h12b.msl`).
- **Severity**: wrong diagnostic on a legal form (workaround `{ K }`).
- **Confidence**: medium-high ("a single name" is not restricted to parameters in the text).
- **Known overlap**: none found.
- **Options**: (a) accept a name that resolves to a `const` item; (b) amend §3.8.5 to "the name of a const parameter".
- **Recommendation**: (a).

### CD-56: `v(a, gnd)` inside a function is `E0450`

- **Finding**: `p1b-12`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: §3 class table `:924` (a solve-reading function "probes (`v(a)`, `i(a, b)`)"); §3.4.2 (`gnd` is a core name, needs no import); §14.1.2 "`b` left out is `gnd`".
- **Code**: `types/analog/analog.rs:65-69`: in a function a probe is allowed only when every operand is a handle (`probes_only_handles`); `gnd` is none.
- **Evidence**: `d02b.msl`: `fn q(a: Electrical) -> f64 { v(a, gnd) }` called from `analog` -> `E0450 a probe is allowed in an analog block and a module body only`. `d02d.msl`: `v(a)` in the same function runs (`Top.m 3.000000e0`); `d02a.msl`: `v(a, b)` with two handles runs.
- **Severity**: wrong diagnostic (legal spelling refused; the message is also untrue for a function).
- **Confidence**: medium-high.
- **Known overlap**: none found. (`i(a, b)` read in a function is `P0001 flow probe read as a value`, the L73 family.)
- **Options**: (a) treat `gnd` as a legal probe operand in a function.
- **Recommendation**: (a).

### CD-57: `Default::default()` (a trait function with no `self`, by the trait's path) is `P0001` under an Unswept form

- **Finding**: `p1b-15`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure (Unswept sweep)
- **Class**: RN
- **Spec**: §3.3.4 writes the value as "`Default::default()` of the type"; §3.7.8 allows `Tr::f(x)`.
- **Code**: `refusal/forms.rs:1691` `GenericsForm::CallOfTraitFunctionWithNoReceiver`, owner `Unswept`.
- **Evidence**: `e06.msl`: `let t: (Option<f64>, ()) = Default::default();` -> `P0001 a call of a trait's function with no self is not supported yet`. `S::default()` (type path) works.
- **Severity**: missing feature (loud). **Confidence**: medium (the spec never shows the trait-path form in a fence of these sections).
- **Known overlap**: Unswept, no GAPS row. **Options**: GAPS row under `spec-closure`, or infer `Self` from the required type. **Recommendation**: GAPS row.

### CD-58: `impl Resolve` on a generic nature ignores the nature's arguments

- **Finding**: `p2-2`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: §4 rule 12 ("A nature may have generic parameters"), §4 rule 8 (`V` MUST be the nature's `value` type; a drive
  picks the `impl` by the type it drives), §5.2 ("a resolved carrier is a carrier of a discrete nature that does [implement `Resolve`]").
- **Code**: `crates/piperine-language/src/types/analog/nature.rs:44-45` and `nature_rules.rs:41` key the `impl`s by
  `ImplTarget::Declared(nature)`, the declaration, with no substitution of the carrier's type arguments.
- **Evidence** (`r2b.msl`):
  ```
  nature Sum<T: Repr> { value: T }
  impl<T: Repr> Resolve<T> for Sum<T> { fn resolve<const N: usize>(d: [T; N]) -> T { d[0] } }
  module Top() { signal s: Sum<f64> = 1.0; signal c: Bit = false; }
  digital for Top { on c.rise() { s <- 2.0; } }
  ```
  `E0180 mismatched types: expected T, found f64: a drive of Sum is a T (its impl Resolve, §5.2.15)` (twice). With no
  drive (`r2d.msl`) it is `P0001 a resolved carrier whose drive type has no value in the IR` (form
  `ResolvedCarrierWhoseDriveTypeHasNo`, Unswept). Variant `r2c.msl`: `impl Resolve<f64> for Sum<f64>` makes
  `signal t: Sum<u8> = 3;` resolved too: `E0180 expected f64, found an integer literal: a drive of Sum is a f64`.
- **Severity**: missing feature reported as a type error of the model. **Confidence**: high on the behavior, medium that
  the spec means generic resolved natures to work (no spec example writes one; nothing forbids it).
- **Known overlap**: none found.
- **Options**: (a) substitute the nature's arguments into `X`/`V` and decide "resolved" per instantiation; (b) refuse
  `impl Resolve` on a nature with generic parameters by name with a GAPS row; (c) spec sentence forbidding it.
- **Recommendation**: (b) now (cheap, loud), (a) when a model needs it.

### CD-59: the flow probe of a potential branch read in the reverse order (`i(b, a)`) is refused

- **Finding**: `p2-5`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure (Unswept sweep; GAPS L73 neighbour)
- **Class**: RN (form `AnalogForm::FlowProbeReadAsValue`, `refusal/forms.rs:1250`, Unswept)
- **Spec**: §6 rule 3: "every probe and contribution on `(a, b)` is that branch, and `(b, a)` is the same branch
  reversed." §6 rule 13: "`flow(b, a) == -flow(a, b)`".
- **Evidence** (`k8b.msl` runs, `k8c.msl` differs only in the probe order):
  ```
  module Src(a: Electrical, b: Electrical, o: Electrical) { }
  analog for Src { v(a, b) +> 2.0; i(o) +> v(o) - i(b, a); }
  ```
  `P0001 flow probe read as a value is not supported yet` at `i(b, a)`. With `i(a, b)` it runs (`Top.o -2.000000e-3`).
  Variant `k8d.msl`: contribution written `v(b, a) +> -2.0`, probe `i(a, b)`: the same `P0001`. Contributions do fold
  across orders (`k8e.msl`: `i(a, b) +> 3m; i(b, a) +> 1m` nets 2 mA; `k8f.msl`: `v(a, b) +> 2.0; v(b, a) +> 1.0` gives 1 V).
- **Severity**: missing feature (loud). **Confidence**: high.
- **Known overlap**: GAPS L73 covers the flow of a branch with no potential contribution, not this one.
- **Options**: (a) match the probe to the branch in either order and negate; (b) GAPS row.
- **Recommendation**: (a), it is a sign.

### CD-60: an access alias with `gnd` first (`v(gnd, a)`) is refused

- **Finding**: `p2-6`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure (Unswept sweep)
- **Class**: RN (form `AnalogForm::ProbeThroughAccessThatNamesSeveralNatures`, `refusal/forms.rs:1285`, Unswept)
- **Spec**: §6 rule 8: "`gnd` takes the nature of the other node." §6 rule 11: `gnd` "may be ... named in a branch".
  §6 rule 12: "`potential(b, a) == -potential(a, b)`".
- **Evidence**: `module R(a: Electrical, b: Electrical) {}` / `analog for R { i(a, b) +> v(a, b) - 1.0 + v(gnd, a); }`
  (`q_v_gnd__a_.msl`): `P0001 probe through an access that names several natures is not supported yet`. The generic
  spelling `potential(gnd, a)` and the contribution `i(gnd, a) +> 1.0` (`k7.msl`) are accepted; `v(a, gnd)` is accepted.
  `v(gnd)` alone gets the same `P0001`.
- **Severity**: missing feature (loud; `-v(a)` works). **Confidence**: high.
- **Known overlap**: none in GAPS.
- **Options**: (a) resolve the alias by the second node when the first is `gnd`; (b) GAPS row; (c) spec: the first
  argument of an alias is never `gnd`.
- **Recommendation**: (a).

### CD-61: a bundle as a function parameter other than `self` is refused

- **Finding**: `p2-7`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure (Unswept sweep)
- **Class**: RN (form `ValueForm::StructItemUsedAsTypeHasCarrier`, `types/value/aggregate.rs:76`, Unswept)
- **Spec**: §7 rule 13: "A function takes a bundle as a handle (§3.1). Through a handle every field is read-only".
  §3 rule 7 (`part_i_values.md:950`): "A parameter of a nature or bundle type is a handle".
- **Evidence** (`b8.msl`):
  ```
  struct Inner { out a: Bit = false, in b: Bit = false }
  fn g(x: Inner) -> bool { x.a }
  module Top() { signal s: Inner; signal q: Bit; q = g(s); }
  ```
  `P0001 struct item used as a type: Inner has a carrier field, a bundle is not supported yet`. Variant `b8d.msl`
  (`impl Diff { fn vd(self, other: Diff) -> f64 ... }`) gives the same at `other: Diff`, plus `E0264 a bundle is not a
  value: it is no operand, argument or result` at the call. `fn g(x: Bit)` (`b8c.msl`) and `impl Diff { fn vd(self) }` pass.
- **Severity**: missing feature (loud). **Confidence**: high.
- **Known overlap**: GAPS QC3 is about arrays of carriers as parameters only; GAPS line 427 claims bundles 95 %.
- **Options**: (a) name a bundle type in any parameter position as `bundle_handles.rs` does for `self`; (b) GAPS row.
- **Recommendation**: (b) now, (a) with `spec-closure`. The `E0264` text "no ... argument" should not survive (a).

### CD-62: an alias value over the alias's own const generic is refused (`P0001`)

- **Finding**: `p3-4`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spice-models (`alias`)
- **Class**: RN. **Confidence**: high.
- **Spec**: §8.6.4 "Each value is a const expression over constants (§3.9) and the alias's own const generics
  (§3.8)" (part_iii_structure.md:856).
- **Code**: form `ValueForm::GenericParameterReadAsValue`, `crates/piperine-language/src/refusal/forms.rs:730`,
  owner `Unswept`.
- **Evidence** (`i04b.msl`):
  ```
  module G<const N: u32>(p: Electrical) { r: f64 = 1.0; }
  analog<N> for G<N> { i(p, gnd) +> v(p, gnd) / r; }
  alias K<const N: u32> = G::<N> { r: (N as f64) * 2.0 };
  module Top() { signal s: Electrical; let x = K::<3>(s); }
  ```
  `P0001 a generic parameter read as a value is not supported yet` at `N` of line 3 (elaborate). Control
  `i04d.msl` (`{ r: 2.0 }`) is ok, and the same expression as a default or in a placement of a generic module
  (`i04c.msl`) is ok.
- **Severity**: missing feature. **Known overlap**: none found in GAPS; no test of §8.6.12 reads a generic in a value.
- **Options**: (a) evaluate the alias's bindings under the substitution of the alias's generic arguments; (b) a
  GAPS L-row with an owner (`spice-models`).
- **Recommendation**: (a), else (b).

### CD-63: a parent cannot read a `pub` signal or `pub let` declared in a generation `for`

- **Finding**: `p3-8`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure (GAPS L94 neighbour)
- **Class**: DV (a type error for a legal read) and RN. **Confidence**: high.
- **Spec**: §8.2.23 "An item declared in a generation `for` makes an array"; §8.2.8 "`pub` on an item makes it
  visible to the parent as `inst.name`" (part_iii_structure.md:352, 357).
- **Code**: typeck gives the reached item its element type, not the array; `ValueForm::NameWithNoValueHere`
  (`refusal/forms.rs:772`, `Unswept`) for the `let`.
- **Evidence**: `g06.msl`
  `module M(in a: Bit) { for k in 0..3 { pub signal q: Bit = false; } }` (+ a reaction), parent `y = m.q[1];`:
  `E0180 mismatched types: expected an array, found bool`. `g03c.msl` (a `pub signal x: Electrical` in
  `for k in 2..5`, parent `v(m.x[2], gnd)`): `E0180 ... expected an array, found node of nature Electrical`.
  `g08b.msl` (`for k in 0..3 { pub let w = ...; }`, parent `m.w[1]`): `P0001 a name with no value here is not
  supported yet`; `g08c.msl` (`pub let z = w[1];` in the child, parent `m.z`): the same `P0001`, while `z` read
  inside the child runs (`g07c.msl`). A generated instance is reached (`m.c[1].sn`, `g06g.msl`).
- **Severity**: missing feature with a misleading diagnostic.
- **Known overlap**: GAPS L94 is the neighbour (a module with generated nodes that a parent reads *through*);
  it does not name the read of the generated item itself, and its refusal text is not what is printed.
- **Options**: (a) widen L94 to these reads and print a refusal by name in place of `E0180`; (b) implement the
  reach of a generated array.
- **Recommendation**: (a) now, (b) with `spec-closure`.

### CD-64: `ddx`, `ac_stim` and `bound_step` are refused in a body `let`, a value input and a `fn`; the spec says three things

- **Finding**: `p4-5`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure (user decides the rule)
- **Also a self-contradiction**: listed in `self_contradictions.md`
- **Class**: DV, with an SC inside
- **Spec**: §14.2.1 (:850): "`ddx` is allowed in `analog`, and in a body `let` or value input that only `analog`
  reads (Appendix B.2.2, note ²)"; §14.3.1: "`ac_stim` is allowed where `ddx` is". Appendix B.2.2
  (appendix_b_grammar.md:137,147-152): row "`ddx`, `ac_stim`": `let`, value input "yes ²", `fn` "yes ¹" ("The `fn` is
  then callable only where the construct itself is allowed"), with a Resolution. §14 rule 2 (:779): "A core `fn`
  follows §3: a function that calls one is callable only where that primitive is allowed." E0450 row (:807):
  "Reached through a function, it is that call's `E0122`". §3 rule 6 (part_i_values.md:946): "`bound_step` is a
  function of the analog class, judged where it is called."
  Against these: the §14 table (:747, :758) says "`analog`" alone; §14.10.1 (:1051) "a call anywhere else is
  `E0450`"; §22.8 rule 3 (part_vii_stdlib.md:2314) "allowed in `analog` alone".
- **Code**: `crates/piperine-language/src/types/analog/analog.rs:148-156`: every `CoreFunctionClass::Analog` call
  outside an `analog` block is `E0450`, a module body and a `fn` included. Tests hold it:
  `types_analog/analog_operators.rs:53` (body `let`), `types_analog/analog.rs:140` and `:169` (`fn`).
- **Evidence**: probe `m4`:
  ```
  module Top() { signal a: Electrical; signal b: Electrical; let gm = ddx(v(a) * v(a), v(a)); }
  analog for Top { v(a) +> 3.0; i(b) +> v(b) - gm; }
  ```
  `check`: `E0450 `ddx` is not allowed in a module body`. `m5` (`let st = ac_stim(1.0);` read by `analog` only):
  `E0450 `ac_stim` is not allowed in a module body`. `m6` (both in a value input): two `E0450`. `m7`
  (`fn stim(m: f64) -> f64 { ac_stim(m) }`, `fn cap(dt: f64) { bound_step(dt); }`, both called from `analog`):
  `E0450 `ac_stim` is not allowed in a `fn` or a closure`, `E0450 `bound_step` is not allowed in a `fn` or a closure`.
- **Severity**: missing feature (a model cannot name a small-signal gain in the body or factor a stimulus into a
  function), and a spec that needs one sentence chosen.
- **Confidence**: high that the code and §14.2.1 / B.2.2 disagree; medium on which side the user wants (the tests
  were written on purpose after `code-clarity` T107).
- **Known overlap**: none found in GAPS, STATE or Appendix G.
- **Options**: (a) implement §14.2.1 / B.2.2: an analog-class function makes its caller (a `fn`, a body `let`, a
  value input) analog-only, misuse is `E0122` at the call / `E0450` at the reader; add the class to the §3 table;
  (b) amend the spec to "in `analog` alone, written there": strike note ² and its Resolution, footnote ¹ for this
  row, the `E0122` clause of the E0450 row and "judged where it is called" in §3 rule 6.
- **Recommendation**: ask the user; (b) is the cheaper consistent option, (a) is what four spec places say.

### CD-65: a contributing loop over a param is `E0416` unless something else makes the param structural

- **Finding**: `p4-6`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: DV (with a hole in §8.1.2)
- **Spec**: §11 rule 12 (:142): "A loop that contains a contribution or a placement MUST have a constant trip count
  (§8.3.4)." §8.3.4 (part_iii_structure.md:516): "a loop whose trip count is not a constant | no | loops over params
  and constants are unrolled". §8.1.2 names "the trip count of a loop that places instances" as structural, and is
  silent on a loop that only contributes.
- **Code**: `crates/piperine-language/src/elaboration/analog/unroll.rs:200-213` folds the bounds over
  `frame_bindings` (`elaborator/queries.rs:168`), which hold only the params already found structural; a param read
  only by a contributing loop is not among them, so the fold fails and `E0416` is reported.
- **Evidence**: probe `b11`:
  ```
  module L(a: Electrical) { n: u8 = 2; }
  analog for L { for j in 0..n { i(a) +> v(a); } }
  module Top() { signal a: Electrical;  let s = L { n: 4 }(a); }
  analog for Top { i(a) +> -1.0;}
  ```
  `check`: `E0416 a loop that holds a contribution must have a constant trip count: its bounds are not expressions
  over params and constants (§11 rule 12, §8.3.4)` (the message contradicts the source: the bound is the param `n`).
  Variant `b15` adds `for j in 0..n { let r = R {}(a); }` to the body of `L`: the same analog loop is then accepted
  and `run --analysis op` gives `Top.a 1.250000e-1` (8 unit conductances). Variant `b13` (the loop holds a `ddt`)
  is accepted. `b12` (a `const` and a literal bound) is accepted.
- **Severity**: missing feature, with a diagnostic that says the wrong thing.
- **Confidence**: medium-high (the behavior is certain; whether the user reads "constant" as "param or constant" for
  a contribution loop rests on §8.3.4's wording).
- **Known overlap**: none found.
- **Options**: (a) make the trip count of a contributing loop a structural read (one more clause in §8.1.2, one more
  demand in the structural pre-pass); (b) keep the refusal, say in §11 rule 12 that the count reads constants and
  structural params only, and fix the message.
- **Recommendation**: (a): it is what `b13` and `b15` already do.

### CD-66: `changed()` on a field or an element of one carrier is not available

- **Finding**: `p4-7`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: DV (field: wrong code) and RN (element)
- **Spec**: §13 rule 13 (:572): "`changed()` applies to a discrete carrier, an element or field of one, a bundle
  field, and a param." §13 rule 15: "On an element or field it follows those levels."
- **Code**: a field: ordinary method lookup on the field's value type, `E0161`. An element of a carrier of an array
  value: `AnalogForm::MethodOnThisReceiver` (`crates/piperine-language/src/refusal/forms.rs:1275`, owner `Unswept`).
- **Evidence**: probe `q1` (first version): `signal st: Bit<St> = St { n: 0, f: false };` with
  `on st.n.changed() { c <- c + 1; }` : `E0161 no method `changed` on `u8``. Probe `q2`:
  `signal v: Bit<[u8; 2]> = [0, 0];` with `on v[1].changed() { .. }` : `P0001 method `changed` on this receiver is
  not supported yet`. In the same file `signal lines: [Bit; 2]` with `on lines[1].changed()` (an array of carriers,
  §5.1.7) is accepted, and commits to `st.n` and `arr[1]` work (`g1`).
- **Severity**: missing feature; for the field a wrong diagnostic (a language error for a form the spec allows).
- **Confidence**: high.
- **Known overlap**: none found in GAPS; the element form is one of the 496 `Unswept`.
- **Options**: (a) implement per-level `changed()`; (b) refuse both by name (`P0001`) with one GAPS row and an owner.
- **Recommendation**: (b) now, (a) with `spec-closure`.

### CD-67: a tolerance of `convolve` or a `max` of `delay` that is constant during an analysis but not a literal, param or operator over them is P0001

- **Finding**: `p4-8`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spice-models (`convolve`)
- **Class**: RN
- **Spec**: §14.14.2 (:1122): "`reltol` and `abstol`, when given, MUST be constant during an analysis, as `max` of
  `delay` is (§14.6.2)"; constant during an analysis is "params, constants and the environment constant during an
  analysis" (§14.6.2, §14.4.1). No error code is given for a tolerance that varies.
- **Code**: `crates/piperine-language/src/elaboration/digital/events.rs:366-391` (`optional_constant`,
  `constant_or_param`): literals, params, constants, unary, binary, cast and parentheses only; anything else is
  `AnalogForm::ThatIsNotConstantOrParam` (forms.rs:1292, `Unswept`).
- **Evidence**: probe `v2` (`convolve(v(a), K, 1.0, R, Some(tau.abs()))`) and `v3`
  (`..., temperature().unwrap_or(300.0) * 1e-6)`): `P0001 a `convolve` reltol that is not a constant or a param is
  not supported yet`. Probe `v10` (`delay(v(a), tau, tau.abs())`): `P0001 a `delay` max that is not a constant or a
  param is not supported yet`. The test `elab_analog/convolve.rs:93` holds the same `P0001` for a tolerance that
  reads a probe, which the spec forbids (a MUST with no code: the "not supported yet" wording is wrong there).
- **Severity**: missing feature (small); wording for the forbidden case.
- **Confidence**: high.
- **Known overlap**: the form is `Unswept`; no GAPS row. §14.6.2 itself never states that `max` is constant, which
  §14.14.2 assumes.
- **Options**: (a) judge the lowered tolerance with the allow-list of p4-4 and give the varying case a code
  (`E0458` for `convolve`, `E0452` for `max`); (b) a GAPS row.
- **Recommendation**: (a) together with p4-4; add the sentence about `max` to §14.6.2.

### CD-68: a record does not carry the microstep, and its time is the tick, not the time point's `t`

- **Finding**: `p6-4`, also reported as `bk1-7` ("the second number in every record's instant" - the binary's record carries no microstep)
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: conformance
- **Class**: DV
- **Spec**: §19 rule 1 (`part_vi_io.md:60`) "every record carries the instance path of its site, the analysis, the instant `(t, n)`"; Resolution (`part_vi_io.md:99`) "A record from the settle phase carries the time point's `t` and the index of its last microstep"; §15 T5 a time point chosen by step control need not be a tick.
- **Code**: `crates/piperine-solver/src/analyses/adapters.rs:405-422`: the digital event's `Instant` is reduced to its tick (`at.0`) and `o.time = at.0 as f64 * seconds_per_tick`; `SideObservation` (`protocol/sides.rs:244`) and `Record` (`crates/piperine-api/src/record.rs:29`) have no microstep field.
- **Evidence**: `probes/p6/c1.msl` (`on settle() { emit("st", n: n); }` beside an RC-free analog part), `run --analysis transient --stop 5e-9 --records`: the table row is `6.593750e-11`, the settle record of that time point is `{"time":6.593700000000001e-11,...}`; `1.039062e-10` against `1.0390600000000001e-10`. No output form shows `n`.
- **Severity**: missing feature (the microstep) and a sub-tick error in `time` (a host cannot join a settle record to its table row by time).
- **Confidence**: high.
- **Known overlap**: U6 says the order rules have no test; nothing lists the missing `n` or the rounded `t`.
- **Options**: (a) carry `(t, n)` through `SideObservation` and `Record`, with the time point's own `t` for the settle phase; (b) amend rule 1 to "the tick".
- **Recommendation**: (a).

### CD-69: `None` passed to an `Option<f64>` parameter of a generic module is refused

- **Finding**: `s1-3`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: §22.2.9 rule 1 "`ic` is not trailing, so it is always written: a value, or `None` (§3.2.2)" (part_vii_stdlib.md:1018).
- **Code**: `crates/piperine-language/src/types/value/expression.rs:679-683` raises E0180 "`None` has no type here" when no `Option<T>` is expected; the expected type is not passed down to the argument of a placement whose module has a generic list.
- **Evidence**: `n2.msl`: `module Hold<S: Nature = State>(x: f64, ic: Option<f64>) -> f64 {..}`, `module Hold2<const N: usize = 1>(..same..)`, then `let h = Hold(1.0, None); let h2 = Hold2(1.0, None); let i1 = idt(1.0, None); let i2 = idt::<State>(1.0, None); let i3 = idtmod::<State>(1.0, None, 1.0); let a = above(1.0, None, None);`. `piperine check n2.msl`: five times `E0180 mismatched types: `None` has no type here: write it where an `Option<T>` is expected`, for every generic one, with or without turbofish; `above` (not generic) passes. `n1.msl`: the same `Hold` without a generic list, and a `fn pick(a: Option<f64>)`, take `None` and check clean.
- **Severity**: missing feature with a wrong diagnostic; `idtmod` with no initial condition cannot be written as the spec says (leaving `ic` out is impossible, it is not trailing; `0.0` works but is not "no ic" for `idt`).
- **Confidence**: high.
- **Known overlap**: none found (L92 is `Option<Option<T>>`, a different form).
- **Options**: (a) give the argument of a generic placement its parameter's type as the expected type; (b) none on the spec side.
- **Recommendation**: (a).

### CD-70: `zi_nd` with an empty `den` (the spec's own example) is refused, twice over

- **Finding**: `s1-4`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Also a self-contradiction**: listed in `self_contradictions.md`
- **Class**: DV (code) + SC (spec)
- **Spec**: §22.2.12 rule 2 "`zi_nd(v(inp), 1u) { num: [0.5, 0.5], den: [] }`" (part_vii_stdlib.md:1240, also part_iii_structure.md:520); the definition (lines 1193-1216) writes `ys[0] <- acc;` with no guard; §1.2.3 allows a length of 0.
- **Code**: `crates/piperine-language/src/elaboration/digital/carrier_arrays.rs:69-73` (`element_of_empty_array`) raises E0104 for every element expression of an empty carrier array, also inside a loop that runs zero times.
- **Evidence**: `i7.msl`: `let y = zi_nd::<2, 0>(v(a), 1u) { num: [0.5, 0.5], den: [] };`, `piperine check i7.msl`: five `E0104 the element is out of range for an array of 0 carriers (§1 rule 11)`, at std/analog.msl byte offsets 8132 (`ys[k]` in `for k in 0..D`), 8343 (same), 8475 (`ys[0] <- acc`), 8525 and 8534 (`for k in 1..D`). Four of the five sit in loops with no iteration. User-level variant `z0.msl`: `module Fir<const D: usize>(in go: Bit) { signal ys: [Bit<f64>; D] = [0.0; D]; .. }` with `for k in 0..D { a -= ys[k]; }` and `for k in 0..D { ys[k] <- 2.0; }`, placed as `Fir::<0>(go)`: two E0104 at those lines.
- **Severity**: missing feature (no FIR `zi_nd`, no `zi_zd`/`zi_np` with `D = 0`); the fifth diagnostic is right and is a defect of the normative definition.
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) code: do not check an element inside a loop body that is unrolled zero times; spec + std: guard the definition (`if D > 0 { ys[0] <- acc; }`); (b) add `where D >= 1` to `zi_nd` and change the example.
- **Recommendation**: (a), both halves.

### CD-71: const generics are not inferred from the arrays of the param block

- **Finding**: `s1-5`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Also a self-contradiction**: listed in `self_contradictions.md`
- **Class**: DV (against §22.2.12) / SC (against §3.8.7)
- **Spec**: §22.2.12 rule 3 "`N` and `D` are const generics, inferred from the arrays" and the placement of rule 2 without a turbofish (part_vii_stdlib.md:1240-1241); the table of §22.2.3 writes `noise_table(name) { table: … }`. §3.8.7 says an argument left out "is inferred from the arguments and the required type of the call" and does not name the param block.
- **Code**: the checker follows §3.8.7: E0181.
- **Evidence**: `i1.msl`: `let y = zi_nd(v(a), 1u) { num: [0.5, 0.5], den: [] };`, `piperine check`: `E0181 cannot infer the const parameter `N` of `zi_nd`: no argument or expected type gives it; write it as `zi_nd::<..>` (§3.8.7)`. Same for `laplace_nd(v(a)) { num: [1.0], den: [1.0, 1.0] }` (i5), `noise_table("t") { table: [..] }` (i6), `laplace_zp(v(a)) { zeros: [], poles: [(-1.0, 0.0)] }` (i8). Every test (`stdlib_generic/zi.msl`, `laplace.msl`, `noise_table.msl`) writes the turbofish.
- **Severity**: missing feature (the forms the spec shows do not check).
- **Confidence**: high for the behavior; which side is the defect is the user's call.
- **Known overlap**: none found in GAPS.
- **Options**: (a) infer a const generic from the length of a param-block array, and say so in §3.8.7; (b) keep the code and amend §22.2.12 rules 2-3, §8 line 520 and the §22.2.3 table to write the turbofish.
- **Recommendation**: (a): every `zi_*`/`laplace_*`/`noise_table` placement otherwise repeats lengths the arrays already give.

### CD-72: 24 of the 32 `f64` methods of H.2 are refused in every elaboration context

- **Finding**: `s2-1`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: RN
- **Spec**: Appendix H rule 3, `appendix_h_library.md:7`: "A method listed here has the behavior its section states, in every analysis and at elaboration alike (§3.9.7)."
- **Code**: `crates/piperine-language/src/elaboration/constants/evaluator/methods.rs:128-142`: the `f64` branch of `known_method` folds `exp ln sqrt abs floor min max clamp` and ends in `_ => Err(ConstFault::refused(expr, ConstantForm::MethodInConstExpression))`. The other three float formats go through `float_row` (`numbers.rs:254`) and fold every row.
- **Evidence**: probe `l3.txt` (one file per row, `const X: f64 = 0.5; const C: f64 = X.<m>; module Top() { p: f64 = 1.0 where C == C; }`): `powf powi log10 log2 sin cos tan asin acos atan atan2 sinh cosh tanh ceil round trunc fract signum rem_euclid hypot is_nan is_finite is_infinite` each print `P0001 × this method in a const expression in a `const` is not supported yet`; the same file with `f32`, `f16` or `f128` checks clean. Second variants: `m5.msl` `module Leaf(a: Electrical) { g: f64 = 1.0; h: f64 = g.sin(); }` gives `P0001 × this method in a const expression in a param default is not supported yet`; `m4.msl` `let l = Leaf(n) { g: p.tanh() + 2.4.round() };` gives `... in a param value ...`; `m1.msl` `q: f64 = 1.0 where q.cos() > 0.0` gives `... in a `where` condition ...`. A body `let h = g.sin();` (`m6.msl`) checks clean.
- **Severity**: missing feature (a param default such as `w0: f64 = 2.0 * PI * f0; q: f64 = w0.sin()` or a `where` over `round`/`log10` cannot be written for the default float type, while it can for `f32`).
- **Confidence**: high.
- **Known overlap**: none found (no GAPS row; the form is `RefusalOwner::Unswept`, `refusal/forms.rs:2082`).
- **Options**: (a) route `f64` through the same `float_row`/`Ieee754` path the other formats use; (b) add the 24 rows to the `f64` match; (c) give the form a GAPS row and an owner.
- **Recommendation**: (a): one path for four formats, and it removes the `f64` special case.

### CD-73: `checked_add/sub/mul`, `bool::then` and `bool::then_some` are refused at elaboration

- **Finding**: `s2-2`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: RN
- **Spec**: Appendix H rule 3 (as above); H.1 rule 7; H.3 rules 1-2.
- **Code**: `methods.rs:118` and `:121` (`ConstantForm::MethodOfInteger` for a 64-bit-or-narrower integer), `numbers.rs:290` (the same for wider integers): no `Checked*` arm. `then`/`then_some` have no row in `option_row` (`options.rs:26`) and fall to `BoolWhereFloatIsRequired` / `FormInConstExpression`.
- **Evidence**: `const X: i32 = 5; const C: usize = (X.checked_add(1).is_some()) as usize; module Top() { p: f64 = 1.0 where C == C; }` prints `P0001 × this method of an integer in a constant expression is not supported yet` (same for `u8`, `UInt<100>`, and for `checked_sub`, `checked_mul`; probe `l3.txt`). `module Top() { b: bool = true; p: f64 = b.then_some(2.0).unwrap_or(1.0); }` prints `P0001 × a `bool` where an `f64` is required in a param default is not supported yet`; with `b.then(|| 2.0)` it prints `P0001 × this form in a const expression in a param default is not supported yet` (probes `e_24`, `e_25`). In a reaction all five run and give H's values (probes `p2`, `p3`).
- **Severity**: missing feature; the `then_some` message is also misleading (it names `f64`, the fault is the method).
- **Confidence**: high.
- **Known overlap**: none found; all three forms are `Unswept`.
- **Options**: (a) add the five rows to the evaluator; (b) GAPS rows with an owner.
- **Recommendation**: (a), together with s2-1.

### CD-74: `potential` and `flow` do not work when called by their path

- **Finding**: `s2-4`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: §22.8.2, `part_vii_stdlib.md:2376`: `pub extern "intrinsic" fn potential<N: Nature>(a: N, b: Option<N>) -> f64;` in `std::core::solve`; §22.8 rule 2: "`potential` and `flow` are the probes of §14.1". A function is named by its path (§3.6).
- **Code**: `crates/piperine-language/src/pom/resolve/classify.rs:663`: `let [segment] = node.segments.as_slice() else { return None };` in `probe_callee`: a call is classified `CallClass::Probe` only when the callee is a one-segment path. With more segments the call is typed as an ordinary generic function and a node is no `N`.
- **Evidence**: probe `pp.msl`: `module Bench() { signal n: Electrical; }  analog for Bench { i(n) +> std::core::solve::potential(n) - 1.0; }` prints `E0180 × mismatched types: expected `N`, found `node of nature Electrical``. `std::core::solve::potential(n, gnd)` adds `expected `Option<N>`, found `node``; `std::prelude::potential(n)` and `std::core::solve::flow(n, gnd)` fail the same way (`pp2.msl`). Controls: `potential(n)`, `potential(n, gnd)` and `use std::core::solve::potential;` followed by `potential(n, gnd)` check clean (`q_51`, `q_52`, `q_56`); the other items of `std::core` work by path (`std::core::solve::now()`, `std::core::analog::ac_stim(1.0)`, `std::core::structure::ddt(v(n))`: `q_57`-`q_60`).
- **Severity**: wrong diagnostic on a legal form (rare in practice; it matters to a model that shadows `potential` and wants the library's).
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) classify by the resolution of the last segment, whatever the path length; (b) state in §22.8 that a probe is called by its bare name only.
- **Recommendation**: (a): (b) would be a special case for one spelling (code rule 8).

### CD-75: `parse_hex` refuses an array of integers wider than 64 bits

- **Finding**: `s2-6`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure
- **Class**: RN
- **Spec**: §22.6.4 rule 7, `part_vii_stdlib.md:2183`: "The core implements ... `Integer` for the integer types".
- **Code**: `crates/piperine-language/src/elaboration/constants/evaluator/parsed.rs:40`: `ConstantForm::HexImageOfOtherThanIntegers`.
- **Evidence**: probe `f_62`: `const R: [u128; 1] = parse_hex("ff"); module Top() { p: f64 = 1.0 where R[0] > 1; }` prints `P0001 × a hex image of other than integers in a `const` is not supported yet`; `[UInt<65>; 1]` and `[UInt<100>; 1]` the same (`f_63`, `f_36`). `u64`, `isize`, `i8` and `UInt<12>` work (`f_61`, `f_65`, `f_40`, `f_64`). The type check accepts the bound in all cases, and the message calls a `u128` "other than integers".
- **Severity**: missing feature (a wide ROM word).
- **Confidence**: high.
- **Known overlap**: none found; the form is `Unswept`.
- **Options**: (a) parse into the wide integer the evaluator already has (`DynamicInteger`); (b) GAPS row.
- **Recommendation**: (a) or (b); at least correct the message.

### CD-76: the range `..` is refused, and `Range<T>` has no `T` for it

- **Finding**: `s2-8`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure (Unswept sweep)
- **Also a self-contradiction**: listed in `self_contradictions.md`
- **Class**: RN (with an SC inside the spec)
- **Spec**: H.6 rule 1, `appendix_h_library.md:150`: "A range without one bound (`a..`, `..b`, `..=b`) tests the bound it has, and `..` contains every value." §1.5.11 lists `..` among the range expressions. Against that, §22.10 (`part_vii_stdlib.md:2459`) declares `Range<T>` as "The type of a range expression, `a..b`, `a..=b`, `a..`, `..b` and `..=b`, over one integer or float type `T`": `..` is left out, and it has no bound to give a `T`.
- **Code**: `crates/piperine-language/src/refusal/forms.rs:819`: `ValueForm::RangeWithoutBound`, `Unswept`.
- **Evidence**: probe `l2.txt`: `let a = (..).contains(1);` prints `P0001 × the range `..` without a bound is not supported yet`; `(..).is_empty()` and `let r = ..; let a = r.contains(xi);` the same (`l5.txt`). `(0..)`, `(..3)` and `(..=3)` `.contains(1)` check clean.
- **Severity**: missing feature of little use; the spec gap is the real item.
- **Confidence**: high.
- **Known overlap**: none found in GAPS, STATE or Appendix G.
- **Options**: (a) say in §1.5.11/H.6 that `..` takes its `T` from the argument of `contains` (or from the expected type) and implement it; (b) remove `..` as a range expression from §1.5.11 and H.6 (it stays a pattern rest).
- **Recommendation**: (b): cheapest and consistent with §22.10 as written.

### CD-77: forms the grammar derives are refused by `Unswept` rows with no GAPS owner

- **Finding**: `ab-3`, also reported as `p1a-12` (items inside a block (§1.7.9) are refused)
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure (Unswept sweep)

**Class**: RN (six forms)
**Spec and evidence** (each is one `P0001`; none has a GAPS row; all six rows are
`RefusalOwner::Unswept` in `crates/piperine-language/src/refusal/forms.rs`):
| Form | Spec | Probe | Message | Row |
|---|---|---|---|---|
| `1usize`, `1isize` | A.8 rule 3 "`usize` and `isize` give `UInt<64>` and `Int<64>`" (`appendix_a_lexical.md:319`) | `l1/usize.msl`, `l2/isize_lit.msl` | "integer type `usize` is not supported yet" | `ValueForm::IntegerType` `forms.rs:741` (raised `types/value/expression.rs:609`) |
| `let k: _ = 1u8;` | B.3.7 `type ::= ... \| '_'`; A.7 rule 2 | `g6/ty_forms.msl`, `g6/ty_infer_param.msl` | "inferred type `_` is not supported yet" | `ValueForm::InferredType` `forms.rs:735` |
| `fn`, `struct`, `const`, `use`, `mod` in a block | B.3.7 `stmt ::= ... \| value_item`; section 3.4.10 | `g2/af_item_in_block.msl`, `g2/af_pub_in_block.msl` | "item inside a block is not supported yet" | `ValueForm::ItemInsideBlock` `forms.rs:743` |
| `..` with no bound | B.3.7 `range_expr ::= '..' or_expr?` | `pr/rng3.msl` | "the range `..` without a bound is not supported yet" | `ValueForm::RangeWithoutBound` `forms.rs:819` |
| `Int<{ 4 + 4 }>` | B.3.7 `generic_arg ::= ... \| block`; section 1 (`UInt<{4 + 4}>` is `u8`) | `g6/ty_generic_lit.msl` | "`Int` with a width that is not an integer literal is not supported yet" | `ValueForm::WithWidthThatIsNotIntegerLiteral` `forms.rs:865` |
| body `for (a, b) in [(1, 2)] { }` | B.3.2 `gen<X> ::= attrs 'for' pat 'in' expr` | `g4/mod_item_gen_for_typed.msl` | "a generation `for` over anything but a range with both bounds is not supported yet" | `StructureForm::GenerationForOverAnythingButRangeWith` `forms.rs:1612` |

`let x: usize = 1;` passes (`l2/usize_ty.msl`): only the literal suffix is refused.
**Severity**: missing feature (loud). **Confidence**: high.
**Known overlap**: the Unswept table is known as a whole; none of these six has a GAPS row.
**Options**: (a) give each a GAPS L-row and owner; (b) implement the two cheap ones (`usize`/`isize`
suffix as 64 bits, a block width).
**Recommendation**: (a) for all, (b) for the literal suffix, which the type already supports.

### CD-78: a bundle field of `Bit<Option<T>>` read as a value is refused under a form whose GAPS row describes something else

- **Finding**: `gal-3`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: spec-closure (widen GAPS L92)
- **Class**: RN (the form has an owner id, `L92`, but the row's text does not cover this construct)
- **Spec**: E.6 `Slice<T: Repr + Default>` with `buf <- rx.data;`; `Option<T>` is the first type section 3.3.4 lists as implementing `Default`, so `Slice::<Option<u8>>` is the natural instance. Section 7 puts no limit on a field's payload.
- **Code**: `crates/piperine-language/src/elaboration/value/compound.rs:309` (`lower_option` refuses with `ValueForm::FormOfOptionValue`); `crates/piperine-language/src/refusal/forms.rs:722` maps the form to `RefusalOwner::Gap("L92")`; GAPS L92 is "a param of type `Option<Option<T>>` read as a value".
- **Evidence**: `p_opt1.msl`: `struct Pair { out valid: Bit = false, out data: Bit<Option<u8>> }` / `module Sink(in clk: Bit, rx: flip Pair) { signal buf: Bit<Option<u8>>; }` / `digital for Sink { on clk.rise() { buf <- rx.data; } }` / a `Top` that drives `a.data = Some(42);`. `check` prints `P0001 x this form of an Option value is not supported yet` at `rx.data`. `p_opt3.msl` (a definition `buf = rx.data;`) is refused the same way. Control `p_opt2.msl` (the same with a plain port `in data: Bit<Option<u8>>`) is `ok`. `b_E6.msl` with `Slice::<Option<u8>>` fails at the same span; with `Logic<8>` it runs.
- **Severity**: missing feature.
- **Confidence**: high on the refusal; medium on the class (it is loud, but its owner row does not name it).
- **Known overlap**: GAPS L92 by form id only.
- **Options**: (a) lower a bundle field of `Option` payload like a port of the same type; (b) widen L92's row (or add a row) to name "a bundle field whose payload is an `Option`, read as a value".
- **Recommendation**: (b) now, (a) with `spec-closure`.

### CD-79: the Rust thunk refuses an every-element value of an array parameter, which §2.5 allows

- **Finding**: `abi-3`
- **Severity tier**: 4, missing feature (refused though the specification allows it)
- **Owner of the fix**: new (ABI follow-up), or spec-closure
- **Class**: DV
- **Spec**: §2.5: "Its bytes MUST have the size of that pin's layout; for an array parameter, the size of one
  element or of every element." (`part_i_packaging.md:155-157`); §8.2 repeats it as the precondition of `create`.
- **Code**: `crates/piperine-abi/src/thunk.rs:241-250`: `if bytes.len() != pin.layout.size as usize { return Err(Fault ...) }`,
  with no look at `element_count`.
- **Evidence**: the code above; the owner never sends the long form (`bind.rs:880` encodes one layout), so no test
  meets it (`tests/thunks/thunks.rs:241` holds the non-parameter case only).
- **Severity**: missing feature (a conforming caller is answered `FAULT` by every device built on the thunks).
- **Confidence**: high on the code; medium on which side is meant.
- **Known overlap**: none found.
- **Options**: (a) accept `layout.size * element_count` for an array parameter in the thunk; (b) strike "or of
  every element" from §2.5.
- **Recommendation**: (a), it mirrors V7(d) for `initial_value`.


## Tier 5: wrong diagnostic

### CD-80: `as` to the same type is `E0182` for every non-numeric type

- **Finding**: `p1a-10`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: §1.4.5 table, last row: "a type | the same type | the value"; "Any other pair is `E0182`."
- **Code**: `crates/piperine-language/src/types/value/expression.rs:513-520`: only numeric targets (and
  `bool`/enum to integer) pass; there is no equality arm.
- **Evidence**: `[e31]` `fn f(a: bool) -> bool { a as bool }` -> `E0182 no `as` conversion from `bool` to
  `bool``; `[e38]` struct `S as S`, `[e39]` `(u8, u8) as (u8, u8)`, `[zj10]` `() as ()` the same.
  `u8 as u8` and `f64 as f64` pass (`[zj8]` `[zj9]`).
- **Severity**: wording only in practice (an identity cast). **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) add the equal-types arm; (b) narrow the row to "a numeric type | the same type".
- **Recommendation**: (b) or (a), whichever the user prefers; both are one line.

### CD-81: wrong code on forms the spec forbids or names (a cluster of `P0001` "not supported yet")

- **Finding**: `p1a-15`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: spec-closure
- **Class**: DV (wrong diagnostic)
- **Spec / Evidence** (each `check`):
  - §1.1 Resolution: "`u8::MAX` and `f64::EPSILON` are paths that do not resolve (`E0161`)". `[g19]` `[g20]`
    -> `P0001 an unresolved name is not supported yet` (`ValueForm::UnresolvedName`, Unswept).
  - `E0180` row "operands whose types an operator does not accept": `[e18]` `a & a` on `f64` -> `P0001
    operator `&` is not supported yet`; `[e21]` `f64 << u8` -> `P0001 operator `<<``.
  - §1.5.9 "A range index is not a place" + `E0183` row: `[h21]`
    `fn f(a: [u8; 4]) -> u8 { let b = a; b[1..3] = [1, 2]; b[0] }` -> `ok` at check; in a body that is
    elaborated `[s1]` -> `P0001 an assignment to a range index is not supported yet`
    (`elaboration/value/aggregate.rs:222-225`).
  - §1.2.11 (a capturing closure is not a function pointer): `[h27]` -> `P0001 a closure that captures where
    a function pointer `fn(..) -> R` is expected ... is not supported yet`.
  - `E0103` row "an integer width that is not a const expression `>= 1`": `[g36]` `UInt<true>` -> `P0001
    `UInt` with a width that is not an integer literal is not supported yet` (yet `UInt<{64 + 65}>` works);
    `[g35]` `UInt<{0 - 1}>` -> the same `P0001` + `E0188`.
  - §1.6.7 "`..`, written at most once": `[k31]` `[a, .., b, ..]` -> `P0001 rest pattern as a pattern`; the
    tuple twin is `E0184` (`[k36]`).
- **Severity**: wrong diagnostic ("not supported yet" promises a feature the spec excludes).
  **Confidence**: high. **Known overlap**: all through Unswept forms; `spec-closure` owns the sweep.
- **Recommendation**: swap each for the spec's code when the forms are swept.

### CD-82: small diagnostics and wording (one line each)

- **Finding**: `p1b-16`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: spec-closure
- **DV, low** `E0125` conditions "an ABI string other than `\"C\"` and `\"intrinsic\"` on a function" and "a non-scalar type in its signature" are never raised: `extern "D" fn f(x: f64) -> f64;` (`a05.msl`) and `extern "C" fn f(x: [f64; 2]) -> f64;` (`a08.msl`) are `P0001 extern function is not supported yet` (L12 covers `extern "C" fn`; the bad ABI string is a plain error the refusal hides; `pom/resolve/shape.rs:41-46` has no arm for either).
- **DV, low** §3.7.10 "It is not a type": `fn g(x: Tr) -> f64` (`h04.msl`) is `P0001 trait item used as a type is not supported yet` (Unswept `UsedAsType`), where the spec forbids the form (a coded error, not "not yet").
- **DV, low** `f(1.0, b: 2.0, 3.0)` (`c14.msl`) reports `E0142` and a spurious `E0140 the parameter b of f is already bound`; `f(a: 1.0, 2.0)` likewise (`c02.msl`).
- **DV, low** §3.6.10 "compared without a trailing `/` and a trailing `.git`": `git.rs:57-63` strips `.git` only for remote URLs; a local path keeps it (deliberate, pinned by `crates/piperine-project/tests/project/git.rs:147`). The spec sentence is unconditional; one of the two should move.
- **SS, low** §3.2.12: a bare identifier field after a named field, `log(1.0, a: 2.0, q)` (`j06_2.msl`), is `E0142 a positional argument after a named one`; `log(1.0, q, a: 2.0)` is fine. The spec says the identifier is a field "as in a struct expression" and does not say whether `E0142` applies to it.
- **SC, low** §3.1.9 "the `impl` holds exactly the items of the trait" for a nature against §3.7.4 "may define the others": `impl Tr for Bit` leaving out a defaulted item is accepted (`b09.msl`), the §3.7.4 reading.
- **SS, low** an `Event`-class function used as a `bool` in `analog` (`i02.msl`) is `E0441` (§13 rule 8), where §3's table gives `E0122` for a class out of place; both rows apply.
- Message typo, `a15.msl`: "no bound of `T` give none called `frobnicate` (§3 rule 9); no bound of the parameter gives it". And `a + b` on an unbounded `T` (`a14.msl`) prints three `E0180 mismatched types` (`f64`/`T`) instead of one operator diagnostic naming the missing bound.

### CD-83: four forms the spec gives an E-code are refused as `P0001`

- **Finding**: `p2-10`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: spec-closure
- **Class**: DV (wrong diagnostic; all four are still rejected)
- **Spec / Evidence**:
  1. §6 rule 11 and `E0243` ("`inflow()` on something that is not a port of a nature with `flow`"): `gnd.inflow()`
     gives `P0001 method inflow on node is not supported yet` (`k4.msl`).
  2. §6 rule 6 / §8.1.7 / `E0311`: `module R(a: Electrical = 0.0)` gives `P0001 port default value is not supported yet`
     (`k6.msl`; `types/module/module.rs:68-71`, form `PortDefaultValue`, Unswept).
  3. §4 rule 7 (`E0112`) / §7 rule 9 (`E0264`): `nature N2 { value: Inner }` with `Inner` a bundle gives `P0001 struct
     item used as a type: Inner has a carrier field` (`b4.msl`).
  4. `E0204` ("one of the wrong type"): `abstol: 1` gives `P0001 an integer literal in an abstol is not supported yet`
     (`n9.msl` line 5), while `signal h: Electrical = 1` is a type error (`d2.msl`).
- **Severity**: wrong diagnostic. **Confidence**: high.
- **Known overlap**: all Unswept forms (`spec-closure` sweep); no GAPS rows.
- **Options**: (a) raise the spec's code in each; (b) leave to the Unswept sweep.
- **Recommendation**: (a) for 1 and 2 (one line each), (b) for 3 and 4.

### CD-84: an index past the end of a generated `let` array passes `check` and panics at run time

- **Finding**: `p3-6`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: spec-closure
- **Class**: DV (wrong phase and code). **Confidence**: high.
- **Spec**: `E0342` "a reference to an item whose generation arm was not elaborated, or an index outside a
  generated array (§8.2.24)", elaboration (part_iii_structure.md:445).
- **Code**: `crates/piperine-language/src/elaboration/structure/generation.rs:373` raises it for nodes and
  instances; a generated `let` becomes a value array indexed at run time.
- **Evidence** (`g09.msl`):
  `module Top() { signal c: Bit = false; for k in 0..3 { let w = (k as u8) + 1; } signal y: Bit<u8>; y = w[4]; }`
  `check`: `ok`. `run --analysis op`: `error: E0105: a model panicked under known control in Top at tick 0:
  g09.msl:1:103: the index 4 is out of range for a length of 3`. Same in `analog` (`g08.msl`). A generated node
  array gives `E0342` (`g06f.msl`), a generated instance array `E0342` (`g06g.msl`), a generated carrier array
  `E0104` (`g09b.msl`, "§1 rule 11").
- **Severity**: wrong diagnostic (late, and three codes for one rule). **Known overlap**: none found.
- **Options**: (a) fold a constant index of a generated array at elaboration and raise `E0342` for all four
  kinds; (b) say in the table that a generated array of carriers is `E0104`.
- **Recommendation**: (a).

### CD-85: the `where` of a module: `E0317` when the module is not generic, `P0001` when a generic one reads a param

- **Finding**: `p3-9`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: spec-closure
- **Class**: DV (wrong diagnostic). **Confidence**: high.
- **Spec**: `E0304` "the `where` after the port list is false, or is not a `bool` const expression"; §8 rule 4
  "A `where` after the port list constrains const generics" (part_iii_structure.md:59-60, 82).
- **Code**: `crates/piperine-language/src/elaboration/structure/placement.rs:405-413` reports `E0317` for a
  module that is not generic; `structure/generic_bodies.rs:80` reports `E0304`.
- **Evidence**: `c04d.msl` `module G(p: Electrical) where false { }` placed: `E0317 the where of module G is
  false for the instance Top.g`. `c04.msl` (`G<const N: u32> ... where N >= 2`, `G::<1>`): `E0304`.
  `c04c.msl` (`G<const N: u32>(p) where k > 1.0 { k: f64 = 2.0; }`): `P0001 a module where condition that
  reads a param is not supported yet`; `c04e.msl`, the same without the generic: `ok`.
- **Severity**: wrong diagnostic; and the spec does not say whether a module `where` may read a param (SS).
- **Known overlap**: none found.
- **Options**: (a) `E0304` on both paths, and `E0304` ("not a const expression over const generics") for a
  param read; (b) allow params in the module `where` in the spec and in the generic path.
- **Recommendation**: (a).

### CD-86: a host write of one leaf of a composite param that breaks its `where` is `E0317`, a scalar is `E0802`

- **Finding**: `p3-11`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: host-iii
- **Class**: DV (wrong diagnostic). **Confidence**: medium.
- **Spec**: table row "§23.1: a host `set` that violates `where` (`E0802`)" (part_iii_structure.md:231).
- **Code**: `crates/piperine-api/src/session.rs:370-371` builds `Failure::Host { code: "E0317", .. }`.
- **Evidence** (`m01.msl`, a param `lim: (f64, f64) = (1.0, 2.0) where lim.0 < lim.1`):
  `--param Top.r1.lim.0=5.0` prints `error: E0317: the where of the param Top.r1.lim is false for the value 5.0
  written at Top.r1.lim.0`; `--param Top.r1.r=-1` prints `error: E0802: Top.r1.r refuses the value -1: ...`.
- **Severity**: wrong diagnostic. **Known overlap**: `crates/piperine-api/tests/host/composites.rs` pins
  `E0317`, so it may be deliberate (a `--param` before the run read as an elaboration binding); then the scalar
  path is the odd one. Part VIII scan may hold the same.
- **Options**: (a) one code for both; the spec row says `E0802`; (b) state in §23.1 that a pre-run binding is
  `E0317` and change the scalar path.
- **Recommendation**: decide with Part VIII; (a) is the smaller change.

### CD-87: `E0311` is raised for a value input only

- **Finding**: `p3-12`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: spec-closure
- **Also a self-contradiction**: listed in `self_contradictions.md`
- **Class**: DV (wrong diagnostic) and SC (two tables claim one case). **Confidence**: high.
- **Spec**: §8.1.7 and `E0311` "`= expr` on a port that takes no initial value" (line 216): an `in` port, a
  value input, a bundle port, a port of a continuous nature. §7 gives `E0264` "a bundle ... given an initial
  value" and `E0262` "`out` on a bundle port" (part_ii_carriers.md:602-604) for cases §8.1.5/§8.1.7 give to
  `E0310`/`E0311`.
- **Code**: `crates/piperine-language/src/types/module/module.rs:58-61` (`E0311`, value input), `:68-72`
  (`StructureForm::PortDefaultValue`, `refusal/forms.rs:1628`, `Unswept`).
- **Evidence**: `a02.msl` `module Child(p: Electrical = 0.0) { }`: `P0001 port default value is not supported
  yet`. `a05.msl` (bundle port with `= Pipe { .. }`): `E0264`. `a04.msl` (`out c: Pipe`): `E0262`. `a03.msl`
  (value input): `E0311`. An `in` port: accepted (p3-3).
- **Severity**: wrong diagnostic (a forbidden form is called "not supported yet"). **Known overlap**: none found.
- **Options**: (a) `E0311` for the continuous port; say in the §8.1 table that the bundle cases are the §7
  codes; (b) none.
- **Recommendation**: (a).

### CD-88: a `where` that reads a carrier or a probe is not `E0318`

- **Finding**: `p3-13`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: spec-closure
- **Class**: DV (wrong diagnostic). **Confidence**: high.
- **Spec**: `E0318` "`where` is not `bool`, or reads a later param or anything that is not a param or constant"
  (part_iii_structure.md:224).
- **Code**: `crates/piperine-language/src/types/module/module.rs:97-121` raises `E0318` for the type and for a
  later param; other reads fall to the const evaluator (`elaborator/diagnose.rs:62`, `E0321`) or to §14 (`E0450`).
- **Evidence**: `b02c.msl` `signal q: Bit<f64> = 1.0; a: f64 = 1.0 where a < q;`: `P0001 a node or a port read
  as a value is not supported yet` and `E0321 a where condition is not an expression over params and constants:
  it reads a carrier`. `b02e.msl` `where a < v(p, gnd)`: `E0450`. Note also `b02d.msl`/`b03c.msl`: a `where` and
  a default that read a body `let` over constants are accepted, which §8.1.1/§8.1.16 neither allow nor forbid.
- **Severity**: wrong diagnostic, wording. **Known overlap**: none found.
- **Options**: (a) `E0318` for every read that is no param or constant; (b) drop the third arm of `E0318` and
  point to `E0321`.
- **Recommendation**: (b), the cheaper consistent one.

### CD-89: the stop time is floored to a tick, not rounded to the nearest; off-grid and out-of-range stops fail with untyped errors

- **Finding**: `p5-6`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: conformance
- **Class**: DV
- **Spec**: T2 (`:40-42`): "A host action and the stop time are scheduled at the tick nearest the time the host gave."; Resolution (`:58-59`): "A scheduled time outside that range is error `E0502`."
- **Code**: `Protocol::stop_tick` uses `floor_tick` (`protocol/transient.rs:446-460`); `Protocol::tick` is `round() as Tick`, a saturating cast with no range check (`:229-231`).
- **Evidence**: `t2.msl` (digital only), `--resolution 1`:
  `--stop 2.6` -> `error: the transient ended with the last step at 2e0, before its stop at 2.6e0`;
  `--stop 0.6` -> `error: the transient analysis failed: Transient: the stop 6e-1 s lies after t = 0e0 s but inside its tick 0: no step reaches it`;
  `--stop 1e30` -> runs to tick `i64::MAX`, then `error: the transient ended with the last step at 9.223372036854776e18, before its stop at 1e30` (no `E0502`).
- **Severity**: wrong diagnostic (loud, but the spec gives a rounding rule and a code).
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) round the stop to the nearest tick (tie later) and report the run's end at that tick; raise `E0502` for a stop or host action outside the range; (b) amend T2 to "the last tick not after the stop" and add an error code for a stop inside the current tick.
- **Recommendation**: (a).

### CD-90: `E0502` names neither the `at` nor the commit, and is stamped with the step's target instead of the instant

- **Finding**: `p5-7`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: conformance
- **Class**: DV
- **Spec**: §15 errors (`:208`): "`E0502` ... The report names the `at`, commit or host action."; (`:15-16`): "the host receives the code, the instant and the names stated in the table".
- **Code**: `DigitalError::TickRange { code, seconds }` carries only the seconds (`crates/piperine-digital-solver/src/error.rs:27-33,113-115`); `ReactionRun::due` adds the instance and statement for `NanDelay` only (`run.rs:1226-1232`); `DigitalSolverAdapter::digital_error` flattens it to a `Simple` error (`analyses/adapters.rs:98-103`), so it is no `RunCode` either.
- **Evidence**: `e2.msl` (`on at(1e30) { s1 <- true; }`, `--resolution 1 --stop 10`): `error: the transient analysis failed: Digital: E0502: 1000000000000000000000000000000 s is outside the range of the tick count`. `e3.msl` (`on at(5.0) { s1 <- true after 9.3e18; }`): `Transient: at t = 1e1 s / Caused by: Digital: E0502: 9300000000000000000 s is outside the range of the tick count` (the commit was made at 5 s).
- **Severity**: wrong diagnostic (content the spec mandates).
- **Confidence**: high.
- **Known overlap**: GAPS U6 lists `E0502` as untested only; §9 "error naming" (Part V coverage row) is generic.
- **Options**: (a) give `TickRange` the instance, statement (or event) and tick, as `NanDelay` has; (b) relax the table.
- **Recommendation**: (a).

### CD-91: a diagnostic whose label lies in a `std` file prints "Failed to read contents for label"

- **Finding**: `s1-11`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: spec-closure
- **Class**: SS (diagnostic rendering; no spec sentence)
- **Spec**: none; §22.2.8 rule 2 and §11 rule 3 give the code (E0414), which is right.
- **Code**: renderer not read; the offsets printed are byte offsets of `crates/piperine-language/std/analog.msl` (4510 is `potential(y) +> ic.unwrap_or(0.0);`), so the label is in std and its source text is not the one the report was given.
- **Evidence**: `g4.msl`: `v(o) +> idt(v(a), 0.0, reset: v(a) > 1.0);`, `piperine check g4.msl`: `E0414 a condition enclosing a contribution to the branch (#2, gnd) reads the probe of (a, gnd) ...` followed by `[Failed to read contents for label `this contribution is selected by a probe` (offset: 4510, length: 34): OutOfBounds]`; no source line, and the user's own call is not shown. Same with the E0104 of s1-4 (`i7.msl`). The branch is printed as `(#2, gnd)`.
- **Severity**: wrong diagnostic (the user cannot see which placement is at fault).
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) render the label with the std file as its source and add the placement in the user's file as a second label.
- **Recommendation**: (a).

### CD-92: `expect` on `None` at elaboration drops its message

- **Finding**: `s2-5`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: H.4 rule 2, `appendix_h_library.md:118`: "The diagnostic of `expect` carries `msg`." H rule 3: at elaboration alike.
- **Code**: `crates/piperine-language/src/elaboration/constants/evaluator/options.rs:42`: `(CalleeMethod::Unwrap | CalleeMethod::Expect, None) => Err(ConstFault::Panic { .., what: "`unwrap` of a `None` (H.4 rule 2)" })`: one arm for both, the argument is not read.
- **Evidence**: probe `e_21`: `module Top() { o: Option<f64> = None; p: f64 = o.expect("the param o must be given"); }` prints `E0104 × a param default panics while it is evaluated at elaboration: `unwrap` of a `None` (H.4 rule 2)`. Variant `e_6` (`const O: Option<u8> = None; const C: u8 = O.expect("my message");`): the same text. At run time the message is carried: probe `pn_4` prints `E0105: a model panicked under known control in `Bench` at tick 2500000: my message here` (and `catalogue.rs` `expect_of_none_faults_with_its_message` holds that side).
- **Severity**: wrong diagnostic (the message is the whole point of `expect` on a param that must be given).
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) fold the `str` argument and put it in the panic text.
- **Recommendation**: (a).

### CD-93: a method on `str`, a tuple, `()` or a function pointer is `P0001`, not `E0161`

- **Finding**: `s2-7`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: H rule 1, `appendix_h_library.md:5`: "A method, trait or type that this appendix does not list, and that neither the model nor the standard library (§22) declares, does not resolve (`E0161`). The catalogue is closed." §22.12: "a name none of them declares is no method of the type (`E0161`)".
- **Code**: `crates/piperine-language/src/types/checked_type.rs:338` `has_closed_methods` lists the float, integer, `bool`, `Option`, array, range and iterator types only; `crates/piperine-language/src/types/value/call.rs:486` sends every other receiver to `ValueForm::MethodOn`.
- **Evidence**: probe `l1.txt`/`l5.txt` (body of `fn probe(..)`): `let a = "abc".len();` prints `P0001 × method `len` on `str` is not supported yet`; `let s = "abc"; let a = s.trim();` the same with `trim`; `(1, 2).len()`, `().abs()` and `f.call(1.0)` for a closure `f` print the same form for `(i32, i32)`, `()` and `fn(f64) -> f64`.
- **Severity**: wrong diagnostic ("not supported yet" promises a method the closed catalogue says will never exist).
- **Confidence**: high on the behavior; medium on the class (the spec is clear that the catalogue is closed, and declares no method for these types).
- **Known overlap**: none found; `MethodOn` is `Unswept` (`refusal/forms.rs:764`).
- **Options**: (a) add `Str`, `Tuple`, `Unit` and `Fn` to `has_closed_methods`; (b) keep `P0001` and say in H which types are still open.
- **Recommendation**: (a).

### CD-94: a crossed `f64` `clamp` in a reaction prints Rust's own panic line and does not name `clamp`

- **Finding**: `s2-13`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: spec-closure
- **Class**: SS (diagnostic quality)
- **Spec**: H.2 rule 4 (it panics); §1 rule 11 / `E0105`. No sentence fixes the text.
- **Code**: `crates/piperine-transpile/src/runtime/real.rs` (the `f64` row calls Rust's `clamp`); integers have their own text.
- **Evidence**: probe `pn_5` (`fr <- (a as f64).clamp(3.0, 1.0);` in a reaction) prints on stderr `thread '<unnamed>' (..) panicked at /home/.../library/core/src/num/f64.rs:1643:9:` / `min > max, or either was NaN. min = 3.0, max = 1.0` / `note: run with `RUST_BACKTRACE=1` ...` and then `error: E0105: a model panicked under known control in `Bench` at tick 2500000: min > max, or either was NaN. min = 3.0, max = 1.0`. The integer row (`pn_1`) prints only `E0105: ... `clamp` on Int<8> with a lower bound 3 above the upper bound 1`; in `analog` the fault names `clamp` (`catalogue.rs` `a_crossed_or_nan_clamp_in_analog_faults_naming_it`).
- **Severity**: wrong diagnostic (cosmetic). **Confidence**: high. **Known overlap**: none found.
- **Options**: (a) check the bounds in the runtime and panic with the integer row's wording. **Recommendation**: (a).

### CD-95: `B::from(a)` with no `impl From` is `E0161` (or `P0001`), the spec says `E0180`

- **Finding**: `s2-14`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: H.8 rule 8: "`B::from(a)` is the function of the one `impl From<A> for B`; none is `E0180`."
- **Evidence**: probe `q_171`: `struct A { a: u8 } struct B { b: u8 }` and `let b = B::from(A { a: 1 });` in a reaction prints `E0161 × cannot find `from` in this scope`. With another `impl From<u8> for B` present the same call prints `E0180 × mismatched types: expected `u8`, found `struct `A`` (`q_170`). On a built-in, `let a = u8::from(xb);` prints `P0001 × an unresolved name is not supported yet` (`l4.txt`; `ValueForm::UnresolvedName`, `Unswept`).
- **Severity**: wrong diagnostic. **Confidence**: medium (the rule's "none" can be read as "no impl for this `A`", which is the `E0180` case).
- **Known overlap**: none found.
- **Options**: (a) report `E0180` naming `From<A>` and `B` when the target type has no `from`; (b) reword rule 8. **Recommendation**: (a).

### CD-96: `E0910` counts the links of each `else if` condition into the chain

- **Finding**: `ab-11`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: spec-closure

**Class**: DV
**Spec**: A.6 `E0910` "more than 4096 chain links (binary operators, postfix `.`, call, index, `as`
and `?`, `else if` arms) on one path of an expression" (`appendix_a_lexical.md:235`).
**Code**: `parser/parse.rs:238-335` (`tokenize_limited`): a token-level count; a `}` that is followed
by a link token does not end the chain, so the operator in each arm's condition adds to the same sum.
**Evidence**: `lim/ei_2048.msl` (2048 arms `if a == i { 0 } else if ...`) passes; `lim/ei_2049.msl`
gives `E0910 an expression chain longer than 4096 links`. On any root-to-leaf path that tree has 2049
`else if` links and one `==`. Binary chains are exact (`lim/chain_4096.msl` passes, `chain_4097.msl`
is `E0910`).
**Severity**: wrong diagnostic on a legal (if extreme) text. **Confidence**: medium (depends on the
reading of "one path").
**Known overlap**: none found.
**Options**: (a) say in A.6 that the count is over the tokens of one statement; (b) reset the link
count at the `{` of an arm.
**Recommendation**: (a), wording only.

### CD-97: `q.0 = 1;` in a module body is `E0404`, not the parse error of a bad place

- **Finding**: `ab-14`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: spec-closure

**Class**: DV
**Spec**: B.3.3 item 4 "`(q) = 1;` and `(q) <- 1;` are parse errors (`E0900`). A tuple index is not a
`.IDENT` step: `q.0 = 1;` and `q.0 <- 1;` are parse errors too." (`appendix_b_grammar.md:247`).
**Evidence**: `v/v_def_tuple_commit.msl` (`y.0 <- a;`): `E0900 expected a place: a carrier, `x[i]` or
`x.f``. `g4/mod_item_def_tuple_idx.msl` (`module M(...) { y.0 = a; }`): `E0404 an expression statement
in a module body`. `(y) = a;` is `E0900` (`g4/mod_item_def_paren.msl`).
**Severity**: wrong diagnostic (still an error, still at parse). **Confidence**: medium (the sentence
does not repeat the code).
**Known overlap**: none found.
**Options**: (a) report the place error for `q.0 = ..` too; (b) say in item 4 that the definition
form is `E0404`.
**Recommendation**: (a).

### CD-98: the owner reads the field name `known` of a layout as data, and the specification has no such rule

- **Finding**: `abi-1`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: new (ABI follow-up), or spec-closure
- **Class**: DV (a consumer reads from a shape more than the specification gives it)
- **Spec**: §1.6 lists `Field.name` with no meaning; §5 says "Two kinds use the pin's `name` as data: `PARAMETER`
  and `SESSION_PARAMETER`. Under every other kind the name is descriptive." (`docs/abi/part_ii_tables.md:108-109`);
  §5.3 says only that the owner encodes the net's value. `docs/abi/` never mentions `known`.
- **Code**: `crates/piperine-solver/src/circuit/bind.rs:131-136`: after encoding a value into the first field,
  `if let Some(flag) = layout.fields.iter().nth(1).filter(|f| f.name.as_str() == "known" && f.leaf == leaf::BOOL)`
  sets that byte to 1. The producer side is `crates/piperine-plan/src/plan.rs:42-49` (`SESSION_PARAMETER` layout
  `{ v: F64 @0, known: BOOL @8 }`, "The solver writes the value and sets `known`").
- **Evidence**: the two code places above; `ParamValue::encode` serves parameters and session nets alike
  (`bind.rs:880`, `1110-1127`), so any pin whose second field is a `BOOL` named `known` gets the byte.
- **Severity**: missing feature of the text (a device in another language cannot know the convention; one that
  happens to name a second field `known` gets a byte it did not ask for).
- **Confidence**: high.
- **Known overlap**: none found (GAPS, STATE; MD-91 covers fused units only).
- **Options**: (a) write the rule into §5.3 (the layout of a `SESSION_PARAMETER` pin and its presence byte);
  (b) carry presence in the contract itself (a flag or a second pin) and stop reading a field name.
- **Recommendation**: (a) now, it is one paragraph; (b) if the contract is touched before release.

### CD-99: `Shape.size` and the `size` of the two frames are never read

- **Finding**: `abi-4`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: new (ABI follow-up), or spec-closure
- **Class**: DV
- **Spec**: §8.1.5: "A reader of a frame or of a `CommitQueue` MUST NOT read a field at or beyond its `size`";
  §11.2 lists `Library`, `Shape`, `FunctionFrame`, `ReactionFrame`, `CommitQueue` under the same rule
  (`part_iv_conformance.md:50`).
- **Code**: `Library.size` is checked (`crates/piperine-transpile/src/load.rs:72-75`) and `CommitQueue.size`
  (`crates/piperine-abi/src/thunk.rs:387`). Nothing compares `RawShape.size`: `Validator::check` walks the eleven
  lists directly (`validate/specification.rs:57-71`), and no source line reads `shape.size`. The thunks read
  `(*frame).message` and every other field with no look at `frame.size` (`thunk.rs:325`, `363`).
- **Evidence**: `grep -rn "shape\.size\|raw\.size\|frame\.size" crates/*/src` returns nothing.
- **Severity**: wording only at minor 0 (every struct is whole); it becomes a wrong read the day a field is
  appended, and a shape whose `size` is 0 is accepted today.
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) refuse a shape or a frame whose `size` is under the struct the reader knows, as the loader does
  for `Library` (a tenth case of V1, or a check before V1); (b) leave it and say so in §11.1 until the first release.
- **Recommendation**: (a): two comparisons, and §11.4's worked cases then hold by construction.

### CD-100: an infinite crossing value fails the solve without `E0507`

- **Finding**: `abi-5`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: new (ABI follow-up), or spec-closure
- **Class**: DV
- **Spec**: §9.5: "A crossing value that is not a number does not fire; an infinite one fails the solve.";
  §13: "A non-finite value | error `E0507`, with the instance path, the entry and its origin"
  (`part_iv_conformance.md:93`).
- **Code**: `crates/piperine-analog-solver/src/device/watch.rs:108-113` returns `AnalogError::device(...)`, a plain
  device error, where every other value of §9.5 goes through `AnalogError::run(RunCode::E0507, ...)`
  (`device/assembly.rs:130-139`).
- **Evidence**: the test that holds it asserts the text only: `assembly_watch.rs:313-322`
  (`err.contains("watch `up`") && err.contains("not finite")`), no code.
- **Severity**: wrong diagnostic (a host that matches on the run code does not see this one).
- **Confidence**: medium (the row of §13 may be meant for "anything the present solve reads" only).
- **Known overlap**: none found.
- **Options**: (a) raise it as `E0507`; (b) add a row to §13 for the crossing.
- **Recommendation**: (a).

### CD-101: the default shape is interpreted without being validated

- **Finding**: `abi-7`
- **Severity tier**: 5, wrong diagnostic
- **Owner of the fix**: new (ABI follow-up), or spec-closure
- **Class**: DV
- **Spec**: §2.2: "`default_shape` MUST be a valid shape (section 10)."; §10: "A shape MUST pass every rule below
  before the solver interprets it."
- **Code**: the owner reads the default shape's parameters to encode the given values
  (`crates/piperine-solver/src/circuit/bind.rs:866`, `BindShapePins::of(spec.device_type.default_shape())`), and
  the caller compares against it (`crates/piperine-abi/src/caller/created_shape.rs:29`, `ShapeView::of(self.default)`).
  `Validator::check` runs on created shapes only (`created_shape.rs:27`, `analog device/plan.rs:612`,
  `digital plan.rs:833`).
- **Evidence**: the list of `Validator::check` callers (five, none on a default shape of a loaded library).
- **Severity**: wording only for libraries of this tree (a compiled default shape is compared with the plan's
  frozen one, `piperine-transpile/src/compiled.rs:77`; a Rust device freezes it); a gap for a foreign library.
- **Confidence**: medium.
- **Known overlap**: none found.
- **Options**: (a) validate each default shape once at load (`Loaded::open`) or in `DeviceHandle::create`;
  (b) state in §2.2 that the producer answers for it.
- **Recommendation**: (a) at load: one pass per device type.


## Tier 6: wording only (specification against code)

### CD-102: the second parameter of a probe is not the `Option<N>` rule 4 declares

- **Finding**: `p2-9`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: §6 rule 4: "Every probe has the signature `fn potential<N: Nature>(a: N, b: Option<N>) -> f64`"; §3.2.10:
  "`None` for an `Option<T>` parameter is `None`"; an argument of type `Option<T>` "is passed as it is".
- **Code**: `std/core.msl:42-45` declares the signature; the probe typing in `types/analog/analog.rs` takes a node only.
- **Evidence**: in `analog for R { i(a, b) +> v(a, b) - 1.0 + <probe>; }`: `potential(a, None)` and `v(a, None)` give
  `E0180 None has no type here`; `potential(a, Some(b))` gives `E0180 expected a node, found Option<node of nature
  Electrical>` (`q2_*.msl`). The named form `potential(a, b: gnd)` passes (`q3_*.msl`).
- **Severity**: wording only (nobody needs the spelled `Option`). **Confidence**: high on behavior, medium on intent.
- **Known overlap**: none found.
- **Options**: (a) accept `None`/`Some(n)`; (b) say in §6 rule 4 that the second argument is written as a node or left out.
- **Recommendation**: (b).

### CD-103: a quantity attribute written twice is accepted

- **Finding**: `p2-11`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure
- **Class**: SS
- **Spec**: §4 rule 9 calls the attributes "closed" and rule 6 says "A nature declares each field at most once"; nothing
  is said of a repeated attribute.
- **Code**: `elaboration/analog/nature.rs:92-110` loops over the attributes and overwrites.
- **Evidence**: `nature A7 { potential: Voltage { access: v, access: w } }` used by `Top` in `n9.msl` raises nothing
  (the six diagnostics of that file are for A1 to A6).
- **Severity**: wording only. **Confidence**: high. **Known overlap**: none.
- **Options**: (a) `E0204` for a repeated attribute and a spec sentence; (b) leave.
- **Recommendation**: (a).

### CD-104: the default `etol` of `cross` is the session `vntol` whatever the quantity crossed

- **Finding**: `p5-9`, also reported as `bk2-12` (default `etol` of a crossing: the Book says "the run's `vntol`", §17.3 says the nature's `abstol`)
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure
- **Class**: DV (low; the spec sentence is loose)
- **Spec**: §17.3 rule 2 (`:733-734`): "`etol` is the `abstol` of the nature of the quantity crossed (§4 rule 3)."
- **Code**: `TransientSolver::device_locate` takes `etol = self.system.context.tolerances.vntol` for every watch without an `etol` pin (`analyses/transient/step_control.rs:350,363`); no nature reaches the watch (`crates/piperine-language/src/elaboration/digital/events.rs:244-251` lowers only an explicit argument).
- **Evidence**: code only (not probed): for `cross(i(r) - 1u)` the acceptance `0 < e < etol` uses 1e-6 (the potential default) where the flow `abstol` is 1e-12, so a crossing of a current is accepted unlocated while `e < 1 uA`; a nature with its own `abstol` is ignored too.
- **Severity**: wrong result in the event time of a `cross` on a flow or a non-electrical potential (bounded by the step).
- **Confidence**: medium (the behaviour is certain; "the nature of the quantity crossed" is undefined for a general `f64` expression, and Appendix C.2.1 states "the potential `abstol`, 1 uV").
- **Known overlap**: GAPS H3 (no `ttol` run key) covers the first half of rule 2 only.
- **Options**: (a) define the quantity (the probe when `e` is `probe - constant`, else the potential default) and carry its `abstol` to the watch; (b) amend rule 2 to the session's potential `abstol`.
- **Recommendation**: (b) now, (a) if non-electrical crossings matter.

### CD-105: `E0806` and `E0802` raised for conditions the table does not have

- **Finding**: `p6-11`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure (text) + host-iii
- **Class**: SS
- **Spec**: `E0806` "A host action scheduled for a time already past"; `E0802` "a value of the wrong type, or one that fails the param's `where`".
- **Code**: `crates/piperine-api/src/session/host.rs` `ready_for`: an action after the run's stop is `E0806` ("the run never reaches it"); `set_at`: a timed write of a composite leaf is `E0806`; `crates/piperine-api/src/params.rs:431`: a `set` of a param its placement binds from the parent is `E0802` "is derived from `scale` of `Bench.m` by its placement: set that param instead".
- **Evidence**: tests `an_action_past_the_stop_is_e0806_at_the_call`, `a_timed_write_of_a_leaf_is_refused_by_name`; probe `s1.msl --param Bench.m.r1.r=-2` prints the `E0802` above.
- **Severity**: wording only. **Confidence**: high. **Known overlap**: MD-69 (derived params), no row for the codes.
- **Options**: (a) spec sentences for the three conditions; (b) other codes (`P0010`).
- **Recommendation**: (a).

### CD-106: a hex word wider than the element type is `E0706`, not `E0614`

- **Finding**: `p6-12`, also reported as `s2-11` (a hex word wider than the element is `E0706`, where rule 5 reads as `E0614`)
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure
- **Class**: DV
- **Spec**: §20 rule 5 / `E0614` "A parsed array does not fit the `const`'s type"; §22.6.4 rule 6 "Text that is not in the format at all is `E0706`".
- **Code**: `crates/piperine-language/src/elaboration/value/tables.rs:117-135` `HexText::words`: "does not fit {bits} bits" is `TableFault::format` (`E0706`).
- **Evidence**: `probes/p6/d/hexwide.msl` (`const H: [u8; 4] = parse_hex(include_str("hwide.hex"));`, file `01 02 03 1FF`): `E0706 ... `1FF` does not fit 8 bits`. Pinned by `crates/piperine-language/tests/elab_structure/files.rs:320` (PI-09 AC 4).
- **Severity**: wrong diagnostic (code only). **Confidence**: low (rule 5 names "rows or their number"; a word's width is between the two codes).
- **Known overlap**: deliberate in `params-and-io` (PI-09).
- **Options**: (a) a spec sentence giving the wide word to `E0706`; (b) `E0614`.
- **Recommendation**: (a).

### CD-107: `x` in a `matches_bits` pattern matches any state

- **Finding**: `s1-6`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure
- **Class**: DV (spec text behind a deliberate behavior)
- **Spec**: §22.1.4 table "`matches_bits(s, p)`: `true` when every level of `s` is the state the corresponding character of `p` names" (part_vii_stdlib.md:505); rule 2 gives the four characters with no wildcard.
- **Code**: `crates/piperine-language/src/types/pattern/logic_pattern.rs:13` "`x`: the state X in `logic`, any state in `matches_bits`", `:118`.
- **Evidence**: `a.msl`: `let w = logic("10xz"); emit("mb", wild: matches_bits(w, "1xxz"), exact: matches_bits(w, "10xz"), zx: matches_bits(w, "10xx"), xz: matches_bits(w, "10zz"));`, `piperine run a.msl --analysis op`: `mb wild=true exact=true zx=true xz=false`. Level 2 of `w` is 0 and level 0 is Z, yet `x` matches both. The test `logic_and_matches_bits_give_the_table_values` pins it ("`x` naming any").
- **Severity**: wording only if the wildcard is wanted (it is the Verilog `casex` reading and `unknown-semantics-per-level/spec.md:114` asked for it); wrong result if the table is read literally.
- **Confidence**: high.
- **Known overlap**: none in GAPS/STATE; the feature spec above shows intent.
- **Options**: (a) amend the table row and rule 2: "`x` matches any state; `0`, `1`, `z` match that state"; (b) make `x` literal.
- **Recommendation**: (a).

### CD-108: small wording items (one entry)

- **Finding**: `s1-12`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure
- **Class**: SC / wording
- **Items**: (1) the Resolution at part_vii_stdlib.md:82 says the fences of §22.1 and §22.3 "are ahead of their files, and `std_excerpts` lists each"; `crates/piperine-language/tests/std/excerpts.rs:299` has `AHEAD_OF_STD: [&str; 0] = []` and all fences match: the Resolution is stale. (2) Index row `transition` "Built on: `at`, `after`, `now`, `analysis`" (line 111): the definition reads `is_static()`, never `analysis`; `zi_nd` lists `every`, `delay`, `settle` and omits `analysis`/`is_static`. (3) §22.2.15 rule 6 "The diagnostic MUST name the instance and the call": the message (`crates/piperine-transpile/src/runtime/table.rs:218`; probe f7: "E0705: a model panicked under known control in `Bench` at t = 0e0 s: `table_model` was called at x = 2e0, outside its table [0e0, 1e0] under extrapolation `E`") names the instance and the function but no source position, so two `table_model` calls in one module are not told apart; the test `source_io/tables.rs:152` accepts it.
- **Severity**: wording only; (3) is a weak diagnostic.
- **Confidence**: high for (1) and (2), low for (3) as a divergence.
- **Known overlap**: none found.
- **Recommendation**: delete the stale Resolution; fix the two Index cells; add the call's `file:line` to the E0705 message when cheap.

### CD-109: `parse_table` accepts numbers that are not the language's real literals

- **Finding**: `s2-10`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure
- **Class**: AF
- **Spec**: Resolution of §22.6.4, `part_vii_stdlib.md:2187`: "Numbers are the language's real literals, SI suffixes included." A.8 rule 5: "`1` is an integer literal"; a literal has no sign and does not start with a dot.
- **Code**: `crates/piperine-language/src/elaboration/value/tables.rs` (the row reader).
- **Evidence**: each prints `ok` (probes `f_43`-`f_47`, the `where` reads the element so the `const` is evaluated): `const T: [f64; 1] = parse_table("1");` with `where T[0] == 1.0`; `parse_table("-1")` with `== -1.0`; `parse_table("+1.0")`; `parse_table(".5")` with `== 0.5`; `parse_table("1.")`. Controls that are refused with `E0706`: `"0x10"`, `"1.0f64"`, `"nan"`, `"1,2"` (`f_31`, `f_32`, `f_42`, `f_48`).
- **Severity**: wording only: the code is the sensible reading (a data file holds `-1` and `1`), the Resolution is too narrow (it does not even allow a sign).
- **Confidence**: medium.
- **Known overlap**: none found.
- **Options**: (a) amend the Resolution: "a number is an optional sign followed by a decimal integer or a real literal without a type suffix, SI suffixes included"; (b) refuse `1`, `+1.0`, `.5`.
- **Recommendation**: (a).

### CD-110: "No monitor fires at `(0, 0)`" while `MinPulse` writes a (passing) record there

- **Finding**: `s2-12`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure
- **Class**: SS (wording)
- **Spec**: §22.5.1 rule 5: "No monitor fires at `(0, 0)`. Each reads its history there before the first commit is recorded; `since` is still `inf`."
- **Evidence**: probe `mon.msl` (`signal d: Bit = true; let mp = MinPulse(d) { w: 3n };`, run with `--stream checks --all-checks`) prints `@0.000000e0 Bench.mp checks kind="require" name="min_pulse" pass=true`. The reaction `on d.changed()` runs at `(0, 0)` and its `require` passes because `since` is `inf`: the second sentence of the rule, not the first.
- **Severity**: wording only. **Confidence**: medium. **Known overlap**: none found.
- **Options**: (a) reword rule 5: "No monitor reports a violation at `(0, 0)`"; (b) nothing. **Recommendation**: (a).

### CD-111: what integer token a tuple index is

- **Finding**: `ab-15`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure

**Class**: SS
**Spec**: `postfix ::= '.' INT_LITERAL` (B.3.7); A.8 rule 6 names `t.0.1` only. `INT_LITERAL` includes
`01`, `0_1`, `0x1`, `1u8`.
**Code**: `parser/expression.rs:391-392`: any `Token::Integer` text becomes the field name.
**Evidence**: `v/tidx.msl`: `let t = (1u8, 2u16); t.01` is field 1 and `t.00` is field 0 (the only
diagnostic is `expected `u8`, found `u16`` for `t.01`); `t.0_1`, `t.1u8`, `t.0x1` are `E0186 ... has no
field `0_1`` at type check (`l1/tuple_idx_*.msl`).
**Severity**: wording only. **Confidence**: high.
**Options**: (a) define the tuple index as `DEC_DIGITS` without underscore, suffix or leading zero and
refuse the rest at parse. **Recommendation**: (a).

### CD-112: the caller does not zero `message` before `evaluate` and `react`

- **Finding**: `abi-6`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure (ABI text)
- **Class**: DV
- **Spec**: §8.1.4: "The caller zeroes `message` before the call." (`part_iii_code.md:228`).
- **Code**: `crates/piperine-abi/src/caller.rs:308-311`: `clear_message` sets `code = 0` and `length = 0`; the 248
  text bytes keep what the last failing call wrote. (`create` passes a fresh `RawFailureMessage::EMPTY`, `caller.rs:637`.)
- **Evidence**: the code above; the struct comment at `caller.rs:239-240` says so on purpose ("of which a call
  resets only `code` and `length`").
- **Severity**: wording only (a device that reads `text` sees stale bytes; nothing in the tree does).
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) say "the caller sets `code` and `length` to 0" in §8.1.4; (b) zero the 256 bytes.
- **Recommendation**: (a): the partial reset is a measured saving on the hot path.

### CD-113: no rule gives the length of a single value's `initial_value`

- **Finding**: `abi-9`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure (ABI text)
- **Class**: SS
- **Spec**: V7(d) covers arrays only ("an array's initial value is neither one element nor every element long");
  §4.2 does not say a single value's `initial_value` has the size of the layout.
- **Code**: `crates/piperine-abi/src/validate/specification.rs:435-444` returns before any length check when the
  pin is no array; the owner refuses later with a rule of its own, `crates/piperine-solver/src/circuit/bind.rs:618-628`
  ("net `..` holds N bytes and its seed M").
- **Evidence**: the two places above.
- **Severity**: wording only.
- **Confidence**: high.
- **Known overlap**: none found.
- **Options**: (a) widen V7(d) to "an initial value is not one element long, or for an array every element";
  (b) leave it at bind and list it in §10 under the bind checks.
- **Recommendation**: (a): it needs one shape only.

### CD-114: a function that writes nothing is checked by V4 too

- **Finding**: `abi-10`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure (ABI text)
- **Class**: DV (wording)
- **Spec**: §7.2: "One that writes nothing is neither kind; its reads are checked for known constants and indices
  in range (V2, V3) and for nothing else" (`part_iii_code.md:99-100`).
- **Code**: `validate/specification.rs:282-332`: `fields_that_must_be_zero` runs over every entry's uses, so a
  write-less function with `Read { aspect: TIME, index: 1 }` or an element on a non-pin aspect is refused
  (`NotApplicable`). Only V8 skips it (`validate/access.rs:195`).
- **Evidence**: the code above.
- **Severity**: wording only. **Confidence**: high. **Known overlap**: none found.
- **Options**: (a) "(V1 to V4)" in §7.2; (b) skip V4 for such a function.
- **Recommendation**: (a).

### CD-115: a shape refused against the default shape names the parameter, not its number

- **Finding**: `abi-11`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure (ABI text)
- **Class**: DV (wording)
- **Spec**: §13: "A shape refused against the default shape | the instance path, the parameter number and what
  differs".
- **Code**: `caller/created_shape.rs:36-58` writes "the parameter `<name>` has another layout ..."; `caller.rs:662-665`
  prefixes the device type, and `bind.rs:908` the instance path.
- **Severity**: wording only (the name is the identity per §3.3). **Confidence**: high. **Known overlap**: none.
- **Recommendation**: "the parameter's name" in §13.

### CD-116: citations and names that point nowhere

- **Finding**: `abi-12`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure (ABI text)
- **Class**: DV (wording; index.md: "A citation of a section that the text does not hold is a defect.")
- **Code and text**:
  - `crates/piperine-abi/src/thunk.rs:1` "(ABI §9, §15)" and `raw/library.rs:140` "ABI §9.1 and §19": there is no
    chapter 15 or 19. The guard (`piperine-repository-guards/src/abi_citations.rs`) sees `ABI §n` only, so a bare
    `§15` after a comma passes.
  - `raw/library.rs:70,103,140` cite §9.1 for "the library ... MUST stay valid and unwritten": that sentence is §2.1
    (§9.1 is "Order"). `raw/constants.rs:1` cites §8.2 (`create`) for the constants (§1.2). `raw/views.rs:289-290`
    quotes `§11.2 "stride = element size as the producer compiled it"` and `§12 "Ownership"`: neither phrase is in
    the text, and §12 is Threading.
  - Annex F.1 last row: "`PlainData`, `plain_data_reference`, `plain_data_mutable`, `plain_data_bytes`"
    (`annex_f_previous_contract.md:46`); the crate has `PlainOldData` with `from_bytes`, `from_bytes_mut`,
    `as_bytes` (`raw/views.rs:325-361`), and Annex E says `PlainOldData`.
- **Severity**: wording only. **Confidence**: high. **Known overlap**: none found.
- **Recommendation**: fix the six comments and the row; let the guard read a `§n` that follows `ABI §m,`.

### CD-117: the encodability of session nets is wider and less stated than §5.3

- **Finding**: `abi-13`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure (ABI text)
- **Class**: SS
- **Spec**: §5.3: "a real for `TEMPERATURE` and `RESOLUTION`; a boolean or a real for an `ANALYSIS_*` net".
  `TEMPERATURE_GIVEN` is not listed, nor which field of a layout receives the value.
- **Code**: `bind.rs:89-130`: the value goes into the first field only; a `Real` is accepted by `F64` and by `F32`
  (`106-107`); `TEMPERATURE_GIVEN` takes `flag_bytes` (`1111`, a `BOOL`/`U8` or else a real, `484-486`).
- **Severity**: wording only. **Confidence**: high. **Known overlap**: none found.
- **Recommendation**: one sentence in §5.3: the value is encoded into the first field; the leaves each net takes,
  `TEMPERATURE_GIVEN` included.

### CD-118: P-codes are stated by the Book and raised by the binary; the spec defines none

- **Finding**: `bk2-19`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure
- **Class**: SS (noted once)
- **Book**: P0001, P0003, P0004 (12193-12195, "Three more belong to the compiler itself"); P0010, P0011
  (7575, 7705, 9481-9490, 11793, 11991, 12385; "The tool adds two codes of its own").
- **Spec**: §0.2 gives only `Eppnn`; `P0001` appears once, in the §14.2.3 amendment. No table row, phase or
  owner for any P-code; the brief notes P0001-P0011 exist in the binary.
- **Evidence**: probes above printed `P0010` and `P0011` (`p/topin.msl` without `--top`: "P0011: no top ...").
- **Confidence**: high. **Options**: (a) a short "implementation codes" note in §0.2/§0.3 or App. C; (b) leave
  them to the Book. **Recommendation**: (a), one paragraph.

### CD-119: numeric defaults the Book states that App. C.2.1 does not list

- **Finding**: `bk2-20`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure
- **Class**: SS
- **Book**: 5696 "one solve is allowed 500 iterations"; 5834/12019 first step `stop/1000`, longest `stop/100`,
  `max_step` is both; 5834/12026/12082 shortest step 1 fs, "Nowhere" changeable; 7649/12021 `max_steps` 2000000;
  12081 `gmin` "Nowhere" changeable (C.2 opens with "Every number is a default the host may change").
- **Code**: `tolerances.rs:242` `max_iter: 500`; `piperine-api/src/session.rs:864` `stop / 1000.0`;
  `transient/options.rs:116` `stop_time / 100.0`; CLI help "(default 2000000)". GAPS H16 covers the missing
  `dt_min` key.
- **Confidence**: high. **Recommendation**: add the four rows to C.2.1 (Newton iterations, first step, longest
  step, attempt budget).

### CD-120: the default table "shows the top module's own signals and ports"; the binary also prints `Top.init$0.up`

- **Finding**: `bk2-25`
- **Severity tier**: 6, wording only (specification against code)
- **Owner of the fix**: spec-closure
- **Class**: SS (and one observation outside this scope)
- **Book**: content.html:7718.
- **Evidence**: `p/temp.msl` (a top whose reaction is `on init() { ... }`): the op table has the rows `Top.y` and
  `Top.init$0.up  true`.
- Out of scope, for the §21 scanner: §21 rule 3 names an instance with no `let` `<module>#<k>` ("`#` cannot occur
  in an identifier"); the binary prints `init$0`. `.specs/STATE.md:1351` uses the `$` spelling. Not checked further.
- **Confidence**: high for the output, low for its classification. **Recommendation**: say in 7718 that the
  signals of instances placed by the top's own expressions are listed too, or hide them.


## Tier 7: wording only (Book against specification)

### CD-121: "The instant" (chapter 10) describes solve-after-quiet; the spec and the binary solve first and fire a located crossing at (t, 0)

- **Finding**: `bk1-1`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (Book contradicts spec; the binary agrees with the spec)
- **Spec**: §15 time-point procedure step 1, part_v_execution.md:83: "*Land* on `t` (§17.2). The transient step
  that arrives at `t` is solved once, here, before anything at `t` runs, on the left value"; event table,
  part_v_execution.md:115: "`cross(e)`, located at `t` (§17.3) | `(t, 0)`, after the solve of step 1"; I6
  (:147) "A reaction at `(t, n)` reads the solution at `t`, solved once in step 1"; §15.2 "A jump has no solve of
  its own"; §12.1.5 (part_iv_behavior.md:429).
- **Book**: content.html:3813 "the analog side is solved once, the first time the digital side goes quiet"; the
  flowchart :3815-3823 (microsteps until quiet, then "solve analog at t, fire located crossings", then loop);
  table :3830-3834 ("(15.9 us, 0) Nothing digital is due. The analog side is solved at this time. The crossing
  fires for the next microstep", A2D runs at microstep 1, the record at microstep 2); :3739 and :3837 "the
  microstep is 2"; :3688 "When it changes, the analog side sees a jump and is solved again"; the two-case table
  :3846-3848 (scheduled events read "the last accepted solution, from just before this time", crossings "the
  solution at this time") where the spec has one rule (every reaction at `(t, n)` reads the one solution at `t`).
- **Code**: crates/piperine-solver/src/protocol/transient.rs:3-13 ("attempt to t_c on the value before the
  instant ... 5. accept; fire the crossings at (t_c, 0); run the instant t_c"; :24 "The order of steps 3 and 5 is
  the user's (solver-completeness context.md, 2026-11-15: 'ABI order: solve, then react')").
- **Evidence**: probe `f1_1.000000001u.msl` (a ramp `v(a) = 1 V/us`, `on at(ta) { x <- true; emit("at", x, y) }`,
  `on above(v(a) - 1.0) { y <- true; emit("cross", x, y, v) }`, `on x.changed()`/`on y.changed()` emit; ta = 1 us + 1 fs
  so the `at` and the located crossing share one tick), `run --analysis transient --stop 2e-6` prints
  `@1.000000e-6 T at ... x=false y=false` / `@1.000000e-6 T cross ... x=false y=false v=1.000000e0` /
  `... xchg ... x=true y=true` / `... ychg ... x=true y=true`: the crossing's reaction ran in the same microstep as
  the scheduled `at` (it does not see `x`), not after the digital side went quiet. Under the Book's loop it would
  read `x=true`. With ta = 1 us (one tick earlier) the `at` instant is separate and `cross` reads `x=true`.
  By the spec the cycles record is at `(15.9 us, 1)`, not 2 (crossing at 0, `hit` applied at 1); the binary's
  records carry no microstep (bk1-7), so the "2" itself could not be read back.
- **Severity**: wrong description of semantics (the order of an instant); the numbers of the listings are unaffected.
- **Confidence**: high for the order; medium for "microstep 1 instead of 2".
- **Known overlap**: GAPS X2 notes only that the §15.1 trace has no test from source; inventory rows of this
  section are `prose`. STATE: the order is a user decision (2026-11-15).
- **Options**: (a) rewrite the section, flowchart and table to §15 steps 1-5 (land and solve on the left value,
  collect, microstep loop with crossings at microstep 0, settle, advance) and the single reading rule; (b) keep
  and amend the spec back (not consistent with the code).
- **Recommendation**: (a), together with bk1-2.

### CD-122: a non-exhaustive `match` is `E0184`, the Book's mistakes table says `E0180`

- **Finding**: `bk1-3`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (the binary agrees with the spec)
- **Spec**: §1.6 errors, part_i_values.md:659: "`E0184` | a `match` that is not exhaustive (§1.8.6)"; `E0180`
  (:430) is a type mismatch.
- **Book**: content.html:1193 "E0180 | a match on a Level with no arm for Level::Between | The arms cover every value."
- **Evidence**: probe `a3.msl` (`enum Level { Low, Between, High }`, `match l { Level::Low => 0, Level::High => 1 }`),
  `check` prints "E0184 x a `match` over `Level` is not exhaustive: `Level::Between` is not covered (§1.8.6)".
  tests/book/inventory.tsv:409 holds the row (`types~39ba351d`, text `E0180`) by
  `book::types::a_match_that_misses_a_variant_stops_the_build`, which asserts `E0184` (tests/book/types.rs:81-82):
  the inventory verdict `holds` is wrong for this row.
- **Severity**: wrong diagnostic code in the Book. **Confidence**: high. **Known overlap**: none found.
- **Options**: (a) change the row to `E0184`; the inventory row follows. **Recommendation**: (a).

### CD-123: the "Try it" of chapter 4 gives a header with the bound `Copy`, which does not resolve

- **Finding**: `bk1-4`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (the binary agrees with the spec)
- **Spec**: H.8 rule 1, appendix_h_library.md:222: "Copying is not a trait ... Written in a derive or in a bound,
  either name is a name outside the table: it does not resolve (`E0161`)"; §1.4.6.
- **Book**: content.html:1520 "(`fn largest<T: PartialOrd + Copy, const N: usize>(xs: [T; N]) -> T where N >= 1`.)";
  the Book's own row :1198 says "Copying is not a trait ... Delete the two names" and :1316 "Using `a` a second time
  needs no bound".
- **Evidence**: probe `a4.msl` (that header, body `xs[0]`), `check` prints "E0161 x cannot find `Copy` in this scope".
- **Severity**: the Book's model answer does not compile. **Confidence**: high. **Known overlap**: none found.
- **Options**: (a) drop `+ Copy`. **Recommendation**: (a).

### CD-124: "a module takes none [impl] either" contradicts §3.1.4 and the Book's own chapter 7

- **Finding**: `bk1-5`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (the binary agrees with the spec)
- **Spec**: §3.1.4, part_i_values.md:1071: "A module type takes `impl Tr for M { ... }` and an inherent `impl M { ... }`.
  `self` is the template"; §3.7.4 (:1630); §8.4.5.
- **Book**: content.html:1117 "Two limits apply: the built-in types take no impl of yours ..., and a module takes none
  either, because a module is hardware and what its blocks share is written in its body (chapter 7)" against
  :2584 "A module type takes an impl like any other type".
- **Evidence**: probe `b1.msl` (`impl R { pub fn conductance(self) -> f64 { 1.0 / self.r } }` and
  `impl Two for R { ... }` on a module `R`), `check` prints "ok: b1 (2 crates, 0 runs)".
- **Severity**: wording (a false "limit"). **Confidence**: high. **Known overlap**: none found.
- **Options**: (a) reword to "a module's impl holds functions of its template (its params), never behavior".
- **Recommendation**: (a).

### CD-125: "a definition may read gmin() and source_scale()"; the spec and the binary refuse it (E0336)

- **Finding**: `bk2-1`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (the code agrees with the spec)
- **Book**: content.html:12101 (ch. 20, "The digital side"): "Reactions see the environment. A reaction or a
  definition may read `temperature()`, `gmin()` and `source_scale()`".
- **Spec**: §14.4.2 (part_iv_behavior.md:~908) "The functions of the environment of the solve ... are allowed
  everywhere but definitions, anonymous definitions and the argument of `at`"; §14 error table: "`now()`, `freq()`,
  `gmin()`, `source_scale()`, `is_static()` or a probe in a definition (`E0336`)". Only `temperature()` (constant
  during an analysis, §14.4.1) is allowed in a definition.
- **Evidence**: `p/defgmin.msl`
  ```
  module Top() { signal y: Bit<f64>; signal z: Bit<f64>; signal t: Bit<f64>;
      y = gmin(); z = source_scale(); t = temperature().unwrap_or(-1.0); }
  ```
  `piperine check p/defgmin.msl` prints two `E0336` ("a definition reads a probe, `now()`, `freq()`, `gmin()`,
  `source_scale()` or `is_static()` ...", at 5:9 and 6:9) and none for the `temperature()` line.
- **Severity**: wrong diagnostic expectation (a reader's model is refused). **Confidence**: high.
- **Known overlap**: none found (the ABI §7.3 does let a *digital function* read `MINIMUM_CONDUCTANCE`, which is
  probably where the sentence came from).
- **Options**: (a) Book: "A reaction may read ...; a definition only `temperature()`"; (b) amend §14.4.2.
- **Recommendation**: (a).

### CD-126: "a top's digital `in` ports are left undriven and read as unknown"; spec and binary: E0187

- **Finding**: `bk2-2`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (the code agrees with the spec)
- **Book**: content.html:7575 (ch. 15): "A top may have digital `in` ports; they are left undriven and read as
  unknown. A top with an analog port is refused."
- **Spec**: §23.1 rule 9 (part_viii_host.md:~83): "A top-level `in` port starts as §3.3.4 says: its `= value`,
  else the value the host gave it before the analysis, else `Default::default()` of its type. When none of the
  three exists the analysis is refused with `E0187` naming the port." App. G.72: no value is unknown.
- **Evidence**: `p/topin.msl` = `module Top(in d: Bit) { signal q: Bit = false; }` + a reaction;
  `piperine run p/topin.msl --top Top --analysis op` prints
  `error: E0187: the `in` port `d` of the top `Top` has no initial value, no `Default` and no value from the host:
  give it `= value`, or `drive` it at 0 before the run`. (The analog half of the sentence holds:
  `p/topnode.msl` gives `E0810 ... has no host source`.) Only a port of a type with `Default` (a `Logic`, an
  `Option`) starts without a value.
- **Severity**: wrong result claimed. **Confidence**: high. **Known overlap**: none found (G.72 residue).
- **Options**: (a) rewrite the sentence with rule 9 and E0187/E0810; (b) none.
- **Recommendation**: (a).

### CD-127: "a step that lands on a scheduled event or right after a jump is exempt from the error test"

- **Finding**: `bk2-3`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV
- **Book**: content.html:11985 (ch. 20, "Integration and step size").
- **Spec**: §15.2 "At `t`" (part_v_execution.md:244): the step that arrives at `t` "is an ordinary step, tested
  for truncation error like any other (§17.2.1)"; §15.2 rule 6: "The step that reads a jump is tested for
  truncation error with the first-order estimate of its two stages ...; a step that fails is rejected and retaken
  smaller". Only the retaken step of rule 4 is exempt. App. C.2 truncation row says the same.
- **Code**: C.2 names `TransientSolver::assess_step` / `jump_lte`; `.specs/STATE.md` MD-80 item 1: "the two
  exemptions of Part V §15.2 that rules 1 and 6 name are gone".
- **Evidence**: the three texts above (no run needed; MD-80 dates the change 2026-11-22).
- **Severity**: wrong statement of solver behavior (wording, but about accuracy). **Confidence**: high.
- **Known overlap**: MD-80. **Options**: (a) replace the sentence by rule 6's wording; **Recommendation**: (a).

### CD-128: "what makes an instant a landing" is told as static, and "today every clock edge is a landing"

- **Finding**: `bk2-4`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (Book vs App. C.2 and the binary; the Book repeats §17.2.2's rule, which the solver meets as-if)
- **Book**: content.html:6208 "... or it commits without a delay to something an analog model depends on. The
  second half is decided from the structure of the design, before the run. It does not look at whether the value
  actually changes this time."; 6468 "the reactions on that clock can reach the gate drivers, so today every clock
  edge is a landing ... about 40 000 landings. Only a few hundred of those edges change anything the power stage
  reads"; 6451, 6465, 6474 build on it.
- **Spec**: App. C.2 "time points" row: "the look-ahead ... lands on it only when a carrier `analog` reads changed
  or a firing reaction reads a continuous pin (the dynamic test); in a design with a reaction on `settle`, a host
  waiter or a host probe ... it lands on every time point rule 2 gives"; MD-80 item 1 (`Observable` is the default).
- **Evidence**: `p/land.msl` (a reaction `on every(1n, 1n) { g <- 1.0; n <- n + 1; }`, `g` read by `analog`,
  value never changes) and `p/land3.msl` (same, `g` toggles); `piperine run <f> --analysis transient --stop 1e-6
  --print a --csv <f>.csv`: "wrote land.csv (105 rows)" against "wrote land3.csv (2000 rows)"; `p/land2.msl`
  (no commit to `g`) also 105 rows; `p/land4.msl` (the reaction probes `v(a)`) 1001 rows. So an unchanged
  zero-delay commit to an analog-read carrier is no landing. The buck's numbers (40 000 landings, 128 000 steps per
  100 us) were not re-measured (NC: a minutes-long run); the buck has no `on settle()` (grep of `examples/buck`).
- **Severity**: wrong performance model taught (the chapter's advice section rests on it). **Confidence**: high
  for 6208 as a description of the binary, medium for the buck figures.
- **Known overlap**: MD-80; none in GAPS §11.
- **Options**: (a) rewrite the box and re-measure the buck paragraph; (b) keep the box as "the rule" and add that
  the solver skips a landing nothing can observe. **Recommendation**: (a), with (b)'s sentence.

### CD-129: the carrier method `level` ("the known flag of one level") is listed as core; it does not exist

- **Finding**: `bk2-5`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (the code agrees with the spec)
- **Book**: content.html:6849 (ch. 13, core table): "Carrier methods | `prev`, `others`, `level` | ... and the
  known flag of one level."
- **Spec**: §14.12 lists `s.changed()`, `s.prev()`, `s.others()`, `p.inflow()`; App. G.72 table
  (appendix_g_scope.md:408): "`level`, `known`, ... | names that do not resolve (`E0161`)"; "no value carries a
  hidden known flag".
- **Evidence**: `p/level.msl` (`on init() { y <- s.level(0); }`); `piperine check` prints
  `E0161 × no method `level` on `bool`` with the help "no value is unknown: ...".
- Same residue, wording only: 7750 "A failing check, or one whose `pass` is unknown, always prints" (§19: `pass`
  is a `bool`, "no third verdict"; an absent `pass` is a field not written); 7802 "A curve breaks where a value is
  unknown" (§23.1 Resolution: absent "is not an unknown value"); 12123 "match and unknown values".
- **Severity**: wrong name listed. **Confidence**: high. **Known overlap**: G.72 (explicit-unknowns).
- **Options/Recommendation**: drop `level` from the row; reword the three residues to "absent" / "X or Z".

### CD-130: "`Bit`, `Bit<u8>`, `Bit<f64>` ... start at the value you write, or at its type's default"

- **Finding**: `bk2-7`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (the code agrees with the spec; the Book contradicts its own chapter 14)
- **Book**: content.html:6890 (ch. 13, `std::carriers`).
- **Spec**: App. H.8 rule 4: "`bool`, `UInt<N>`, `Int<N>`, `Float<N>` and `str` do not implement `Default` ...
  This differs from Rust on purpose (§3.3.4)"; E0187 row. Book 7449 itself: "`signal held: Bit<f64>;` ... E0187 ...
  a real number has no default value".
- **Evidence**: `p/bitdef.msl` (`signal s: Bit; signal b: Bit<u8>;`): two `E0187` "has no initial value and its
  type `bool` / `u8` does not implement `Default`".
- **Severity**: wording that teaches a refused form. **Confidence**: high. **Known overlap**: none found.
- **Recommendation**: "starts at the value you write; a type with a `Default` (`Logic`, `Option`) may leave it out".

### CD-131: `m` and `dtemp` listed as core names

- **Finding**: `bk2-6`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (the code agrees with the spec)
- **Book**: content.html:6763 (ch. 12): "A handful of core names need nothing at all: `gnd`, `Nature`, `m`,
  `dtemp`, `str` and the core primitives".
- **Spec**: §3.4.2 "The core names ...: `gnd`, `Nature`, `str` and the core primitives"; §8.5.1 "An instance has no
  implicit params. A model MAY declare a param, a port, a signal or a `let` named `m` or `dtemp` like any other
  name"; G.54 superseded. The Book's own chapter 13 (6834-6836, 7231) and cheat sheet (9587) list three.
- **Evidence**: `p/mdtemp.msl` declares params `m` and `dtemp` in a module and binds `m` at a placement;
  `piperine check` prints `ok: mdtemp (2 crates, 0 runs)` (a core name redefined would be `E0457`).
- **Severity**: wording only (stale list). **Confidence**: high. **Known overlap**: G.54.
- **Recommendation**: delete `m`, `dtemp` from the sentence.

### CD-132: "no type aliases" rows and the keyword paragraph read confusingly beside `alias` (§8.6)

- **Finding**: `bk1-8`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV, wording only
- **Spec**: B.3.6, appendix_b_grammar.md:323: "type aliases (`type T = f64;`) | `E0903` | write the type out; an
  `alias` (§8.6) names a module with params bound, never a type"; A.1, appendix_a_lexical.md:40-42: `analog`,
  `digital` contextual "only before `for` or `<` at item position"; `alias` contextual "only before an identifier, at
  the start of an item ..."; `mut` is a reserved word, not a value keyword (A.1 table, last row).
- **Book**: content.html:1154 "Type aliases | The type, written out." (second place of the known :1514 row
  "There are no type aliases"); :502 "analog and digital are keywords only in front of for" (the generic block
  `digital<T> for ...` of §22.1.8 starts with `<`), with no word on `alias`, `potential`, `flow`, `value`; :497 lists
  `mut` among the keywords of "values and control" although :793 calls it a reserved word.
- **Evidence**: probe `c6.msl` (`let alias = 1.0;` in a module body and `alias K = M;` at file level) checks ok:
  `alias` is contextual as A.1 says.
- **Severity**: wording only. **Confidence**: high. **Known overlap**: the :1514 row is the known example.
- **Options**: (a) both rows add "an `alias` (chapter 7) names a configured module, not a type"; the keyword
  paragraph lists the contextual keywords (`analog`, `digital`, `alias`) and moves `mut` to the reserved words.
- **Recommendation**: (a).

### CD-133: record fields written `name = value` in prose, the syntax is `name: value`

- **Finding**: `bk1-9`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV, wording only
- **Spec**: §19, part_vi_io.md:31-32: "each field `name: value` is one named field"; §3.2 `argument ::= ... IDENT ':' expr`.
- **Book**: content.html:1627 "named fields: `name = value`"; :1593 "emit the expression you committed:
  `count = count + 1`"; :1807 "`from = zone, to = z`"; :2097 "add a field `half = count >= 128`"; :3951 "`duty = d`
  prints the new value; `duty = duty` would print the old one" (the same chapter writes `name: value` at :1585 and
  in every listing).
- **Evidence**: probe `c2.msl`, `emit("x", a = 1);` -> "E0161 x cannot find `a` in this scope".
- **Severity**: wording only (a reader who types the prose form gets `E0161`). **Confidence**: high.
- **Known overlap**: none found. **Options**: (a) write `name: value` in the five places. **Recommendation**: (a).

### CD-134: the stream name "must be a string literal"; the spec asks for a `str` known at elaboration

- **Finding**: `bk1-10`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV, wording only (the binary agrees with the spec)
- **Spec**: §19, part_vi_io.md:31: "its first argument is the stream name ..., a `str` known at elaboration"; `E0602`
  "The stream of an `emit` is not a text known at elaboration".
- **Book**: content.html:201 "It must be a string literal"; :1585 "the name of a stream, a string literal"; :1627.
- **Evidence**: probe `d1.msl` (`const S: str = "trip"; ... emit(S, a: 1u8);`), `run` prints `@1.000000e-6 T trip a=1`.
- **Severity**: wording only. **Confidence**: high. **Known overlap**: none found.
- **Options**: (a) "a text known when the design is built: a string literal or a `const`"; (b) leave (didactic).
- **Recommendation**: (a) in chapter 5, where "every rule of emit" is promised.

### CD-135: "Fields are not assigned one at a time from outside" against §1.5.12 (a field of a place is a place)

- **Finding**: `bk1-11`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV, wording only
- **Spec**: §1.5.12, part_i_values.md:516: "A **place** is a local, a field of a place, or an element of a place".
- **Book**: content.html:1017 "Fields are not assigned one at a time from outside: a function that changes a reading
  builds a new one, as scaled does." (the Status at :1183 says structs are "built, read, assigned and matched").
- **Evidence**: probe `c1.msl` (`let r = Reading { volts: 1.0, valid: true }; r.volts = 2.0;`) checks ok.
- **Severity**: wording only. **Confidence**: medium (the sentence may mean a parameter, which is no place).
- **Known overlap**: none found.
- **Options**: (a) "a field of a local may be assigned, `r.volts = 2.0;`; a function cannot change its argument, so it
  builds a new one". **Recommendation**: (a).

### CD-136: `clk.rise()`, `clk.fall()` called "an IEEE 1364 posedge / negedge"

- **Finding**: `bk1-12`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV, wording only
- **Spec**: §22.1.5, part_vii_stdlib.md:516-535: on `Bit`, false to true; on `Bit<Logic>` "A change that ends at 1
  from 0, X or Z" (so 0 to X, a posedge in IEEE 1364, is no `rise()`); the spec nowhere names IEEE 1364 for edges.
- **Book**: content.html:3247 "an IEEE 1364 posedge / negedge (stdlib)".
- **Evidence**: the spec text above (path:line); not probed.
- **Severity**: wording only. **Confidence**: medium. **Known overlap**: none found.
- **Options**: (a) "a change that ends at true (at 1, on a `Bit<Logic>`)". **Recommendation**: (a).

### CD-137: the events table lists bare `settle`; the event is `settle()`

- **Finding**: `bk1-13`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV, wording only
- **Spec**: §13 rule 10, part_iv_behavior.md:565: "the bare name `settle` is that function, `fn() -> Event`, and no
  event (`E0430` as the head of an `on`)".
- **Book**: content.html:3252 "`settle` | once per time point ..." (every other row of the table is written as it is
  called), :1725, :3848; the listings write `on settle()`.
- **Evidence**: probe `c3.msl`, `on settle { ... }` -> "E0430 x the head of `on` has type `fn() -> Event`"; `c4.msl`
  with `settle()` checks ok.
- **Severity**: wording only. **Confidence**: high. **Known overlap**: none found.
- **Options**: (a) write `settle()` in the three tables. **Recommendation**: (a).

### CD-138: two lexical simplifications: float literal forms; `cross` "from negative to positive"

- **Finding**: `bk1-14`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV, wording only
- **Spec**: A.8 rules 5-6, appendix_a_lexical.md:326: a float literal "has a fraction, an exponent, a float suffix,
  or an SI suffix"; "`1.` is the float literal `1.0`"; §13 table: `cross` fires when `e` goes "from `<= 0` to `> 0`".
- **Book**: content.html:511 "float | A point with digits on both sides, or an exponent"; :200 "cross(e) is an event
  that fires when the expression e goes from negative to positive" (chapter 9, :3249, gives the exact rule).
- **Evidence**: probe `c5.msl` (`let x = 1.; let y = 2f64;`) checks ok.
- **Severity**: wording only. **Confidence**: high. **Known overlap**: none.
- **Options**: (a) leave (didactic first statements); (b) add `2f64`/`1.` to the notes column and "from zero or
  below to above zero" in chapter 1. **Recommendation**: (a) or (b), author's choice.

### CD-139: chapter 18 counts "twenty-four aspects" (sixteen facets) and omits the convolution term from the equation

- **Finding**: `bk2-8`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (Book vs ABI, and vs its own reference table)
- **Book**: content.html:9940-9946 heading "Twenty-four aspects": "Sixteen aspects are facets of the eleven
  tables ... the value and the delay of a term ... Seven more ... The last one, the step bound"; 10338: "the
  equation ... is the sum of its direct terms, plus the time derivative of the sum of its time-derivative terms,
  plus the sum of its delay terms, equal to zero. The last two fields are each used by one operator only.
  `state_tolerance` ... `maximum_delay` ..."; 9803 "term histories: ... differentiated in time or delayed".
- **ABI**: index.md catalogue: "Aspects | 20 facets of the eleven tables; the 7 values of the call environment; the
  step bound | 28"; §7.1 lists 28 (`TERM_KERNEL_LAG` 25 to `TERM_RESPONSE` 28); §6.1 equation has four sums
  ("+ Σ (convolution terms)"), and `Term` has four index fields ("The four index fields are validated whatever the
  operator"). The Book's own table at 10565 is headed "The twenty-eight aspects".
- **Evidence**: the quotes (the `Term` listing above 10338 is a region of `piperine-abi/src/raw`, so it shows the
  two compaction fields the prose does not mention).
- **Severity**: wording only (stale after `CONVOLUTION` was added). **Confidence**: high. **Known overlap**: none.
- **Recommendation**: "Twenty-eight aspects: twenty facets ..."; add the convolution sum and the two compaction
  tolerances to 10338.

### CD-140: `EQUILIBRIUM` is given as the language's `analysis(Static)`; the language has no `Static`

- **Finding**: `bk2-9`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (Book vs MSL spec); the ABI text has the same defect (an SC between `docs/abi` and `docs/spec`)
- **Book**: content.html:10602: "In MSL the first five of the call environment are `now()`, `freq()`,
  `analysis(Static)`, `gmin()` and `source_scale()`".
- **Spec**: §22.8 rule 5: "`Static` is no analysis: the equilibrium solve is `is_static()`"; §11.1.1 four variants.
  ABI §7.1 (part_iii_code.md:~83): "... are the language's `now()`, `freq()`, `gmin()`, `source_scale()` and
  `analysis(Static)`". The Book's own row 10728 and chapter 13 use `is_static()`.
- **Evidence**: the quotes; `Analysis` in §22.8.1 has `Dc, Transient, Ac, Noise` only.
- **Severity**: wording only. **Confidence**: high. **Known overlap**: none found.
- **Recommendation**: `is_static()` in both the Book and ABI §7.1.

### CD-141: the manifest "is the whole format ... any other table or key is E0171" although `[run]` is allowed

- **Finding**: `bk2-10`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (wording only)
- **Book**: content.html:6710 "That is the whole format: `[package]` ... and `[dependencies]`. Any other table or
  key is E0171."; 6801 "Only `[package]` and `[dependencies]` exist."; yet 6607 uses `[run.op]` in the same chapter.
- **Spec**: §3.6.3: "The `[run]` table is allowed: its content belongs to the host and is not defined by the
  language, and the `[run]` table of a dependency's manifest is not read."
- **Evidence**: the quotes; the chapter's own project (6541-6622) carries `[run.op]` and is held by a test.
- **Severity**: wording only. **Confidence**: high. **Known overlap**: none.
- **Recommendation**: add "`[run]`, which belongs to the command (chapter 15)" to both sentences.

### CD-142: "the only `!` form is `include_str`"

- **Finding**: `bk2-11`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (wording only; contradicts the Book's own 6854 and 7402)
- **Book**: content.html:6751 (ch. 12).
- **Spec**: §20: "`include_str` is a call of a `std` function ...; there is no `!` form (Appendix A.1 rule 4)";
  E0901 row "a macro invocation (`emit!` and `include_str!` included: write the function)".
- **Evidence**: `p/bang.msl` (`const T: str = include_str!("x.txt");`): `E0901 × macros are not part of the
  language ... there is no `!` form`.
- **Severity**: wording only. **Confidence**: high. **Recommendation**: "there is no `!` form at all".

### CD-143: a located crossing ends "on the nearest tick"; the spec rounds it up

- **Finding**: `bk2-16`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (wording only)
- **Book**: content.html:6217 "retakes the step so that it ends at the crossing, on the nearest tick".
- **Spec**: §15 T4 "A located crossing (§17.3) is rounded **up** to a tick ... The expression has crossed where
  they read it"; §17.3 rule 3; C.2 crossings row "rounded up to a tick".
- **Evidence**: the quotes. **Confidence**: high. **Recommendation**: "on the first tick at or after it".

### CD-144: "A large step is damped"; the reference solver does not damp by default

- **Finding**: `bk2-17`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (Book vs App. C.2 and the code; wording only)
- **Book**: content.html:11946 (ch. 20, "Finding the operating point").
- **Spec**: C.2 convergence row: "no damping by default (the plan's `NoDamping`); `NodeDamping` ... is opt-in".
- **Code**: `crates/piperine-analog-solver/src/convergence.rs:390` and `:404` `newton: Box::new(NoDamping)`.
- **Confidence**: high. **Recommendation**: drop the clause; keep the limiter half of the sentence.

### CD-145: the Book disagrees with itself (and the binary) on what the command offers

- **Finding**: `bk2-18`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (Book-internal and Book vs binary; the spec is silent on the CLI, wording only)
- **Book**: (i) noise: 6415 "The `piperine` command does not offer it yet: its analyses are the eight of chapter
  15"; 9483 "One of `op`, `dc`, `ac`, `transient`"; 9499 "The command line does four analyses"; 9611 "# op | dc | ac
  | transient"; the table at 11796 has no noise row; against 7624 "op, dc, ac, noise, transient, tf, pz, sens or
  pss" and the run at 11906. (ii) 12254 "its seven commands" against the nine rows of 7466-7476. (iii) `nodeset`:
  7651 "Read by: op, dc" against 7950 and 12040 "every operating point the run takes: ... a transient ... included".
- **Evidence**: `piperine run --help`: "--analysis <ANALYSIS>  op, dc, ac, noise, transient, tf, pz, sens or pss";
  `piperine run p/ns.msl --analysis tran`: "P0010: unknown analysis `tran`: the analyses are `op`, `dc`, `ac`,
  `transient`, `tf`, `pz`, `sens`, `pss`, `noise`"; `piperine --help` lists nine commands;
  `piperine run p/ns.msl --analysis transient --stop 1e-6 --print-step 1e-6 --nodeset a=0.5` runs (exit 0).
- **Confidence**: high. **Known overlap**: GAPS H2 (noise delivered by `analog-operators`).
- **Recommendation**: update the seven places.

### CD-146: convergence told as "two tests"; §17.1 has three

- **Finding**: `bk2-22`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (wording only, didactic simplification)
- **Book**: 5565-5600, 11946, 12001 ("two tests").
- **Spec**: §17.1: update, residual, and "3. Limiting. No `limit` instance is active (§18 rule 5)".
- The Book does say it elsewhere (11282). **Confidence**: high. **Recommendation**: one clause in 12001.

### CD-147: "the `= 0.0` on `vout` plays no part" in an operating point

- **Finding**: `bk2-23`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (wording only)
- **Book**: 11843 "An initial value is where a transient starts, not a constraint on the operating point";
  12045 "the operating point pays it no attention".
- **Spec**: §16 step 3 "Newton starts from the host's nodesets (§18), else from the nodes' `= value`, else from
  zero"; "Held nodes. A node's `= value` is where Newton starts." It is not a constraint (H3), but it is the
  starting iterate, which decides the equilibrium of a circuit that has several (what 12045 assigns to `nodeset`).
- **Evidence**: quotes only; not probed (needs a bistable circuit). **Confidence**: medium.
- **Recommendation**: "is no constraint here: it only seeds Newton".

### CD-148: stale cross-references and statements inside the Book

- **Finding**: `bk2-24`
- **Severity tier**: 7, wording only (Book against specification)
- **Owner of the fix**: spec-closure (Book pass, user Book review)
- **Class**: DV (wording only, Book-internal)
- 5660 "`gmin()` and `source_scale()` (chapter 18)": the model-side functions are chapter 13. 6296 "chapter 19
  gives the bound and the error" (the microstep bound): it is chapter 20 (12053, 12102).
- 12143 "Run. Today a generic device walks a body at every Newton iteration ... with dual numbers" against 12200
  "The intermediate form runs one way: it is compiled" (the interpreter is the test oracle, CLAUDE.md).
- 12110 (ch. 20) "The host can change a parameter between analyses ... or wait for an event and react to it"
  against 12394 "Run, once" and 12576-12585 (waiting for an event "not in the library today"; GAPS H1). The spec
  allows both (§23.1 rules 2, 11); the host does not yet.
- **Confidence**: high. **Recommendation**: fix the two numbers; reword 12143 and 12110.
