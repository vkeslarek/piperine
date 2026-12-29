# Amendment draft: the principles and the tables

> **Amendment A4 (decided 2026-12-11 by the orchestrator under the user's delegation) is folded into this file** by T463
> (phase 0e): "value input" is "operand" (P5.4, T1 row 20, T2), a device's port list holds carriers (`E0324`), P2.6 gains
> "a read through a parameter is not content", P2.10 the environment of a bound closure, P1.4 gives an engine impl to
> `Nature` alone of the nature traits (the others are impls of `Discrete<V>`, `Potential<Q>`, `Flow<Q>`), the last sentence of
> P1.5 and exception 10 are deleted (CD-2 reversed), so twelve exceptions remain. The text of each section is
> `a4-devices-and-instances.md`, section 11; the receivers are the last table of `compat/draft-receivers.md`.
>
> **Decision A4.7 (a value has no memory; a carrier has)** is folded the same way: its text is section 14 of that draft. P2.6's
> `cross(v(a) - 1.0)`, P2.7 (an `Event` "made by placing a `cross`"), P4.5's declarations of `cross`, `last_accepted` and
> `convolve` as modules and the code-map row `E0443` read as entry 14.14 item 4 gives them, from sub-phase 7d on; T1 keeps 24 rows
> (row 20 as entry 14.6 gives it) and the exceptions stay twelve.

**Status**: draft of phase 0b (T4), read by the review of T21 against the design. Nothing here is in `docs/spec/` yet.
**Sources**: `design.md` (components, normative tables, code map, exceptions, items D-1 to D-20) and `spec.md`
(requirement ids). `P1.5` is statement 5 of principle P1. `T1`, `T2`, `T3` are the tables of "The tables" below.
`d3-cross-tolerances.md` (this folder) settles D-3.

**How to read a citation.** The tag at the end of a statement names the requirement (`NAME-01`, `ELAB-07`, ...) or the
decision (`CD-n`, `SC-n`, `Dn` of the design, `A1` to `A3` of the user's amendments) that the sentence states. A
sentence with no tag restates the rule before it. "Lands in" names the sections of `docs/spec/` (and `docs/abi/`)
that carry the statements, by the phase of the design's "Spec amendment plan"; the principles are the reading order
of the amendment, and the spec states each of them in the section that owns the form (EXC-01 AC 1).

**Counts.** 52 statements (P1 18, P2 12, P3 10, P4 7, P5 5), 3 tables (T1 24 rows, T2 7 rows, T3), 12 exceptions (A4 deleted exception 10),
11 grammar items, 14 definitions, one code map. T1 has 24 rows, not the design's 23: the design counts its table
before the row owed by D-3, and this draft adds that row (see "T1").

---

## The five principles

### P1. Declared names

*Lands in*: Part I §3 rule 10, §3.1.3, §3.1.7, §3.4.2, §3.7.7, §3.7.8, §1.1 Resolution, §1.4.5, §1.5.1 to §1.5.5, §1.8.14;
Part II §4, §5.1 and the carrier-method lists, §6 rule 1 (`gnd`); Part IV §13 (rules 1, 2, 9, 14), §14 rule 1;
Appendix A (contextual keywords, rule 8), Appendix B (the type form `T?`), Appendix H (H.4, H.10); Part VII.

1. Every name a model can write is a **keyword** (Appendix A) or a **declaration** of some crate. There is no third
   kind. [NAME-01; SC-18, CD-74]
2. What only the engine can provide is a declaration of `std` marked `extern "intrinsic"`: a `struct`, a `trait`, a
   `fn`, a method, a `module`. The declaration states everything the front end needs: its signature and the stages of
   P4.5. The engine gives the body or the layout. `extern "intrinsic"` and `#[stage]` are legal in `std` alone
   (`E0125`, whose row gains `trait` among what the string marks, and `#[stage]` outside `std`). [NAME-01; CD-74]
3. The primitive types are intrinsic structs of `std::core`: `bool`, `str`, `Event`, `UInt<const N: usize>`,
   `Int<const N: usize>`, `Float<const N: usize>`. Two facts are stated with them, because declarations cannot stand
   on their own there. (a) The header of `UInt` names itself: `usize` is `UInt<64>`; that is legal because an
   intrinsic struct has no fields, so nothing is laid out to read its header, and §3.8.4 already fixes the type of a
   const parameter to an integer type or `bool`. (b) `uN`, `iN`, `fN`, `usize` and `isize` are names the prelude
   answers for every `N`: `u8` is `UInt<8>`. It is a family of prelude names, not of tokens, so it is shadowed like
   every prelude name (P1.8). The POM stores the name as written; the link to `UInt<N>` is a resolution link. Tuples,
   arrays, `()`, `fn(..) -> R` and `_` are type forms of the grammar. [NAME-02; CD-27]
4. An **intrinsic trait** takes `impl`s in `std` alone; a written `impl` elsewhere is `E0187` (§3.7.7 gains the
   sentence). Its impls are written in `std` wherever MSL can write them: `Integer` for `UInt<N>` and `Int<N>`;
   `RecordValue` for the number types, `bool` and `str`, and structurally, by P1.12, for a tuple, an array, a struct
   and an enum whose every part has it (so a struct with a text field, `(u8, str)`, `[str; 2]` and `Option<str>` are
   record values, §22.9.1 rule 1 in full; no blanket impl is written, so nothing overlaps); `TableRow` for the number
   types, `bool` and `Option<T>`, and structurally for tuples, arrays and structs (it joins the derivable set); the
   carrier traits of P1.5. A struct or an enum is a `RecordValue` without a `#[derive]`, because a record field never
   asked for one; `RecordValue` itself is never written in a `#[derive]` (`E0904`). The engine gives an impl only
   where no MSL text can: `Fn(A, ..) -> R` (a closure, a function item and, by its port list, a module or an alias);
   `RecordFields` (the anonymous record of one call, §3.2.13); `Probe` (a probe call). A probe call checked against a
   `P: Probe` bound is the reference to the branch it names and is used as P2.3 uses any reference; anywhere else it
   is its `f64` value, so `let x = v(a);` is an `f64` and `ddx(e, x)` is `E0451`. A `nature` declaration (`nature N;`, with no body) implements
   `Nature` and nothing else: what its carriers can do is written as `impl`s of `Discrete<V>`, `Potential<Q>` and `Flow<Q>` in
   `std` or by the model, and `Continuous` and `Conservative` follow from them by two blanket impls (A4; NAME-16). The engine
   gives no impl of `Discrete<V>` or `Conservative`. [NAME-03, NAME-16; CD-31, CD-36]
5. The carrier methods are methods of three intrinsic traits of `std::core`, found by the lookup of P1.9; no impl
   outside `std` (P1.4):

   ```
   pub trait Changes<V>  { fn changed(self) -> Event; fn prev(self) -> V; }
   pub trait Shared<V>   { fn others(self) -> V; }
   pub trait Conserved   { fn inflow(self) -> f64; }
   impl<V, N: Discrete<V>>      Changes<V> for N { extern "intrinsic" fn changed(self) -> Event; extern "intrinsic" fn prev(self) -> V; }
   impl<X, V, N: Resolve<X, V>> Shared<V>  for N { extern "intrinsic" fn others(self) -> V; }
   impl<N: Conservative>        Conserved  for N { extern "intrinsic" fn inflow(self) -> f64; }
   ```

   A nature may have several `impl Resolve<X, V>`, one per driven type (§5.2.15): a drive picks its impl by the type it
   drives, two driven types on one carrier are `E0225`, a literal several impls accept is `E0181`. Two receivers are
   not a nature type, so the engine gives their impl of `Changes<V>`: a param name (§5.3.1) and a field or element of
   a discrete carrier. `inflow()` needs a port (`E0243`). A receiver with no impl keeps the code the spec has for it:
   `E0230` (`changed`, `prev` on a node), `E0224` (`others` on a one-driver carrier), `E0243`, `E0211` (any of them on
   an array of carriers or a bundle). A generic over a nature is checked once, in its definition: a probe asks `N: Continuous`
   or `N: Conservative` (or `Potential<Q>`, `Flow<Q>`), and a probe on a nature without the capability is an unsatisfied bound,
   `E0187` (A4 reverses CD-2). [NAME-04, NAME-15; CD-66]
6. `gnd` is a **contextual keyword**: the literal of the reference node of every continuous nature, wherever a value
   name is read. No item and no binding of a value takes the name: an item of any kind (a `mod` included), a port, a
   signal, a `let`, a param, a function or closure parameter, a loop variable and a pattern binding named `gnd` are
   `E0457`. A field and an enum variant named `gnd` stay legal: they are read after `.` or `::`, never as a value
   name. `E0457` keeps its number; its row loses `Nature` and `str` (P1.8) and gains the bindings. Appendix A lists
   `gnd` among the contextual keywords and amends its rule 8. [NAME-05; SC-9, CD-56, CD-60]
7. The compiler recognises a `std` item by the identity of its declaration, never by a spelling or by the length of
   the path written: `potential(n)`, `std::core::solve::potential(n)` and a re-export are the same call. The one link
   from a declaration to its engine body is `LanguageItem::PATHS` (exception 4). [NAME-01; CD-74]
8. A prelude name is shadowed like any imported item (§3.4.8): `Nature`, `str`, `bool` and `u8` included. [NAME-01; CD-60]
9. **Method lookup, stated once** (replaces §3.1.7 and the last two sentences of §3.7.8; closes G.67). For `x.f(..)`
   with `x` of type `T`, the candidates are taken rank by rank and the first rank with a candidate decides:
   (1) the functions of the inherent `impl`s of `T`; (2) the functions of the traits implemented for `T`, the trait
   being in scope or not (CD-30), by an `impl` the crate of the call can see: one written in that crate or in a crate
   it depends on, directly or through others. If `x` is a reference that reads a value of type `V` (a discrete
   carrier, a param), the same two ranks follow for `V`. An `Event` in a guard or a reaction body takes that second
   rank as a reference does (P2.8). Two candidates in one rank are `E0164`; the call is then written by path
   (`Tr::f(x)`). The path form follows the same order: for a carrier it chooses among `Tr`'s impls the nature's first,
   then the value's. A carrier is a receiver like any: rank 1 decides, so an inherent function of a nature named
   `changed`, `prev`, `others` or `inflow` hides the carrier method, which stays reachable as `Changes::changed(x)`.
   `E0131` and its list of four names go. Two rules make that sound. (a) An inherent `impl` is written in the crate
   that declares the type, a nature included: only `std` writes `impl Bit<bool> { .. }`, so no other crate can put a
   `prev` or a `rise` in rank 1 of a `std` nature (it is `E0187` at the `impl`). (b) Rank 2 holds only what the
   calling crate can see, so `self.changed()` inside `std/values.msl` has `std`'s candidates alone. Two inherent
   `impl`s whose headers overlap (the test of §3.7.6) that both declare `f` are `E0162` at the second, so
   `impl Bit { fn rise }` beside `impl Bit<Logic> { fn rise }` (one nature, two types) stays legal and
   `impl<T> W<T> { fn f }` beside `impl W<u8> { fn f }` is refused. `Lift` (P1.18, P5.1) does not enter method lookup,
   so it cannot make an `E0164`. [NAME-06; CD-30, CD-47, G.67, D-18]

   **Operators are declared trait functions** (rules 10 to 15).
10. Every operator is the function of a trait declared in `std::traits`. H.10 gains `Add`, `Sub`, `Mul`, `Div`, `Rem`
    and `Neg`, each `<Rhs = Self, Out = Self>` (`Neg` has no `Rhs`), and `PartialOrd<Rhs = Self>` gains `lt`, `le`, `gt`
    and `ge`. H.10 rule 5 ("the arithmetic and ordering operators have no trait") is reversed: a model may implement
    them for its own types. An operator applied to operands with no impl is `E0180`, naming the missing impl and, in a
    generic body, the missing bound (CD-82 item 8). **Settlements.** (D-6) `Out` is inferred like any generic argument;
    two impls with the same `Rhs` are `E0187` (H.10 rule 2), and two with different `Rhs` that both take the operands
    make the operator `E0181` (NAME-07 AC 8). (D-10) An operator is typed as the path form `Add::add(a, b)`, never as the dot form `a.add(b)`:
    the path form chooses the nature's impl first and the value's after (P1.9), so for operands that are carriers it
    agrees with P2.8 ("an operand of an operator reads") and a user nature with `impl Add for MyNature` is added as
    that impl says; every program accepted today is unchanged, because no `std` nature implements an operator.
    [NAME-07; CD-15, CD-18, S9, SC-26, D-6, D-10]
11. The number types get their operators from impls written in `std` with intrinsic bodies
    (`impl<const N: usize> Add for UInt<N> { extern "intrinsic" fn add(self, rhs: Self) -> Self; }`, and so on for
    `Int`, `Float` with `Rem` for the four float widths, `bool`, and `str` for `PartialEq` and `PartialOrd`,
    lexicographic by code point). What a type lacks, it lacks by having no impl: floats have no `Eq`, `Ord`, `Hash`;
    `bool` has no `PartialOrd`; `bool`, the integers, the floats and `str` have no `Default`. No list of exceptions is
    written. [NAME-07; CD-15, CD-16]
12. **Structural types derive.** A tuple, an array and `()` implement each derivable trait (`PartialEq`, `Eq`,
    `PartialOrd`, `Ord`, `Hash`, `Debug`, `Default`, `Repr`, `RecordValue`, `TableRow`) exactly when every part does.
    `()` has no part, so it has them all, with a `Repr` of width 0. A width of 0 restricts nothing: `()`, a unit
    struct, a single-variant enum and `[T; 0]` are carried types and record fields like any. §22.9.1 loses "`()` alone
    has no `Repr`"; a field of type `()` is printed `()`. `Option` is an enum of `std` with `#[derive(..)]` like any
    enum, so `() == ()` holds, `Option<u8>` is ordered and `Option<bool>` is not. [NAME-08; CD-16]
13. The associated constants of the number types are declared in their `std` impls: `MIN`, `MAX`, `BITS` for the
    integers; `EPSILON`, `MIN_POSITIVE`, `MAX`, `MIN`, `INFINITY`, `NEG_INFINITY`, `NAN` for the floats. `u8::MAX`
    resolves (§1.1 Resolution). [NAME-09; CD-81 item 1]
14. An Appendix H method is typed from its declared signature; no row is "typed by contract". `sum` is bounded by `Add`
    and by an ordinary `std` trait `Zero { const ZERO: Self; }` implemented for the number types; `fold` types its
    accumulator by P5.2; `zip` takes any `IntoIterator<T>`, an ordinary `std` trait implemented for iterators, integer
    ranges and arrays; `and_then` takes any `Fn` value; `rev` is declared on the trait the reversible sources
    implement. `parse_table`, `parse_hex`, `table_model`, `logic` and `matches_bits` are typed from their signatures,
    their const generics inferred from the expected type (P5.2) and their text parameters `#[stage(const)]`.
    [NAME-09; CD-70]
15. **`as` is the function of an intrinsic trait**, `As<T> { fn cast(self) -> T; }`. Its impls are written in `std`,
    one per row of §1.4.5: integer to integer, integer to float, float to integer, float to float, `bool` to integer,
    each with an intrinsic body that is the row's text. An enum without fields implements `As<uN>` and `As<iN>` by its
    declaration (its discriminant). `x as T` with no impl is `E0182`. The last row ("a type to the same type") is a
    definition: `x as T` with `x: T` is `x`, with the warning `W0101`. A model writes no impl of `As`. The table of
    §1.4.5 stays as the description of those impls. [NAME-10; CD-80]
16. **`||` and `&&` are trait functions.** `std::traits` declares `LogicalOr<Rhs = Self, Out = Self>` and
    `LogicalAnd<Rhs = Self, Out = Self>`, each with one function whose right operand is a closure:
    `fn logical_or<F: Fn() -> Rhs>(self, rhs: F) -> Out` and `fn logical_and<F: Fn() -> Rhs>(self, rhs: F) -> Out`.
    `a || b` is `LogicalOr::logical_or(a, || b)` and `a && b` is `LogicalAnd::logical_and(a, || b)`. The `bool` impls
    are written in MSL (`if self { true } else { rhs() }`), so short-circuit is the body of the impl and no rule of
    evaluation. `impl LogicalOr for Event` and `impl LogicalAnd<bool> for Event` have intrinsic bodies: the first
    fires in a microstep when either fires (one run of the reaction), the second fires when the event fires and the
    guard, called in that microstep, is true (§13 rule 1). `!` has no `Not` impl on `Event` and `bool && Event` has no
    impl, so outside a guard and a reaction body both are `E0180` naming the missing impl; `E0440` is retired, not
    narrowed. `settle() || ev` is `Event || Event`. The definition of "event position" leaves §13; §13 rules 1, 2, 9
    and 14 restate the impls and P2.8. A model may implement `LogicalOr` and `LogicalAnd` for its own types.
    [NAME-11; A1, D-16]
17. **`?` is the function of `Try`.** `std` declares `trait Try<T, R> { fn branch(self) -> ControlFlow<T, R>; }`
    and `enum ControlFlow<C, B> { Continue(C), Break(B) }`; `Option` implements `Try` in MSL
    (`impl<T, U> Try<T, Option<U>> for Option<T>`). `x?` is
    `match Try::branch(x) { ControlFlow::Continue(v) => v, ControlFlow::Break(r) => return r }`, `R` being the result
    type of the enclosing function or closure, taken from P5.2. A result type with no impl is `E0180`, naming the
    missing impl, where `E0185` stood; `?` outside a function and a closure stays `E0185`, as `return` there. "`?`
    needs a function that returns an `Option`" is no longer a definition of the language. A model may implement `Try`
    for its own types. [NAME-12; A2, D-17]
18. **`Option` is an ordinary enum, and `T?` is its type.** `std/option.msl` declares `Option<T>` as an enum with
    `#[derive(..)]`; its Appendix H.4 methods and its impls of `Try`, `Omittable` and `Lift` are MSL text. `unwrap`'s `None` arm
    calls `std::core::panic`, the one declaration of the panic of §1 rule 11 (§22.8; T21 ruling R-1). No rule of
    the compiler, the checker, the elaborator or the transpiler names `Option`: it is laid out by the derived-enum rule
    of §2 (one tag level, true for `Some`, then `T`), and the `Option` row of §2's table is a consequence of that rule.
    `T?` is type syntax for `Option<T>` in every type position (the type of a `let`, a field, a result, a parameter, a
    param, a generic argument, an `analog` `let`); the POM keeps it as written; `x as T?` is `(x as T)?`. `std` also
    declares `trait Omittable { fn omitted() -> Self; }` and `trait Lift<U> { fn lift(x: U) -> Self; }`; `Option` is
    the one `std` type that implements `Omittable` (`omitted()` is `None`), and `impl<T> Lift<T> for Option<T>` is the
    one `std` impl of `Lift`. `Option::expect` leaves `std`. [NAME-13; A3, CD-92]

**Settlements of this principle (one line each).** D-6: `Out` is inferred and an ambiguous `Out` is `E0181` (P1.10).
D-10: an operator is the path form `Add::add(a, b)` (P1.10). D-16: `LogicalOr`/`LogicalAnd`, `logical_or`/`logical_and`,
`F: Fn() -> Rhs` (P1.16). D-17: `Try<T, R>` and `ControlFlow<C, B>`, `R` by P5.2, `E0185` kept outside a function (P1.17).
D-18 is stated in P5.1.

### P2. Elaboration values

*Lands in*: Part I §1.2.9, §1.4.7, §1.5.11, §3 rule 7, §3.1.5, §3.1.6; Part II §7 rule 9; Part III §8.2.12, §8.2.14, §8.4.1,
§8.4.6; Part IV §13 rule 8; Appendix H `:191`, `:256`; the `E0133` and `E0441` rows; ABI Part I (the text leaf).

1. A type either implements `Repr` (or is a `fn(..) -> R` pointer) or it does not. A value of a type that does not is
   an **elaboration value**: a `str`; a closure; a template; an instance name; an `Iterator<T>`; an `Event`; a
   **reference** (a carrier, a node, a port, a bundle, an element or field of one, a param name); and an aggregate
   (tuple, array, struct, enum) with such a part. [ELAB-01]
2. An elaboration value has a finite set of **leaves known at elaboration**: the sites of the source that make one (a
   string literal, a closure expression, a carrier, a template expression, an iterator chain, an event source
   `cross`, `at`, `changed()`, `settle`). *Which* leaf it is at a moment of the run is a **selector**, and what a leaf
   captured when it was made is its **environment**; both are ordinary run-time data that the implementation keeps
   and no model names. A leaf is a site, whatever it captured; for a reference the leaf is the elaborated carrier or
   node (one `signal mem: [Bit<u8>; 4]`, or one `node` under a generation `for`, makes several), an index is part of
   the selector, and the set is finite because the design is. The leaf set of an expression is the set of sites that
   can reach it; for a variable at the head of a loop and for a parameter of a recursive function it is the least
   fixed point over the sites that reach it. An environment may itself hold an elaboration value, so its size is a
   run-time quantity as the depth of a recursion is, bounded by the call depth of C.2 (`E0105`). An `if`, a `match`,
   an index, an assignment and a loop only compute the selector: a closure reassigned under a run-time `if` or inside
   a `while`, a closure that captured the value a local had when it was made (`let k = 1; let f = |x| x + k; k = 5;
   f(1)` is 2), a closure chosen by a param the host may set, and `if m > 3 { "pass" } else { "fail" }` all run. A
   capture is by value, at the making (§1.4.6). [ELAB-01; CD-61]
3. **A use that reads or calls dispatches on the selector.** Calling `f(x)` runs the body of the leaf the selector
   names, with its environment; the arguments are evaluated once, before the dispatch. Reading a chosen discrete
   carrier, probing a chosen node, calling a method on a chosen reference, naming a chosen probe as the second
   argument of `ddx`, emitting a chosen text, and committing to a chosen carrier that the module drives are the same
   dispatch. A commit makes no structure: T2 fixes the drives, and which leaf receives this commit is the selector.
   For the drive checks (`E0220`, `E0221`, `E0222`) a commit whose selector is not `const` is a commit of every leaf
   of its set. A commit through a bound reference (`let r: Bit<u8> = xs[k]; r <- 1;`, P2.8) is this same dispatch under
   the same checks. The index of a dispatch is checked in the run, like the index of any array (`E0105`), so a guarded
   commit `if D > 0 { ys[0] <- acc; }` at `D = 0` is legal by this rule alone. Nothing about the choice need be
   `const`, and a param that makes it stays settable. [ELAB-02; CD-70]
4. **A use that makes structure needs one leaf.** The structure of a design (its instances, carriers, nodes, branches,
   contributions, event sources, streams) is fixed at elaboration. Where an elaboration value decides structure,
   everything its selector at that use depends on **MUST** be `const`, which leaves one leaf: the head of a placement
   (which template), a connection (which carrier or node), the target of a contribution or of a definition, the head of
   an `on` (which event sources), a stream name, a const position of T1. The test is the stage and never what the
   evaluator happens to know: `Sink(if sig { a } else { a })` with `sig` a signal is refused although both arms name one
   node. Otherwise it is `E0133` (an index that does not fold keeps `E0188`), whose row becomes "structure chosen by a
   value later than `const`"; the message names the use and the value. Every condition, index and call that the
   selector of such a use depends on, written at the use or reached through a `let` or a function, is a **required**
   position (P3.3; T1 row 4), and a param it reads is structural (P4.6): `let s = Sink(if p > 0.0 { a } else { b });`
   is legal and `p` is structural; the same condition over a signal is `E0133`. T1's dagger applies to these uses and
   to no other: the same `if` under a probe, `v(if q > 0.0 { a } else { b })`, is a read (rule 3) and `q` stays
   settable. [ELAB-03]
5. A loop whose body places an instance, contributes or declares an item is unrolled, and its trip count **MUST** be
   `const` (`E0351` for a placement, `E0416` for a contribution, `E0340` in generation); a param read there is
   structural. A loop whose body does none of these is an ordinary run-time loop, whatever its bounds. [ELAB-04; CD-65]
6. The **content stage** of an elaboration value is the latest stage (P4) of what it encloses: its selector, the values
   of its environment, and for each leaf what it reads. For a closure leaf, the stage of its body with its parameters
   taken as `const`; for an event source, its guard and its arguments; for a reference, the stage of reading it
   (`discrete`, `continuous`, `param`); a text alone is `const`. The content stage is the stage of the value: it is what
   P4 propagates and what a position or a `#[stage]` parameter bounds. `fn rise(self) -> Event { self.changed() &&
   !self.prev() && self }` has content stage `discrete`; `cross(v(a) - 1.0)` `continuous`; `|lag| k * v(a)` is
   `continuous`, so as `second_integral` of `convolve` (`#[stage(analysis)]`) it is `E0458`. **A read through a parameter is not
   content.** A probe or a carrier read whose handle is a parameter of the closure has the stage of that parameter, so it is
   `const` in the content stage and takes the stage of the argument at each call: `|a: Electrical, b: Electrical| k * v(a, b)`
   has content stage `param` and is a legal param value, and its call in `analog` with nodes is `continuous`. A captured node
   (`|x| k * v(a)`) and a read of `now()` or `temperature()` stay content (`E0321`, `E0323`). [ELAB-05, ELAB-13; CD-67]
7. An elaboration value may stand wherever a value of its type may stand: bound by a `let`, assigned, passed,
   returned, stored in an aggregate, matched, chosen by an `if` or `match`, named as a type in a signature. No type has
   a list of positions of its own. An `Event` is made by placing a `cross` or an `at`, and T1 says where a module is
   placed: a `cross` in an `analog` block is a placement like any other there, and in a reaction body it is `E0350`,
   the code of every placement there. `E0443` is retired. [ELAB-06; CD-61, QC3, L59, L87, L93]
8. **Reading.** A reference is not a copy (§1.4.7 stays). A reference to a discrete carrier or to a param, or an array
   of them element by element, reads its value wherever the expected type (P5.2) is not its own reference type. It
   stays a reference where the position names one: a `let`, a parameter or a result annotated with a nature or bundle
   type; a parameter bounded by a trait implemented for a nature and not for its value (`Nature`, `Discrete<V>`,
   `Conservative`, `Changes<V>`, `Shared<V>`, `Conserved`); a connection; the receiver of a carrier method or of a
   function whose `self` is the nature; the target of a commit. (D-9) The bound is described by that trait property, not
   by a list of three, so a trait of a user nature that only natures implement keeps its references. An operand of an
   operator reads (P1.10), so an operator on two carriers is the operator of their values. With no expected type it
   reads: `let c = a;` is a `u8`, `(a, b)`, `[a, b]` and `Some(a)` are values, and `T` of `fn id<T>(x: T)` called as
   `id(a)` is `u8`. This replaces §3.1.6. A node has no value to read and is unaffected. An `Event` reads as the `bool`
   "it fired at this instant" (§13 rule 9) in a reaction body or a guard, taking the second rank of P1.9's lookup, so
   `!en.changed()` and `a.rise() || busy` have their `bool` meaning there; anywhere else that read is `E0441`. The other
   operations on a reference are: probe (a node), pass, project (field, element), connect, call a carrier method (P1.5),
   and drive where T2 gives the drive. [ELAB-07; CD-76, D-9, A1]
9. **`Repr` is the run-time form of a value.** What has none has no bits to keep between instants or to hand across the
   host boundary: an elaboration value is never carried or committed, nor the payload of a carried value (`E0112`; for
   an `Event` `E0441`), and the host cannot `set` one (P2.10). A record field takes a type that implements
   `RecordValue`, and `str` has that impl in `std` (P1.4); what travels is the selector (P2.3) and the record writer
   prints the text of the leaf. ABI Part I's field leaves (`BOOL` to `F64`) gain a **text leaf**, an index into the texts
   of the design; in the IR that field is an `EmitField::Value` of `ValueType::Text`, and `EmitField::Text` stays the fixed
   text (PARA REVISAO, 2026-12-22); a field that is an enum without `Repr`
   (`enum R { T(str), N(u8) }`) is laid out as its tag and then the leaves of every variant side by side. [ELAB-08;
   CD-134]
10. A param or an operand of an elaboration-value type is legal. The value bound to such a param is a bound param
    value of T1, so its content stage is at most `param`: a text, a template, a closure over params and constants. A
    closure that probes and a reference are therefore no param values (`E0321`); a reference is passed by a port. By
    P2.9 it is fixed at elaboration: the host has no value of these types to `set`, the metadata lists the param as not
    settable, and a `set` of it is refused with the code Part VIII's table names (D-15). The **environment** of a bound closure (what
    it captured: params and constants of the placer) is recomputed at a host `set` of a param it captured, and that param stays
    settable; the leaf is fixed (A4). [ELAB-09, ELAB-12; L87, L93, D-15]
11. A function pointer `fn(..) -> R` is a run-time value: a selector with no environment. A function item and a closure
    that captures nothing coerce to it; a closure that captures does not (`E0180`). It has no `==` (`E0180`).
    [ELAB-10; L84, L85, CD-81 item 4]
12. **One exception, kept because it was decided.** An `H?` with `H` a reference type has no expression: a parameter of
    that type is bound by a reference or left out, and `None` or `Some(n)` written for it is `E0180`. P2.1 alone would
    accept both. [ELAB-11; CD-102; exception 1]

### P3. One evaluator

*Lands in*: Part I §1.2, §3.9.3, §3.9.4 (`const fn` leaves), §3.1.5; Part III §8.2.7, §8.3.14; Part IV §14 rule 9, §14.2.3;
Appendix B.2.3, C.1.1, C.2, H (the derivative column); the rows `E0104`, `E0105`, `E0106`, `E0126`, `E0188`, `E0341`, `E0459`.

1. The value language (expressions, statements, patterns, calls, the methods of Appendix H) has one semantics, and the
   front end has one implementation of it: a **partial evaluator**. [EVAL-01; CD-1, CD-17, CD-46, CD-75, CD-78]
2. For every expression the evaluator gives a **residual**, an ordinary IR expression, and where P3.3 asks for one a
   **known value**. For an elaboration value it gives the leaf set of P2.2 and a residual selector. There is no other
   reader of the source: a const context reads the known value; the lowering emits the residual; `ddx` differentiates
   the residual (P3.9). The checker calls the evaluator for an array length or a const argument in a mode that yields
   the known value only (no IR is built at check), and elaboration calls the same code for both outputs. What the
   checker learns is kept in `Types` or a side table, never in the POM. **The order**: a const position is typed, then
   evaluated; the evaluation demands the check of each function and constant it calls, so checking and evaluating are
   one demand-driven pass over items. A demand that reaches itself (`const A: usize = B + 1; const B: usize = A + 1;`,
   a length that reads the type it is part of) is `E0188`, and the message names the chain. [EVAL-02]
3. **When it reduces: three classes, decided by the position and the stage, never by what the evaluator happens to
   know.**
   - **Required.** A position that admits only `const` (the `const` rows of T1, the trip count of an unrolled loop, and
     by T1 row 4 every condition, index and call that selects the leaf of a use of P2.4) is evaluated to a known value.
     A panic there is `E0104`, and the limits of P3.8 apply. A required evaluation is made only in code that is
     elaborated: nothing is evaluated inside an arm that P3.7 prunes. An `if` that P3.7 does not prune protects nothing:
     `fn f<const D: usize>() { if D > 0 { let ys: [f64; D - 1]; } }` at `D = 0` is `E0104`.
   - **Conditional.** The condition of an `if` or `match` whose arm makes structure (places, contributes, declares an
     item) is reduced exactly when its stage is `const`; then one arm is elaborated (P3.7). When its stage is later,
     nothing is reduced and every arm exists (§8.3.14, §11 rule 3): `if j > 0.0 { i(b) +> .. } else { i(b) +> .. }` with
     `j` a settable param stays a run-time selector and `j` stays settable. This class asks nothing of its condition and
     makes no param structural. A condition that selects a leaf for a use of P2.4 is required, not conditional.
   - **Specialised.** A call of a function whose signature has an elaboration-value type, as a parameter or as its
     result, is not a residual call: the function is specialised once per tuple of its type and const arguments and of
     the leaf sets of its elaboration-value arguments (a fixed point where the function is recursive), and the
     specialisation is memoised and called. Selectors, environments and every `Repr` argument stay run-time arguments of
     it. A recursion that passes the same closure down meets its own specialisation; one that wraps its closure at each
     level has the leaf set {the caller's closure, the wrapping closure} and builds the chain of environments in the
     run. Only a recursion whose type or const arguments grow at each level has no end, and it stops at the limit of P3.8.
   - **Everything else is residual**: the expression is lowered as it is written, and a value the evaluator could compute
     is not substituted for it. `if run_time { 1 / 0 } else { .. }` is a residual that panics in the run if reached
     (`E0105`); a reaction's `for i in 0..200000 { .. }` is lowered as a loop. [EVAL-03]
4. The spec has no "inlined function": the specialised class of P3.3 is the whole of it. Appendix C.1.1 keeps "an
   implementation may inline" as a note. [EVAL-03; P5.3]
5. **A const context is a required evaluation**, so const evaluation is the whole value language: every form and every
   Appendix H method legal in a reaction is legal in a `const`, a param default, a `where`, an array length, a const
   generic argument, a discriminant, a width. `const fn` leaves the language: any function whose call the evaluator
   finishes is callable in a const context. An array length may be any const expression over const generics
   (`[f64; N * (N + 1) / 2]`). Two lengths are the same type when they evaluate equal at an instantiation; inside a
   generic definition, where they have no value, they are the same when they are the same expression token for token
   (`N + N` and `2 * N` are not). [EVAL-04; CD-26, CD-48, CD-54, CD-55, CD-72, CD-73]
6. **No position has a sub-language.** A position that takes an expression takes any expression of its type and of the
   stage P4 admits: a definition, a guard, an event argument, a selector, an initial value, a bound param value, and every
   input of a core module (the `psd` of `noise`, the inputs of `convolve`, `limit`, `ddt`, `delay`). `let`, patterns,
   `if let`, guards, `match`, loops, `break`, `continue`, `return`, a call of any function and an `Option` binding are
   legal wherever a block is. Every pattern of B.3 is legal wherever a pattern is: literal (string literals included),
   unit struct, range, or-pattern, `@`, struct, tuple struct, array with one `..` (a second is `E0184`), binding. A `for`
   iterates an array, a range or an iterator, with any irrefutable pattern. [EVAL-05; CD-51, CD-77, CD-19]
7. **A `const` choice over structure elaborates one arm.** By the conditional class, an `if` or `match` whose arm makes
   structure and whose condition is `const` elaborates only the arm taken. The other arms are type-checked and nothing
   else: no required evaluation is made in them, their placements make no instance and their items do not exist. A
   generation `if`/`for` (§8.2.7) is this rule in a position that requires a `const` condition (the statement level of
   a module body and of a `digital` block, `E0340`); it is no separate construct. Whether a condition over a param is
   `const` depends on whether that param is structural, and a param is structural when any position of the module reads
   it as `const` (P4.6). [EVAL-06; CD-65]
8. **Limits and termination.** Appendix C.2 gains three limits (the call depth it has already bounds a chain of
   environments, P2.2). *Evaluation steps*: a step is one call of a function or one iteration of a loop inside a required
   evaluation; *specialisations*: the number of specialisations of one function. Passing either is **`E0106`**.
   *Instance depth*: the nesting of instances; passing it is `E0341`. A recursion in `analog` or anywhere else that
   makes no structure is a residual recursive function and is legal. `E0126` is narrowed to a recursion whose body makes
   structure and whose depth is not `const`. A panic in a required evaluation is `E0104`, in a run `E0105`. A negative
   shift amount panics. [EVAL-07]
9. **`ddx` is the forward tangent of the residual.** §14.2.3 keeps its meaning, leaf for leaf: a probe of the same branch
   contributes 1, the reversed branch -1; any other probe, a value of the environment (`now()`, a param, a carrier read)
   and the result of any other instance are constant; `limit` is transparent; the flow of a branch that has no potential
   contribution is a probe like any other, contributing 1 against itself; a value fixed during the solve has no tangent.
   The Resolution (`ddx(v(g) - v(s), v(g, s))` is 0) holds. There is one rule:
   - *The tangent of a value* against a leaf has the shape of the value over its `f64` parts: an `f64` for an `f64`; a
     struct, tuple, array, enum or `Option` of tangents for a composite; for an elaboration value, the tangent of its
     environment (the selector has none; a text, a reference and a `fn` pointer have no environment); nothing for an
     integer, a `bool`, a text or a float of another width, which are constant. A conversion out of `f64` (`as` to an
     integer or to `f32`, `f16`, `f128`) is a rounding function whose derivative, 0, is declared in H's derivative column
     like that of `floor`. No form yields a silent 0.
   - *The tangent of a statement* is a statement beside it, under the same control flow: `let x = e` gains `let dx = de`;
     `x = e` gains `dx = de` before it; a pattern binds the tangents of what it binds; a loop, `break`, `continue` and an
     early `return` run as written, each carrying its tangent.
   - *The tangent of a function* `f` is the function `f'(args, dargs)` whose body is the tangent of `f`'s body, one per
     instantiation of `f` (its type and const arguments, and its specialisation when it takes an elaboration value), made
     once. `f'` returns the value with its tangent, and a call `f(a)` under a `ddx` becomes the call `f'(a, da)`: the body
     runs once, so a function that emits a trace emits once. The `f'` of a closure leaf takes the environment and its
     tangent as well. A recursive `f` has a recursive `f'`; a function with a loop has an `f'` with the same loop.
   - *The unit.* `ddx(e, p)` in a block reads `de` where it stands, so the tangent statements of the statement prefix of the
     enclosing `analog` block, and of the body `let`s it reads, exist for the leaf `p`: one set per distinct leaf named by
     a `ddx` of the block. An operand is the placer's expression, read where the instance reads it (P5.4), so it is
     differentiated as written.
   - *Tangent statements are statements.* A second `ddx` over a name that holds a first takes the tangent of the tangent
     statements, by the same rule.
   - *Methods.* Every `f64` method of Appendix H has its derivative in a column of H, and a method is not added without one.
     `a % b` is `da - db * trunc(a / b)`; `a.rem_euclid(b)` is `da - db * signum(b) * floor(a / abs(b))`. The rounding and
     sign functions have derivative 0.
   - *The one refusal.* A call through a `fn` pointer has no `f'` to name. If any argument's tangent is not identically zero
     it is **`E0459`**; otherwise its tangent is 0. A callee that is an elaboration value is dispatched first (P2.3) and each
     leaf has its `f'`.

   The value of the flow of a branch with no potential contribution is the sum of the module's flow contributions to that
   branch (§11 rule 1); a contribution to the branch that reads it is a cycle with no unknown (`E0353`); under `ddx` it is a
   leaf, never that sum differentiated. The result of an instance is a named value read any number of times (P5.4), so the
   `limit` inside `e` and inside `de` is one site. The enumerated list of forms of the amendment of 2026-11-23 goes.
   [EVAL-08; CD-59, L73, SM-02, SM-05, SM-16, SM-18]
10. A result at elaboration **MUST** equal the result of the same expression in a run, bit for bit (H rule 3). `f64` goes
    through the `float_row`/`Ieee754` path of the other float formats. That path calls the platform's routines, the same
    ones the generated code calls, so on one machine equality is the expected case; only `f16` and `f128` are correctly
    rounded. A known `f64` is never substituted outside a required evaluation, so a mismatch can touch only const
    contexts. Three exposures remain and are named in C.2: `powi` (its precision is unspecified), a cached device library
    reused under another `libm`, and the compiler folding a literal argument. [EVAL-09; CD-72]

### P4. Stages

*Lands in*: Part I §3 rule 0, the class table, rule 6, §3.1.4; Appendix B.2.1 (T1, replacing B.2.1 to B.2.3); Part IV §14
"Allowed in" column, rules 3 to 5, §14.2.1; Part III §8.2.5 and its four restatements, §8.3.4 table, §8.1.2; the rows
`E0122` (retired), `E0450`, `E0601`.

1. Every expression has a **stage**, the earliest moment its value is fixed, on one ordered list:

   `const` < `param` < `analysis` < `discrete` < `solve` < `continuous` < `linearized`

   - `const`: literals, `const` items, const generics, structural params.
   - `param`: a param the host may set.
   - `analysis`: `temperature()`, `simparam(..)`, `analysis(..)`, `multiplicity()` (constant during an analysis).
   - `discrete`: a read of a discrete carrier, `prev()`, `others()`, a definition, the result of an instance whose inputs
     and body are discrete.
   - `solve`: what is fixed during one solve: `now()`, `freq()`, `gmin()`, `source_scale()`, `is_static()`, and the result of
     `last_accepted(x)`.
   - `continuous`: a probe, `inflow()`, the result of `ddt`, `delay`, `limit`, `noise`, `convolve`, and what depends on them.
   - `linearized`: `ddx`, `ac_stim`, `bound_step`; the position class of the `analog` block written as the last stage, so
     that one order serves. `bound_step` returns `()`, a value, and its call has the stage of its function's declared
     result like any call.

   The stage of a compound expression is the latest stage of its parts; of a call, that of the function's result with the
   arguments' stages substituted; of a name, that of what it names; of an elaboration value, its content stage (P2.6).
   [STAGE-01; SM-18]
2. There is one **effect**: an expression *emits* when it calls `emit`, directly or through a function. No attribute
   declares it: it is the intrinsic body of the one function `emit` (exception 4). Nothing else propagates through a call.
   `<-` and `+>` are statements the grammar places (`E0404`); a placement is a call of a module, checked where it is
   written. [STAGE-02]
3. Every position states the latest stage it admits, whether it may emit and place, and the code raised otherwise. The
   table is T1; it is normative and is the only place a position is described. In `docs/spec` T1 is Appendix B.2.1, the one normative
   table of positions, which replaces B.2.1 to B.2.3; `POSITIONS` in `piperine-language` is the same table as Rust data, held
   to B.2.1 by a guard. [STAGE-03]
4. **One position, one code.** An expression that exceeds its position has the code of the position, whether it is written
   there or reached through a function, a `let` or an operand; the message names the chain. `E0122` is retired: each of
   its cases is the code of a position. The same excess in two positions has two codes ("not `const`" is `E0188` in an array
   length and `E0340` in a generation bound). A function of an `impl` on a module (§3.1.4) is a function like any, with a
   template as `self`: it reads what its call site admits, and the sentence "a function that probes is `E0122`" goes.
   [STAGE-03; SC-12, SC-13]
5. An `extern "intrinsic"` declaration carries its contract in one attribute, legal on intrinsic items only: `#[stage(S)]` on
   the item (the stage of its result; left out, the latest stage of its arguments) or on a parameter (the latest stage that
   argument admits, with the code of T1). Examples: `#[stage(solve)] fn now() -> f64;`
   `#[stage(analysis)] fn temperature() -> f64?;` `#[stage(linearized)] fn ddx<P: Probe>(e: f64, probe: P) -> f64;`
   `module at(#[stage(discrete)] t: f64) -> Event {}`; `module cross(e: f64, #[stage(param)] ttol: f64?, #[stage(param)]
   etol: f64?) -> Event {}` (D-3); `module last_accepted(x: f64) -> f64?` with `#[stage(solve)]` on its result;
   `module convolve<..>(x: f64, #[stage(analysis)] second_integral: K, #[stage(analysis)] steady: f64, #[stage(analysis)] response: R,
   #[stage(analysis)] reltol: f64?, #[stage(analysis)] abstol: f64?)` (T1 row 19);
   `fn simparam(#[stage(const)] name: str) -> f64?;`. The namespaces `std::core::{solve, analog, structure}` stop carrying
   meaning (they stay as names). There is no `#[needs]`. [STAGE-04; POS-03, D-3]
6. **A param is structural when it is read in a position that admits only `const`** (a dagger row of T1; the required class of
   P3.3). Nothing else makes one structural: the conditional class reads this classification and does not feed it, so the
   definition is not circular. This sentence replaces the list of readers of §8.1.2; every reader of that list is a `const`
   row of T1, the default of a later param included (a default is computed once, at elaboration). One reader is not of this
   kind and is kept as today (exception 11): a param that alone selects the kind of a branch (§11 rule 3). [STAGE-05; CD-65]
7. Only the `analog` block admits `linearized`, and only as written there: a body `let`, an operand, a definition, a
   reaction and the body of a `fn` admit at most `continuous` (`E0450`). By the order alone a `fn` called inside `analog`
   could hold a `ddx`; T1's `fn` row excludes it (exception 12). [STAGE-06; CD-64]

### P5. One callable, one instance

*Lands in*: Part I §3.2.2 to §3.2.16, §1.2.12, §1.4.4; Part III §8.3.6, §8.3.12, §8.4.4, §8.6.2 to §8.6.11; Part IV §14 rule 3;
Appendix C.1.1; the rows `E0140`, `E0141`, `E0181`, `E0361` (retired), `E0380`, `E0382`.

1. **One argument rule** binds every call: a function, a method written `x.f(..)` or `T::f(x, ..)`, a constructor, a core
   primitive, the connections of a placement. Arguments are positional. After them, the **optional parameters** are the
   maximal trailing run of parameters whose type implements `Omittable`; only they may be named or left out, and a named one
   may skip earlier optional ones. A left-out optional parameter is `Omittable::omitted()`, which is `None` for `T?`.
   When an argument does not unify with its parameter's type `P` and exactly one impl `P: Lift<U>` accepts it, the argument
   is passed as `Lift::lift(x)`, so `idt(x, 0.5)` passes `Some(0.5)`; an argument that unifies is passed as it is, so
   `idt(x, Some(0.5))` is legal and `None` for a `T?` parameter is `None`. A function value (`fn(..) -> R`, an `Fn` bound,
   a closure) and a constructor have no parameter names, so a named argument there is `E0140` and an omitted one `E0141`.
   (D-18) **The scope of `Lift`**, the one implicit conversion (§3.2.3's "the only implicit conversion" stays true, now said
   of `Lift`): it is consulted only at an argument of a call, a connection of a placement and a value of a param block; only
   after unification fails; in one step, never in a chain; never for a receiver, an operand of an operator or of `?`, a
   `let`, a result or a field; and never when the parameter's type is a bare type parameter (the argument binds it). Two
   impls accepting one argument are `E0181`; none, with the types differing, is `E0180`. `Default` and `From` are not
   reused for these roles: `Default` would turn a missing argument of every derived struct into a silent value, and `From`
   would make every `From` impl an implicit conversion. [CALL-01; CD-14, CD-28, CD-69, A3, D-18]
2. **Expected types flow inward.** Every expression is checked against the type its position requires when there is one: a
   literal, `None`, `[]`, `..`, a closure parameter, a generic constructor, a trait function with no `self`
   (`Default::default()`), an argument of a generic placement. Generic and const arguments are inferred from everything the
   use gives: arguments, the param block, the expected type (`W::<16>::mk(192)` types the literal as `Int<16>`). Inference
   from later uses stays for the unsuffixed integer literal and the closure parameter only; the type of `None`, `[]` or a
   float literal fixed only by a later use is `E0181`. `_` in the type of a `let`, a closure or an expression's generic
   arguments is a hole filled by this rule; in a signature it is `E0181`. [CALL-02; CD-49, CD-50, CD-52, CD-57, CD-69, CD-71]
3. **A placement is an instance.** `M(conns) { block }` creates one instance of `M` wherever it is written and elaborated
   (P3.7): as a statement, bound by a `let`, or inside an expression. It has its own path, params, streams and items. Bound by
   a `let`, its name is the `let`'s. Otherwise it is **anonymous**: it has a path component `<module>#[<k>]` the host reads
   and no name a source can write; a model that wants to reach it binds it by a `let`. Whether an implementation fuses an
   instance into its placer is not a language fact (Appendix C); it is a choice of the plan, and an instance of an operator
   keeps its path and branch currents. [CALL-03; CD-11, SM-11]
4. **An operand is a connection** and **a result is a named value.** *(A module with no result is placed and its list names carriers only, `E0324`; a module with a result is called and takes operands after its carrier ports: A4, CALL-06, CALL-07.)* The instance reads the argument expression in the
   placer, at the stage T1 gives it. Its result is a `let` of the instance: the placer may read it any number of times and
   every read is the same value. Feedback through an instance is legal when the result does not depend on the input within
   one solve or one microstep (§8.3.5, for every instance alike); otherwise `E0353`. [CALL-04; SM-10, SM-18]
5. **A template is a module with some params bound.** `X { p: v, .. }` binds params of `X`, where `X` is a module, an alias or
   a template value, and may be applied again. `X(conns) { block }` means `X { block }(conns)`: this is the definition of the
   form, and the POM keeps each as written, so a template value takes a block as an alias does (`E0361` retired). An
   **alias** is a named template that is an item of its own: it has its own generic list (arguments checked against it,
   `E0187`), takes `impl` and attributes as a module does, and stands wherever a module name may. Its block is checked where
   it is declared, under its own generics. It stores only its own bindings; the chain to its module is a derived walk. An
   alias cannot target an intrinsic module, a function, a type or a nature (`E0380`; exception 3). [CALL-05; CD-33, CD-34,
   CD-35, CD-62, F8]

---

## The tables

Three tables are data, not rules. T1 lands as Appendix B.2.1, the normative table of positions, replacing B.2.1 to B.2.3
(P4.3). `POSITIONS` in `piperine-language` is T1 as Rust data, and a guard compares the two.

### T1. Positions

"Admits" is the latest stage. A param read in a row marked with a dagger becomes structural (P4.6); in the fourth row that
is the uses of P2.4, which make structure, with every condition, index and call their selector depends on, and no read or call
of an elaboration value. The row of D-3 is the only row this draft adds to the design's table; it is row 17. [STAGE-03,
POS-01 to POS-04]

| # | Position | Admits | Emits | Places | Code when exceeded |
| --- | --- | --- | --- | --- | --- |
| 1 | initializer of a `const`; array length; bound of a range index; const generic argument; discriminant; `where` of a `fn`; argument of a `#[stage(const)]` parameter (a stream name excepted) (dagger) | `const` | no | no (`E0352`) | `E0188` (its row gains "a discriminant, the `where` of a `fn`, an argument of a parameter declared `const`"); a false `fn` `where` is `E0127` |
| 2 | integer or float width (dagger) | `const` | no | no | `E0103` |
| 3 | range or condition of a `for`/`if` at the statement level of a module body or of a `digital` block (generation) (dagger) | `const` | no | no | `E0340` |
| 4 | the template at the head of a placement; a condition, index or call that chooses structure (P2.4): a connection, the target of a contribution or a definition, an event head (dagger) | `const` | no | no | `E0362` (template), `E0188` (an index that does not fold), `E0133` (a condition or a call) |
| 5 | stream name of `emit` | `const` | n/a | no | `E0602`; not identifiers joined by `.`: `E0607` |
| 6 | argument of `include_str` | `const` | no | no | `E0611` (reworded: "not a `str` known at elaboration") |
| 7 | default of a param (dagger) | `const` | no | no (`E0352`) | `E0321`; `E0323` when the excess is an `analysis`-stage read |
| 8 | bound param value (a placement's block, an alias's block, a template) | `param` | no | no (`E0352`) | `E0321`; `E0323` likewise |
| 9 | `where` of a param (this param and earlier ones); `where` of a module (const generics and params) | `param` | no | no | `E0318`; module: `E0304`, and `E0802` when a host `set` makes it false |
| 10 | initial value `= expr` of a signal, a port, a bundle field, a node | `param` | no | no | `E0210`; `E0323` for an `analysis`-stage read |
| 11 | `where` of a signal (the committed value, and what a param `where` reads) | `param` | no | no | `E0318`; false at a commit `E0231` (run); a false initial value `E0231` at elaboration |
| 12 | definition, anonymous definition, the delay of its `after` | `discrete` | no | yes | `E0336` |
| 13 | argument of an `in` port | `discrete` | no | yes | `E0316` |
| 14 | argument of `at` | `discrete` | no | yes | `E0442` |
| 15 | `td` of `delay` when `max` is left out (exception 8) | `analysis` | no | yes | `E0452` |
| 16 | selector of a contribution to a branch that has a potential contribution (§11 rule 3) | `solve` | no | n/a | `E0414`. When every selector of the branch is at most `param`, those params are structural (exception 11) and two kinds enabled together are `E0415`; else `E0418` in the run |
| 17 | `ttol` and `etol` of `cross` (`#[stage(param)]` on both parameters of the intrinsic module; **D-3**) | `param` | no | no | `E0444`; a value that is not finite and positive, known at elaboration, is `E0510` there, at the run otherwise |
| 18 | trip count of a loop whose body places or contributes (P2.5) (dagger) | `const` | no | n/a | `E0351` (places), `E0416` (contributes) |
| 19 | `second_integral`, `steady`, `response`, `reltol`, `abstol` of `convolve` | `analysis` | no | no | `E0458` |
| 20 | body `let`; operand of a module with a result; result expression; event head of `on`; the other inputs of the core modules, the input of `last_accepted` included (its result is `solve`, so it has no direct dependence on its input, §8.3.5) | `continuous` | no | yes | `E0450` (reworded: "an expression of stage `linearized` outside `analog`, written there or reached through a function") |
| 21 | connection of a carrier or node port | a reference (identity only) | no | no | `E0133`; an expression at an `out` port `E0314`, at a carrier port that is no `in` port `E0315` |
| 22 | reaction body: guard, statements, the value and the `after` of a commit, the field values of an `emit` | `continuous` | yes | no (`E0350`, an event source included) | `E0450` |
| 23 | `analog` block: statements, the right side of `+>`, the field values of an `emit` | `linearized` | yes, a trace: never `sim`, `checks` (`E0603`) | yes | none |
| 24 | body of a `fn`, a method, a closure | what the call site admits, at most `continuous` | if the call site does | no (`E0350`) | `E0450` for `linearized`; otherwise, at the call, the code of the caller's position |

`emit` where the position does not emit is `E0601` (reworded: "written, or reached through a function, outside a reaction and
`analog`"). `<-` and `+>` in a block of the wrong kind are `E0404`, in a `fn` `E0121`.

**The D-3 row and what it changes in the texts** (the decision is in `d3-cross-tolerances.md`, which assigns `E0444`, settles
toward the code and removes the Part V Resolution).

- Part IV: §13 gains rule 21 stating row 17: "the `ttol` and `etol` of `cross` are `param` values". The errors table gains
  `E0444` ("the `ttol` or `etol` of `cross` reads a value later than `param`: a carrier, a probe or an `analysis`-stage read
  (§13 rule 21)", phase elaboration). §14.9's Arguments cell says "`ttol` and `etol` are `param` values". The code is in the
  event band of Part IV beside `E0442`, the same kind of rule: an event argument read at the wrong stage. `E0323` is not used,
  because it is the code of an `analysis`-stage read in a declaration; a `cross` tolerance is an argument of a module, which
  no other row covers.
- Part V: the Resolution of §17 about "a tolerance the discrete side has not written yet" is removed (a tolerance is a `param`,
  so it has no carrier initial value); the `E0510` row keeps its text and its phase `run` for a param the host set to a bad
  value.
- The refusal `AnalogForm::ThatIsNotConstantOrParam` is replaced by `E0444` (T228). [POS-03; D-3]

### T2. Ownership: who drives, and what `= expr` means

The last column is stated per drive. It is the target table of §8.2.10 and the initial-value rules of §8.1.7, §5.2 and §7, made
one table. [OWN-01, OWN-02; CD-7, CD-32, CD-58, CD-87, CD-126, SC-2, SC-10, D-11]

| Declared thing | Who drives it | `= expr` on its declaration | With no `= expr` |
| --- | --- | --- | --- |
| param | the last of: its default, an alias's block, the placement's block, the host (§21 rule 11) | the value when nothing else binds it | required (`E0319`); a param whose type implements `Omittable` is `Omittable::omitted()`, `None` for `T?` and `Option<T>` (§8.1.17) |
| signal; `out` port; field of a bundle with `out` | the declaring module, by definitions or by commits, never both (`E0221`); a carrier handed to an `out` port is the instance's | the first commit of that drive | the drive starts at the `Default` of the driven type, else `E0187` (§5.2.12); a carrier an undelayed definition drives needs none: its first evaluation is its first value (§3.3.4) |
| resolved carrier or port (the nature has `Resolve`, decided per instantiation) | one drive from each module that can name it | the first commit of the declarer's drive | each drive starts at the `Default` of its driven type, else `E0187`; a module that holds no drive gives none and needs none (§5.2.3) |
| `in` port | the placer | the value when no instance connects it, which is the top; a connection gives the value and the `= value` is discarded, with the warning `W0301` | at the top: `= value`, else the host's value, else `Default`, else `E0187` (§23.1 rule 9) |
| node declared in a body | contributions of every module that can name it | the initial guess of the solve and the initial condition of the transient; one that a potential loop contradicts is `E0503` | none |
| port of a continuous nature; operand | the placer's node; an argument | `E0311` | n/a |
| bundle port | by its fields | `E0264` | n/a |

A definition or a commit to what the module does not drive is `E0222`. An initial value given by a module that does not hold the
drive, or twice, is `E0223`; on levels a definition without `after` drives, `E0338`. Direction is the statement of who drives a
one-driver port, so a port of any other kind takes none (`E0310`). An initial value, a definition, a commit and a connection of an
array of carriers are those of each element. A false initial value of a signal is `E0231` at elaboration; after a host `set` of a
param it reads, the first commit of the analysis is checked like any commit (D-8; CHK-01 AC 3).

### T3. Closed tables kept as they are

The attributes (A.4, `E0904`, with the derivable set, which gains `TableRow`). The quantity keys of a nature (`access`, `units`,
`abstol`) left with A4: a quantity is a type and its `UNITS` and `ABSTOL` are associated constants of an `impl` (§4 rule 5). [SC-14;
CD-103; NAME-16]

---

## The twelve exceptions (A4: the list keeps its numbers; row 10 is deleted)

Everything the amended spec states that is not a consequence of P1 to P5 or a row of T1 to T3. Four stand only because a decision
was kept (1, 3, 12, 13; 10 was the fifth and A4 deleted it); the user kept the five on 2026-12-11. Each is stated in the section named in the last column, and
that section says "exception" in its text (EXC-01 AC 1). The spec states no rule of its own for `||`, `&&`, `?`, `Option` or an
event position (EXC-01 AC 2): each is the call of a `std` trait (P1.16 to P1.18, P5.1) or a type rule.

| # | Exception | Why no principle absorbs it | Stated in |
| --- | --- | --- | --- |
| 1 | An `H?` of a reference has no expression, so a carrier port is never optional (CD-102) | P2 alone would accept `None` and `Some(n)` | §3.2.8 (the optional parameters) |
| 2 | Discrete natures connect by identity, continuous natures by the identity of their quantity types (A4) | Two notions of "same nature"; a definition of the carriers | §4 rule 13 |
| 3 | An alias cannot target an intrinsic module, a function, a type or a nature (`E0380`; CD-33) | P5.5 alone would allow `alias A = ddt {}` | §8.6.2 |
| 4 | The `std` privilege: `extern "intrinsic"` and `#[stage]` in `std` alone; intrinsic traits take impls in `std` alone; no crate is named `std`; arrays and tuples count as `std`'s for inherent impls; one link table to engine bodies, of which one fact is semantic (the body of `emit` is what "emits") | Something must say where the engine's items are declared | §3 rule 10 and §3.7.7 |
| 5 | The named variadic `..name: F` with `F: RecordFields` | The one signature form of `emit` | §3.2.11 to §3.2.15 |
| 6 | Four traits whose impls are not MSL text: `Fn`, `RecordFields`, `Probe`, and `Nature` from a `nature` declaration (A4: `Discrete<V>`, `Potential<Q>`, `Flow<Q>` are impls written in `std` or by the model, and `Continuous` and `Conservative` follow by blanket impls). Also `Changes<V>` for a param name and a field or element of a carrier, `As<uN>` for an enum without fields, and `RecordValue` for a struct or enum with no `#[derive]`. The `Probe` impl carries one fact: a probe call against a `Probe` bound is the reference to its branch | No MSL text can write them | §3.7.7 |
| 7 | What `std::core` cannot say about its own integers: the prelude answers a family of names (`uN`, `iN`, `fN`), and the header of `UInt` names itself | A declaration cannot quantify over names | §1.1 Resolution and §3.4.8 |
| 8 | `delay` without `max` needs a `td` constant during an analysis (`E0452`) | The bound on one argument depends on whether another is given | §14.6.2 |
| 9 | `inflow()` needs a port (`E0243`) | The one condition of a carrier method its trait bound cannot state | §6 rule 5 |
| 10 | *(Deleted by A4, 2026-12-11: CD-2 is reversed. A generic over a nature is checked once, in its definition, by the bounds `Continuous`, `Conservative`, `Potential<Q>`, `Flow<Q>`, `Discrete<V>`; §4 rule 11.)* | | |
| 11 | A param that alone selects the kind of a branch is structural (§11 rule 3) | No `const` position reads it; kept as today | §8.1.2 |
| 12 | `ddx`, `ac_stim`, `bound_step` are written in the `analog` block (CD-64) | The stage order alone would let a `fn` called there hold them. The user, on open question 27: "ddx é operador analógico" | §14.2.1 and T1 row 24 |
| 13 | `gnd` is a contextual keyword that no item and no binding can take (SC-9) | The one name reserved in one name space only | §6 rule 1 and Appendix A |

**What left the list on 2026-12-11** (the lens "a type plus a `std` trait", the user's rule "tudo seja types nessa linguagem … types e
capabilities é a abstração correta"): the event forms (`E0440`, now P1.16, A1) and the `Option` sugar (now P1.17, P1.18, P5.1, A2 and A3).
Of the twelve that stay, none became a type plus a trait: 2 is a definition of type equality; 5 is a binding rule no signature states; 7
is a family of names; 8 and 11 are stage facts; 9 is a port, which has one type by design; 3, 12 and 13 were declined as trait forms by
the user. Exception 10 was deleted on 2026-12-11 (A4): bounds on `Continuous` and `Conservative` state what it said.

## Grammar kept as grammar (11)

Each is stated in Appendix A or B or in the section of its form, not as a rule of P1 to P5. [EX-S, SC-19, SC-20]

1. `analog` and `digital` are contextual before `for` or `<` (EX-S-7; A.1).
2. `path(..)` and `path { .. }` are classified by what the path resolves to (EX-S-8, EX-C-11; B.2).
3. `nature`, `module`, `alias` and behavior blocks stand at namespace scope (EX-S-56; B.1).
4. A behavior block repeats its module's generics (EX-S-69; §10).
5. `after` is written only on a definition or a commit (EX-S-74; §13).
6. The place of a definition or commit takes no parentheses (EX-S-75; §12).
7. The left side of `+>` is a probe call (EX-S-80; §11).
8. The Rust forms of B.3.6 each have their own message (EX-S-95; B.3.6).
9. The attribute table is closed (T3; EX-S-96, EX-C-12, EX-C-13). The quantity keys were closed too until A4 removed them.
10. The path keywords (EX-C-9; A.1).
11. The type form `T?` is `Option<T>` in every type position, and `x as T?` is read as `(x as T)?` (P1.18; NAME-13 AC 3, AC 4; B.3).

## Definitions kept as definitions (14)

1. A dependency's name is looked up against an item (EX-S-4; §3.5).
2. A module, a unit struct and an alias occupy both name tables (EX-S-5; §3.4).
3. An identifier pattern that resolves to a constant or a variant is a path (EX-S-6; §1.6).
4. An SI-suffixed literal is `f64` (EX-S-13; A.3).
5. An assignment evaluates its right side first (EX-S-26; §1.7).
6. A range index is no place (EX-S-27; §1.5.12).
7. What a place is (EX-S-28; §1.5.12).
8. A closure does not call itself (EX-S-30; §1.4.6).
9. At `(0, 0)` the first commit is a change but `rise()` and `fall()` do not fire (EX-S-55; §5.3).
10. The top takes no operand: a module with a result named as the top is `E0811`, and a device has none (`E0324`; EX-S-59; §23.1).
11. The values of `freq()`, `gmin()` and `source_scale()` in a reaction (EX-S-90; §14.4).
12. The bare name `settle` (EX-S-93; §14.9).
13. The leaf rule of `ddx` (EX-S-87; §14.2.3, restated by P3.9).
14. `x as T` with `x: T` is `x`, with `W0101` (P1.15; CD-80).

"`?` needs a function that returns an `Option`" (EX-S-29) left this list: it is the absence of a `Try` impl (`E0180`, P1.17).

---

## The code map

Changes to the error and warning tables of the spec. [CODE-01; GAPS "codes"]

| Code | Change |
| --- | --- |
| `E0122` | retired. Its cases: a definition `E0336`; a const position `E0188`; a param default or bound value `E0321`/`E0323`; `linearized` outside `analog` `E0450`; an emitting call `E0601`; a placement `E0350` (P4.4) |
| `E0131` | retired: the four names are free in any `impl`; on a nature an inherent function hides the carrier method (P1.9) |
| `E0132`, `E0134` | retired: an `impl` on a nature or a bundle is an `impl` like any |
| `E0361` | retired: a template value takes a block (P5.5) |
| `E0440` | retired (A1): `!` on an `Event` and `bool && Event` outside a guard and a reaction body have no impl, `E0180` (P1.16) |
| `E0443` | retired: in `analog` the placement is legal; in a reaction body it is `E0350` (P2.7) |
| `E0610` | retired; `E0611` reworded ("not a `str` known at elaboration") |
| `E0201` | reworded (A4): a nature that implements both `Discrete<V>` and `Potential<Q>`, neither, two of one, or `Flow` without `Potential` |
| `E0204` | reworded (A4): an `ABSTOL` that is not positive, or a `UNITS` that is not a `str` |
| `E0205`, `E0206` | retired (A4): a probe name is a declared function, and a probe on a nature without the capability is an unsatisfied bound, `E0187` |
| `E0125` | gains `trait` among what `extern "intrinsic"` marks, and `#[stage]` outside `std` |
| `E0126` | narrowed: a recursion whose body makes structure and whose depth is not `const` (P3.8) |
| `E0133` | row rewritten: structure chosen by a value later than `const` (P2.4) |
| `E0162` | gains "a function declared by two inherent `impl`s whose headers overlap" (P1.9) |
| `E0171` | loses "a root file stem that rule 4 forbids" (H18, §3.6.4 amended: the crate is named `<stem>_`; D-13) |
| `E0185` | narrowed (A2): loses "`?` in a function or closure whose result type is not an `Option`", which is `E0180`; `?` outside a function and a closure stays, as `return` there (P1.17) |
| `E0188` | loses the `const fn` clause and the node that is only probed; gains "a discriminant, the `where` of a `fn`, an argument of a parameter declared `const`"; keeps the constant that depends on itself |
| `E0210` | loses the `analysis`-stage read to `E0323` |
| `E0304` | reworded: "a `bool` expression over const generics and params" |
| `E0318` | gains the `where` of a signal |
| `E0380` | reworded: the target is not a module with a body, an `extern` module or an alias |
| `E0382` | narrowed: an alias in a type position other than the head of an `impl` |
| `E0441` | narrowed: an `Event` read as a `bool` outside a guard or a reaction body; an `Event` carried, or committed where the type is not `bool` |
| `E0450`, `E0601` | reworded: one condition each, written or reached through a function |
| `E0457` | kept, its set changed: any item and any binding of a value named `gnd`; `Nature` and `str` leave the row |
| `E0112`, `E0606` | rows unchanged; `()` leaves both (P1.12) |
| `E0341` | defined as the instance-depth limit of C.2 |
| `E0458` | gains the `reltol` and `abstol` of `convolve` (T1 row 19): today's §14.14.2 states the rule with no code |
| `E0510` | text and phase `run` kept; a value that is not finite and positive, known at elaboration, is `E0510` there (T1 row 17; D-3) |
| `E0182`, `E0183`, `E0187`, `E0211`, `E0224`, `E0230`, `E0243`, `E0314`, `E0351`, `E0352`, `E0414`, `E0416`, `E0452` | used as written (the model corrected earlier rounds that named the wrong code) |
| `E0803` | gains a `set` of a param of an elaboration-value type, at any time (D-15; §23.1 rule 7); reaching it from a run-time `set` of a structural param stays L61, outside |
| new `E0106` | a required evaluation passes the step limit of C.2, or one function passes the specialisation limit (P3.8) |
| new `E0164` | two candidates of one rank for a method call (closes G.67; P1.9) |
| new `E0189` | a trait used as a type |
| new `E0324` | a parameter of a value type in the port list of a module with no result (A4; CALL-06) |
| new `E0231` | the `where` of a signal is false at a commit (run) or for its initial value (elaboration) |
| new `E0444` | the `ttol` or `etol` of `cross` reads a value later than `param` (T1 row 17; D-3) |
| new `E0459` | the first argument of `ddx` depends on the probe through a call of a function pointer (P3.9) |
| new `E0607` | a stream name that is not identifiers joined by `.` |
| new `W0101`, `W0501` | `x as T` with `x: T`; a non-finite value of a `cross` expression |
| new `W0301` | a connected `in` port discards its `= value` (T2) |

The eleven new codes (`E0324`, added by A4, is the eleventh) are free in `docs/spec/`, `docs/abi/`, `crates/`, `GAPS.md`, the Book and `STATE.md`; `E0444` was checked free at
the head by `d3-cross-tolerances.md` (`E0445` to `E0449` stay free). `last_accepted` adds no code: it uses `E0450` and `E0350` like every
core module (SM-18).
