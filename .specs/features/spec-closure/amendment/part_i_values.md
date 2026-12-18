# Amendment draft: Part I (values)

**Status**: draft of phase 0b (T5), read by the review of T21 against the design. Nothing here is in `docs/spec/` yet.
**Target**: `docs/spec/part_i_values.md`. Each entry below is the text of the section as it will read; "replaces" names the
sentence that goes. A section the entry does not mention keeps its text.
**How to read a citation.** The tag at the end of a statement names the requirement (`NAME-01`, `CALL-01`, ...) or the decision
(`CD-n`, `SC-n`, `Dn`, `A1` to `A3`) the sentence states, as in `principles.md` (T4), whose principles `P1` to `P5`, tables `T1` to
`T3` and exception numbers are cited here without repeating them. A sentence with no tag restates the one before it. The phase that
moves each entry into `docs/spec/` is the one of the design's "Spec amendment plan" (4, 5, 6, 7, 8 or, for the text-only entries,
0). `Option` types are written `T?` in examples (T4).

---

## §1 Value types

**§1 rule 11** (adds a sentence) An explicit panic is the call of `panic`, an `extern "intrinsic"` function of `std::core`
(`fn panic<T>(msg: str) -> T`, Part VII §22.8.1): the one declaration of the panic of this rule, which a `std` method (`unwrap` of
H.4) or a model calls. Its result type is any `T`, taken from the expected type (P5.2), because it never returns. [NAME-13; T21
ruling R-1]

**Errors** (row, new) `E0106`: a required evaluation passes the step limit of Appendix C.2, or one function passes its
specialisation limit (P3.8) | elaboration. [EVAL-07, CODE-01]

## §1.1 Scalar types

**§1.1.5** (replaces the second and third sentences) A scalar type has the associated constants and the methods its `impl`s in
`std` declare ([§1.1.9](#11-scalar-types), Appendix H). The largest value of a type is `u8::MAX`; positive infinity is the
prelude constant `inf`. [NAME-09; CD-81]

**§1.1.9** (new) The associated constants of the integer types are `MIN`, `MAX` and `BITS`; those of the float types are `EPSILON`,
`MIN_POSITIVE`, `MAX`, `MIN`, `INFINITY`, `NEG_INFINITY` and `NAN`. Each is declared in the `impl` of the type in `std`. [NAME-09]

**Resolution** (replaces the first sentence of the Resolution after §1.1.8) `u8::MAX` and `f64::EPSILON` resolve: `u8` is a name
the prelude answers for `UInt<8>` (a family of names `uN`, `iN`, `fN`, `usize` and `isize`, exception 7; P1.3), and `MAX` is an
associated constant of that type's `impl` ([§3.9](#39-constants)). A path `T::NAME` where `T` has no such constant is `E0161`.
The second sentence stays. [NAME-02, NAME-09; CD-27, CD-81]

## §1.2 Composite types

**§1.2.3** (replaces the second sentence) `N` is a const expression of an integer type, known and not negative, over literals,
constants, const generics and the operators of [§1.5](#15-expressions): `[f64; N * (N + 1) / 2]` is a type. The length is part of
the type. Two lengths are the same type when they evaluate equal at an instantiation; inside a generic definition, where they have no
value, they are the same when they are the same expression token for token (`N + N` and `2 * N` are not). A length that depends on
itself, or on the type it is part of, is `E0188` and the message names the chain. [EVAL-04, EVAL-02; CD-26, CD-48, SM-06]

**§1.2.4** (replaces the second sentence) In `[x; N]`, `N` is a const expression (§1.2.3). [EVAL-04]

**§1.2.8** (replaces) `Option<T>` is an ordinary enum of `std` (`std/option.msl`), `enum Option<T> { None, Some(T) }` with
`#[derive(..)]`, and `T?` is the type syntax for it in every type position ([§1.2.15](#12-composite-types)). `Option`, `Some` and
`None` are prelude names, shadowed like any other (§3.4.8). `?` ([§1.5.15](#15-expressions)), an optional parameter left out
(§3.2.2) and the `Lift` of an argument (§3.2.3) are the functions of the `std` traits `Try`, `Omittable` and `Lift` that `Option`
implements, written in MSL; no rule of the language names `Option`. A model's own `Option` is another enum. [NAME-13; A3, CD-92]

**§1.2.9** (replaces) `str` is the type of a string: a sequence of Unicode scalar values. It is an intrinsic struct of `std::core`
(§3 rule 10), a value type with no `Repr`, and so an **elaboration value** ([§1](#1-value-types), P2.1): its leaves are the string
literals of the source, its content stage is `const`, and what travels at run time is the selector, never the characters (P2.9).
Its length is fixed at elaboration and is not part of the type. Two strings are compared with `==` and `!=`, which compare their
scalar values in order, and ordered with `<` and `>`, lexicographically by code point (§1.5.23). There is no lifetime in the
language. [ELAB-01, ELAB-08; CD-61, CD-134]

**§1.2.10** (adds) A function pointer is a run-time value: a selector with no environment. A function item and a closure that
captures nothing coerce to it; a closure that captures does not (`E0180`). It has no `==` (`E0180`). [ELAB-10; L84, L85, CD-81]

**§1.2.12** (replaces) `_` in a type asks for the type to be inferred by the rule of [§1.4.4](#14-typing-inference-and-conversion):
from the arguments, the param block and the expected type of the position. It is allowed in the annotation of a `let` or of a
closure parameter and in the generic arguments of an expression; `_` in the signature of an item is `E0181`. [CALL-02; CD-49, CD-50]

**§1.2.15** (new) `T?` is type syntax for `Option<T>`: the type of a `let`, a field, a result, a parameter, a param, a generic
argument and an `analog` `let` may be written `T?`. The two spellings are one type; the POM keeps the one written. `x as T?` is
`(x as T)?` ([§1.5.7](#15-expressions)). [NAME-13; A3]

> **Resolution** (replaces the last sentence) [§3.2.3](#32-parameters-and-calls) stays the only implicit conversion
> ([G.71](appendix_g_scope.md)), now said of `Lift` (P5.1; D-18). [CALL-01]

## §1.3 Structs and enums

**§1.3.7** (replaces) A variant may carry a discriminant, `Add = 0b00`, when no variant of the enum has a field. The discriminant is
a const expression of an integer type, a position of T1 row 1: a value later than `const` there is `E0188`. A variant without one
has the discriminant of the variant before it plus one, and the first has 0. Two variants **MUST NOT** have the same discriminant
(`E0111`, [§2](#2-repr)). An enum without fields implements `As<uN>` and `As<iN>` by its declaration, and `Op::Sub as u8` is that
discriminant ([§1.4.5](#14-typing-inference-and-conversion)). [POS-01, NAME-10; CD-80, CD-81]

**§1.3.10** (replaces) The operators `==`, `!=`, `<`, `<=`, `>` and `>=` apply to a struct or an enum only when it implements
`PartialEq` or `PartialOrd`: derived, or written by an `impl` of the trait ([§1.5.5](#15-expressions), Appendix H.8). A written
`impl` orders what its functions say; nothing else orders a type. [NAME-07, NAME-08; SC-26, CD-16]

## §1.4 Typing, inference and conversion

**§1.4.4** (replaces) Inference is local to one body: a function body, the initializer of a `const`, or one expression of a module
body. **Expected types flow inward**: every expression is checked against the type its position requires when there is one, so a
literal, `None`, `[]`, `..`, a closure parameter, a generic constructor, a trait function with no `self` (`Default::default()`)
and the argument of a generic placement take their type from the position. Generic and const arguments are inferred from
everything the use gives: the arguments, the param block, the expected type (`W::<16>::mk(192)` types the literal `192` as
`Int<16>`). A `let` without a type takes the type of its initializer. Inference from later uses of the binding stays for the
unsuffixed integer literal and the closure parameter only; the type of `None`, `[]` or a float literal that only a later use fixes
is `E0181`, as is any type the body leaves unfixed after the defaults of rule 2. [CALL-02; CD-49, CD-50, CD-52, CD-57, CD-69,
CD-71, D-5]

**§1.4.5** (replaces the first sentence and the last row) `expr as T` is the function `As<T>::cast` of an intrinsic trait of
`std::core`, `trait As<T> { fn cast(self) -> T; }`, whose impls are written in `std`, one per row of the table below, each with an
intrinsic body that is the row's text. A model writes no impl of `As`. `x as T` with no impl is `E0182`. The last row, a type to
the same type, is a definition, not an impl: `x as T` with `x: T` is `x`, with the warning `W0101`. The table stays as the
description of the impls. [NAME-10; CD-80]

**§1.4.7** (replaces from "A `let` bound to a node" to the end of the rule) A `let` bound to a node names that node. A **reference**
(a carrier, a node, a port, a bundle, an element or field of one, a param name) is an elaboration value (P2.1) and not a copy: it
is read at the positions of P2.8, called and projected by P2.3, and what a position of structure asks of it is a single leaf
(P2.4; T1 row 4, `E0133`). An `if`, a `match` or a block whose result is a node is therefore legal wherever its leaf is: chosen at
elaboration when the selector is `const`, a run-time selector otherwise, and `E0133` where structure is made from more than one
leaf. [ELAB-03, ELAB-07; CD-61, CD-76]

> The approval note of 2026-11-24 on this rule stays under it, as written: it approves a node chosen at elaboration, which the rule
> above keeps and P2.4 generalises.

**§1.4.8** (adds) Const arguments and array lengths are compared by value at an instantiation and token for token inside a generic
definition (§1.2.3). [EVAL-04]

**Warnings** (row, new) `W0101`: `x as T` with `x` of type `T`; the result is `x` (§1.4.5, the last row of its table) | elaboration.
[DIAG-03, NAME-10; CD-80]

**Errors** (rows) `E0182`: an `as` with no `As` impl for the pair, that is no row of §1.4.5. `E0181`: ... or `_` in the signature of
an item (§1.2.12), or `None`, `[]` or a float literal fixed only by a later use (§1.4.4). [NAME-10, CALL-02]

## §1.5 Expressions

**§1.5.1 to §1.5.5** (replace) **Operators are the functions of the traits of `std::traits`** (P1.10). `a + b` is `Add::add(a, b)`,
and likewise `Sub`, `Mul`, `Div`, `Rem` and `Neg` for `-a`; `a == b` and `a != b` are the `PartialEq` functions; `a < b`, `a <= b`,
`a > b` and `a >= b` are the `PartialOrd` functions `lt`, `le`, `gt`, `ge`; `&`, `|`, `^`, `<<`, `>>` and `!` are the functions of
their traits as H.10 declares them. Each of `Add`, `Sub`, `Mul`, `Div`, `Rem` has the form `<Rhs = Self, Out = Self>`; `Neg` has
no `Rhs`. An operator is typed as the path form `Add::add(a, b)`, never as the dot form `a.add(b)`: the path form chooses the
nature's impl first and the value's after (§3.7.8), so an operand that is a carrier reads (P2.8) and a user nature with
`impl Add for MyNature` is added as that impl says. `Out` is inferred like any generic argument; two impls with the same `Rhs`
are `E0187` (H.10 rule 2), and two with different `Rhs` that both take the operands make the operator `E0181`. An operator applied to operands with no impl is `E0180`, naming the missing impl and,
in a generic body, the missing bound. [NAME-07; CD-15, CD-18, SC-26, S9, D-6, D-10]

The impls of the number types are written in `std` with intrinsic bodies: `Add`, `Sub`, `Mul`, `Div` and `Neg` for the integers and
the floats, `Rem` for the integers and for the four float widths, the bitwise and shift traits for the integers, the bitwise traits
for `bool`, and `PartialEq` and `PartialOrd` for `str`, lexicographic by code point. What a type lacks it lacks by having no impl:
floats have no `Eq`, `Ord`, `Hash`; `bool` has no `PartialOrd`; `bool`, the integers, the floats and `str` have no `Default`.
[NAME-07; CD-15, CD-16, SM-16]

- **§1.5.1** `+`, `-`, `*`, `/`, `%` take two operands of one integer type or of one float type and yield that type: the impls
  of `std`.
- **§1.5.2** Prefix `-` is `Neg::neg` and takes an integer or a float; prefix `!` takes a `bool` or an integer and yields its type.
- **§1.5.3** `&`, `|`, `^` take two operands of one integer type, or two `bool`. Both operands are always evaluated.
- **§1.5.4** `<<` and `>>` take an integer on the left and an integer of any integer type on the right and yield the left type.
- **§1.5.5** `==` and `!=` take two operands of one type that implements `PartialEq`; `<`, `<=`, `>`, `>=` two operands of one
  type that implements `PartialOrd`. The scalar types except `bool` for ordering, `()`, strings, and every tuple, array, struct
  and enum whose parts implement the trait (P1.12) are comparable. A comparison does not chain. [NAME-07, NAME-08]

**§1.5.6** (replaces) `&&` and `||` are the functions of `LogicalAnd` and `LogicalOr`, whose right operand is a closure
(P1.16): `a || b` is `LogicalOr::logical_or(a, || b)`. The `bool` impls are written in MSL (`if self { true } else { rhs() }`), so
the short-circuit of [§1.5.24](#15-expressions) is the body of the impl and no rule of evaluation. `impl LogicalOr for Event` and
`impl LogicalAnd<bool> for Event` have intrinsic bodies ([§13](part_iv_behavior.md#13-events) rules 1 and 2). A model may implement
both traits for its own types. [NAME-11; A1, D-16]

**§1.5.10** (replaces the second to the last sentences) A method `e.f(args)` is looked up by the one rule of
[§3.7.8](#37-traits), on the type of `e`; a name none of its candidates has does not resolve (`E0161`). [NAME-06; CD-30, CD-47]

**§1.5.11** (replaces the last sentence) A range is a value of the type `Range<T>`, an `extern "intrinsic"` struct of `std` with no
`Repr`, so it is an elaboration value (P2.1) wherever it stands, a `let` included. It implements `IntoIterator<T>`, and over an integer
type with both bounds its inherent `impl` in `std` declares the methods of `Iterator<T>` (H.6), each written in MSL as
`self.into_iter().f(..)`: `(0..n).map(f)` is found by the ordinary lookup (§3.7.8), with no rule of its own. [ELAB-01, NAME-09; P1.14;
T21 ruling]

**§1.5.12** (replaces the middle) An assignment `place = value` has the type `()`. A **place** is a local, a field of a place, or an
element of a place, **an element of a local array included** (`out[k] = x;` with `out` a local array is an assignment of one element:
it does not change the other elements and is legal in a `fn`). A **local** is a name bound by a `let`, or by the pattern of a
`match` arm, of an `if let`, of a `while let` or of a `for`. A carrier, a param, a `const`, a body `let` of a module, a parameter of
a function or of a closure, `self` included, and a name a closure captures are not places. A range index is no place. [P3.6; SM-12]

**§1.5.15** (replaces) `e?` is `match Try::branch(e) { ControlFlow::Continue(v) => v, ControlFlow::Break(r) => return r }`, the
function of the trait `Try<T, R>`, where `R` is the result type of the enclosing function or closure taken from the expected type of
the position (P5.2). `Option` implements `Try` in MSL (`impl<T, U> Try<T, Option<U>> for Option<T>`), so `e?` takes an `Option<T>`
inside a function or a closure that returns an `Option`, and yields the `T` of a `Some`. A result type with no `impl` is `E0180`,
naming the missing impl; `?` outside a function and a closure is `E0185`, as `return` there. A model may implement `Try` for its
own types. [NAME-12; A2, D-17]

**§1.5.23** (replaces the third sentence) Tuples and arrays compare field by field in order, and order lexicographically; `()` is
equal to itself; `Option<T>` is ordered when `T` is, `None` less than every `Some`, two `Some` by their payloads, and `Option<bool>`
is not ordered because `bool` is not. Strings order by their scalar values. [NAME-08; CD-16]

**§1.5.24** (replaces) The short-circuit of `&&` and `||` is the body of the `bool` impl of their trait (§1.5.6): the right operand is
a closure called only when the left operand decides nothing. [NAME-11]

**§1.5.26** (replaces) `e?` evaluates `Try::branch(e)`. On `Continue(v)` its value is `v`; on `Break(r)` the enclosing function or
closure returns `r` at once. [NAME-12]

**§1.5.27** (replaces) The operators of every type are the functions of its operator-trait `impl`s ([Appendix H.10]
(appendix_h_library.md#h10-operator-traits)); the number types' are written in `std` (§1.5.1 to §1.5.5). [NAME-07]

## §1.8 Control flow

**§1.8.14** (replaces) Exactly one branch of an `if` and one arm of a `match` runs ([§3.3.8](#33-uncertainty-and-absence)), and
`e?` is the `match` of §1.5.15, so one of its two arms runs. [NAME-12]

## §3 Functions

**The class table** (replaces) A function has no declared class; what it may do is **inferred** from its body, and what a call site
admits is **T1** ([B.2.1](appendix_b_grammar.md#b21-positions), the one place a position is described). The stage of a function's result is the
latest stage of what the call reads (P4.1); a call is checked at the position it stands in, by the code of that position (P4.4).

| The body … | Its stage | Callable where T1 admits |
| --- | --- | --- |
| uses values and `const` items | `const` | every position |
| reads a `param` | `param` | `param` positions and later |
| reads `temperature()`, `simparam(..)`, `analysis(..)`, `multiplicity()` | `analysis` | `analysis` positions and later |
| reads a discrete carrier, `prev()`, `others()` | `discrete` | `discrete` positions and later |
| reads `now()`, `freq()`, `gmin()`, `source_scale()`, `is_static()`, `last_accepted(..)` | `solve` | `solve` positions and later |
| probes (`v(a)`, `i(a, b)`), `inflow()`, calls `ddt`, `delay`, `limit`, `noise`, `convolve` | `continuous` | `continuous` positions and later |
| returns `Event` ([§13](part_iv_behavior.md#13-events)) | the content stage of its event (P2.6) | where an event stands; as `bool` in a guard or a reaction body (P2.8) |
| calls `emit` | adds the effect *emits* (P4.2) | a reaction body and `analog` (`E0601` elsewhere) |

[STAGE-01, STAGE-02, STAGE-03; SM-18, CD-37]

**§3 rule 0** (replaces) The "Callable in" of the table is T1. A call whose stage exceeds its position has the code of that
position, whether it is written there or reached through a function, a `let` or a value input, and the message names the chain
(P4.4): a solve-reading function in a definition is `E0336`; in a param default, a bound param value or an array length it is
`E0321`/`E0323` or `E0188`. `E0122` is retired. [STAGE-03; CD-20, CD-21, SC-12, SC-13]

**§3 rule 6** (replaces) A function body contains no `signal`, no definition, no `<-`, no `+>` and no `on`; a closure inside a function
follows the same rule. `ddx`, `ac_stim` and `bound_step` are written in the `analog` block only (exception 12; §14.2.1): the stage
`linearized` is admitted only there, and in a function body such a form is `E0450`. A body form excluded by this rule is `E0121`,
never `E0404`. The placement matrix is T1. [STAGE-06; CD-64]

**§3 rule 7** (replaces) A parameter of a nature or bundle type is a **reference** (P2.1), bound at elaboration to the carrier or
bundle it names. A function reads a carrier only through such a parameter; it reads its value (P2.8), probes it, passes it, projects
it and calls carrier methods on it (P1.5), and it **MUST NOT** hand it back as a value of an `Repr` type: a reference is never
carried or committed (`E0112`, P2.9). The word *handle* stands for a reference in this sense in older texts. [ELAB-07, ELAB-08; CD-76]

**§3 rule 10** (replaces) A function accepts two ABI strings, `"C"` and `"intrinsic"`. `extern "intrinsic"` and `#[stage]` are legal
in the crate `std` alone (`E0125`). An `extern "C" fn` takes and returns `bool`, integer and float scalars only and **MUST** be a
function of its arguments alone. An `extern "intrinsic"` item has no body, takes no `#[derivative]`, and states in its declaration
everything the front end needs: its signature and its stages (P4.5). The engine gives the body or the layout. The items
`extern "intrinsic"` may mark are a function, a method, a module, a struct and a trait. A struct is written
`extern "intrinsic" struct Name<T>;` with no field: no struct expression makes one (`E0186`). An intrinsic trait takes impls in `std`
alone (§3.7.7). A method whose body the core provides is found by the ordinary lookup (§3.7.8) and typed from its **declared
signature**, with no row typed by contract: `sum` is bounded by `Add` and by `Zero`, `fold` types its accumulator by P5.2, `zip`
takes any `IntoIterator<T>`, `and_then` takes any `Fn` value, and a generic argument is inferred from the expected type (P5.2). The
compiler recognises an item of `std` by the identity of its declaration, never by a spelling or by the length of the path written
(P1.7). That `extern "intrinsic"` and `#[stage]` stand in `std` alone is **exception** 4. [NAME-01, NAME-09; CD-70, CD-74, SC-18, exception 4]

**§3 rule 12** (replaces the second sentence) A recursion in a function that makes no structure is a residual recursive function and
is legal wherever its call is. A recursion whose body makes structure (places, contributes, declares) and whose depth is not `const`
is `E0126`. [EVAL-07; CD-65]

**Errors** (rows) `E0121` unchanged; `E0122` retired (P4.4); `E0125` gains `trait` among what `extern "intrinsic"` marks, and
`#[stage]` outside `std`; `E0126` narrowed as rule 12 says. [CODE-01]

## §3.1 `impl`

**The table** (replaces the "`self` is" cells of the nature and bundle rows) a nature: "one carrier, a reference (P2.1)"; a bundle:
"the bundle, a reference". The paragraph "A **handle** is …" is replaced by §3 rule 7. [ELAB-07]

**§3.1.1** (replaces) On a nature or a bundle, `self` is a reference that reads (P2.8), never a copy. [ELAB-07]

**§3.1.3** (replaces) A function named `changed`, `prev`, `others` or `inflow` is legal in any `impl`, of a value type too. On a nature
it is an inherent function in rank 1 of the lookup of §3.7.8 and hides the carrier method of that name, which stays reachable by path
(`Changes::changed(x)`). `E0131` is retired. [NAME-06; CD-30, D-18]

**§3.1.4** (replaces) A module type takes `impl Tr for M { … }` and an inherent `impl M { … }`. `self` is the template. Its
functions are functions like any: they read its params, compute and return values or templates, and they read what their call site
admits (T1 row 24): a function that probes is no error in itself, and `E0450` or the code of the caller's position is raised at the
call, never in the function. What the behavior blocks of a module share is a named expression of its body
([§8.2](part_iii_structure.md#82-the-body)). [STAGE-03; CD-11, SC-11]

**§3.1.5** (replaces) A reference may be read, probed, passed to another function, projected and have carrier methods called on it
(P2.8). It **MUST NOT** be carried, committed or stored where a `Repr` value is required (`E0112`); a reference that makes structure
needs one leaf (P2.4, `E0133`). [ELAB-03, ELAB-07, ELAB-08]

**§3.1.6** (replaces; this is the rule of P2.8) A reference to a discrete carrier or to a param, or an array of them element by
element, **reads** its value wherever the expected type (P5.2) is not its own reference type. It stays a reference where the
position names one: a `let`, a parameter or a result annotated with a nature or bundle type; a parameter bounded by a trait
implemented for a nature and not for its value (`Nature`, `Discrete<V>`, `Conservative`, `Changes<V>`, `Shared<V>`, `Conserved`, and
a trait of a user nature that only natures implement); a connection; the receiver of a carrier method or of a function whose `self`
is the nature; the target of a commit. An operand of an operator reads. With no expected type it reads: `let c = a;` is a `u8`,
`(a, b)`, `[a, b]` and `Some(a)` are values and `T` of `fn id<T>(x: T)` called as `id(a)` is `u8`. A node has no value and is
unaffected. An `Event` reads as the `bool` "it fired at this instant" in a reaction body or a guard, taking the second rank of
§3.7.8; anywhere else that read is `E0441`. Through a reference, `others()` is taken from the module that made the call. The
amendment of 2026-11-23 to this rule goes. [ELAB-07; CD-76, D-9, A1]

**§3.1.7** (replaces) A method call on a carrier expression is looked up by the one rule of [§3.7.8](#37-traits): a carrier is a
receiver like any, rank 1 decides, so an inherent function of a nature hides a carrier method of its name. [NAME-04, NAME-06]

**§3.1.9** (replaces the second sentence and the last) `impl Trait for Type` is accepted for a value type, a nature and a bundle,
and for a module type (§3.7.4): the three statements say the same. For a nature, `self`, where a function has one, is a reference
(§3.1.1), and the `impl` holds exactly the items of the trait. A trait that a nature implements is a **capability** of every carrier
of that nature (§3.7.13): `Resolve` is the capability of taking several drives. `impl Trait for` a bundle is an `impl` like any;
`E0132` and `E0134` are retired. An `impl` holds any item its trait or its type allows, so an associated `const` of a nature is
legal. [NAME-06, NAME-04; CD-82, CD-66]

**Errors** (rows) `E0131`, `E0132`, `E0134` retired. `E0133` rewritten: structure chosen by a value later than `const` (P2.4), a
reference carried or committed where a `Repr` value stands. [CODE-01]

## §3.2 Parameters and calls

**The head** (replaces the first paragraph) **One argument rule** binds every call: a function, a method written `x.f(..)` or
`T::f(x, ..)`, a constructor, a core primitive and the connections of a placement. There is no overloading and no default value in
a signature. A function may declare one **named variadic** parameter (§3.2.11 to §3.2.15). [CALL-01; CD-14]

- **§3.2.1** Arguments are positional.
- **§3.2.2** (replaces) After the positional arguments, the **optional parameters** are the maximal trailing run of the parameters
  whose type implements `Omittable`. Only they may be left out or named. A left-out optional parameter is `Omittable::omitted()`,
  which is `None` for `T?`. `std` declares `trait Omittable { fn omitted() -> Self; }`; `Option` is the one `std` type that
  implements it. [CALL-01; CD-14, A3]
- **§3.2.3** (replaces) When an argument does not unify with its parameter's type `P` and exactly one impl `P: Lift<U>` accepts it,
  it is passed as `Lift::lift(x)`: `idt(x, 0.5)` passes `Some(0.5)`. `std` declares `trait Lift<U> { fn lift(x: U) -> Self; }`;
  `impl<T> Lift<T> for Option<T>` is its one `std` impl. `Lift` is **the only implicit conversion in the language**. It is consulted
  only at an argument of a call, a connection of a placement and a value of a param block; only after unification fails; in one
  step, never in a chain; never for a receiver, an operand of an operator or of `?`, a `let`, a result or a field; and never when
  the parameter's type is a bare type parameter. Two impls accepting one argument are `E0181`; none, with the types differing,
  `E0180`. `Lift` does not enter method lookup, so it cannot make an `E0164`. `Default` and `From` are not reused for these roles.
  [CALL-01; A3, D-18, CD-28]
- **§3.2.4** After the positional arguments, optional parameters may be passed by name, `name: value`, which lets a call skip earlier
  ones. A function value (`fn(..) -> R`, an `Fn` bound, a closure) and a constructor have no parameter names: a named argument there
  is `E0140` and an omitted one `E0141`. [CALL-01]
- **§3.2.5** The callee decides what `None` means, usually with `unwrap_or`.
- **§3.2.6** Module params follow the same rule at an instance, `Name(ports) { name: value }`, and the values of the block are
  arguments of the rule: a value of the block that does not unify and has a `Lift` is lifted, as a call's. A module param may have a
  default, `r: f64 = 1k`. [CALL-01, CALL-05]
- **§3.2.7** (replaces) A parameter that is optional and followed by a required one is passed positionally. [CALL-01]
- **§3.2.8** (replaces) An optional parameter of a callee whose type is a reference (`H?`, `H` a reference type) has no expression:
  it is bound by a reference or left out, and `None` or `Some(n)` written for it is `E0180` (exception 1; P2.12). [ELAB-11; CD-102]
- **§3.2.9** A named argument **MUST** name an optional parameter that no earlier argument of the call has bound. Named arguments
  may come in any order.
- **§3.2.10** An argument that unifies with `Option<T>` is passed as it is: `idt(x, Some(0.5))` is legal and `None` for a `T?`
  parameter is `None`. `Lift` never wraps twice. [CALL-01]
- **§3.2.11** (adds) The named variadic `..name: F` with `F: RecordFields` is the one signature form of `emit`; it is **exception** 5.
  [EXC-01; exception 5]
- **§3.2.12** (replaces the second sentence) A bare identifier `name`, written after the arguments that bind the other parameters,
  is a field and means `name: name`, as in a struct expression; it **MUST** come before the named fields of the call, so
  `log(1.0, q, a: 2.0)` is a call and `log(1.0, a: 2.0, q)` is `E0142` (§3.2.4). Any other argument in that position is an error. A name that
  is an optional parameter binds the parameter. Field names are distinct within one call. [CALL-01; CD-82 item 5, open question 12]
- **§3.2.16** A call through a closure or a generic `Fn` bound is positional only (§3.2.4). [CALL-01]

**Errors** (rows) `E0140` and `E0141` are used as written, both also for a function value and a constructor (§3.2.4). `E0181` also
for two impls of `Lift` that accept one argument; `E0180` for none. [CODE-01]

## §3.3 Uncertainty and absence

**§3.3.4** (replaces) **A carrier, a drive and a param start with a value.** The value is the initial value written, or
`Default::default()` of the type (Appendix H.8). The table T2 states who drives what and what `= expr` means per declaration; this
rule states the default. A type that does not implement `Default` requires the initial value, and its absence is `E0187` naming the
carrier and the trait, except for what T2 excepts: a carrier an undelayed definition drives (its first evaluation is its first
value), a signal whose `out` port in a child holds the initial value, and a param whose type implements `Omittable`, which is
`Omittable::omitted()` (`None` for `T?`). An array of carriers is `K` carriers and the rule holds per element; a length that is a
generic argument or a param is known per instance, so the elements are judged there and `E0187` names the instance. `Option<T>`,
`Logic<N>`, `()`, and a tuple, an array or a struct whose parts all implement `Default`, implement it; **`bool`, `UInt<N>`, `Int<N>`,
`Float<N>` and `str` do not.** [OWN-02; T2, CD-32, CD-58, SC-2]

## §3.4 Files and imports

**§3.4.2** (replaces the last sentence) The prelude is the `pub` items of `std::prelude`, which re-exports the standard library
(§3.5 rule 9). The only core name is `gnd`, a contextual keyword (P1.6); `Nature`, `str`, `bool`, `u8` and the core primitives are
declarations of `std` that the prelude names, like every other prelude name. [NAME-01, NAME-05; SC-9, CD-60, CD-74]

**§3.4.8** (adds) A prelude name is shadowed like any imported item: `Nature`, `str`, `bool` and `u8` included, the names of the
families `uN`, `iN`, `fN`, `usize` and `isize` too (exception 7). `gnd` is no prelude name and is not shadowed (`E0457`). [NAME-01,
NAME-05; CD-60]

## §3.6 Packages

**§3.6.4** (replaces the second sentence) A single root file that is no package names its crate by its file stem, each character that
is no letter, digit or `_` replaced by `_` and a `_` before a leading digit; a stem that is then a keyword or `std` names the crate
`<stem>_` (`module.msl` is the crate `module_`), with no error. [CORE-03; H18, D-13]

**§3.6.10** (replaces) Two dependencies that locate the same package (one directory; one repository at one commit) name the same
crate. A remote repository URL is compared without a trailing `/` and a trailing `.git`, so one repository spelled two
ways is one repository; a local path is compared as a directory. [DIAG-04; CD-82 item 4]

**Errors** (row) `E0171` loses "a root file stem that rule 4 forbids". [CODE-01; H18]

## §3.7 Traits

**§3.7.4** (unchanged text; the sentence of §3.1.9 now agrees with it) `impl Tr for T { … }` implements the trait for a value type, a
nature, a bundle or a module type. [CD-82]

**§3.7.6** (adds) Two inherent `impl`s whose headers overlap (the test of this rule) that both declare a function `f` are `E0162` at
the second: `impl Bit { fn rise }` beside `impl Bit<Logic> { fn rise }` (one nature, two types) stays legal and
`impl<T> W<T> { fn f }` beside `impl W<u8> { fn f }` is refused. [NAME-06; CD-47, G.67]

**§3.7.7** (replaces) `impl Tr for T` is written in the crate that declares `Tr` or in the crate that declares `T`. `impl T { … }`,
without a trait, is written in the crate that declares `T`, a nature included; arrays and tuples count as `std`'s. An **intrinsic
trait** takes `impl`s in `std` alone; a written `impl` elsewhere is `E0187`. Its impls are written in `std` wherever MSL can write
them (P1.4); the engine gives an impl only where no MSL text can (exception 6): `Fn`, `RecordFields`, `Probe`, `Nature`,
`Discrete<V>` and `Conservative` from a `nature` declaration, `Changes<V>` for a param name and a field or element of a carrier,
`As<uN>` for an enum without fields, and `RecordValue` for a struct or an enum with no `#[derive]`. [NAME-03; CD-31, CD-36, exception 4]

**§3.7.8** (replaces) **Method lookup, stated once** (P1.9). For `x.f(..)` with `x` of type `T`, the candidates are taken rank by
rank and the first rank with a candidate decides: (1) the functions of the inherent `impl`s of `T`; (2) the functions of the traits
implemented for `T`, the trait being in scope or not, by an `impl` the crate of the call can see (one written in that crate or in a
crate it depends on). If `x` is a reference that reads a value of type `V`, the same two ranks follow for `V`. An `Event` in a guard
or a reaction body takes that second rank as a reference does. Two candidates in one rank are `E0164`; the call is then written by
path (`Tr::f(x)` or `T::f(x)`, where the trait need not be in scope). The path form chooses among `Tr`'s impls the nature's first,
then the value's. Rank 2 holds only what the calling crate can see, so `self.changed()` inside `std` has `std`'s candidates alone.
The two last sentences of the old rule ("Two traits in scope that both give the method are G.67") go. [NAME-06; CD-30, CD-47, G.67]

**§3.7.10** (adds) A trait is not a type: a trait named where a type stands is `E0189`. [NAME-06; CODE-01]

## §3.9 Constants

**§3.9.2** (replaces) A **const expression** is an expression evaluated at elaboration. **Const evaluation is the whole value
language** (P3.5): every form and every method of Appendix H legal in a reaction is legal in a `const`, a param default, a `where`,
an array length, a const generic argument, a discriminant and a width. The expression reads literals, constants, const generics and
the params the position allows ([§8.1](part_iii_structure.md#81-ports-and-params)). [EVAL-04; CD-26, CD-48, CD-54, CD-55, CD-72, CD-73]

**§3.9.3** (replaces) A const expression **MUST NOT** read a carrier, a probe or the environment, place an instance or call `emit`;
what it may not read is the code of its position in T1, row 1 (`E0188`). `include_str` is a const expression, allowed where
T1 row 6 says. Any function whose call the evaluator finishes is callable: no function needs a declaration to be. [EVAL-04, POS-01]

**§3.9.4** (replaces) `const fn` leaves the language: any function may be called in a const expression, and every function is
callable outside a const context with the same result. The modifier `const` before `fn` leaves the grammar of `fn_decl`. [EVAL-04; CD-72]

**§3.9.5** (replaces the second sentence) A constant **MUST NOT** depend on itself, directly or through a function it calls
(`const A: usize = B + 1; const B: usize = A + 1;` is `E0188`, the message naming the chain). [EVAL-02]

**§3.9.7** (adds) Elaboration and a run give one result, bit for bit (P3.10): `f64` goes through the same routines in both, and only
`f16` and `f128` are correctly rounded by the engine. [EVAL-09; CD-72]

**Errors** (rows) `E0188` loses the `const fn` clause and the node that is only probed; gains "a discriminant, the `where` of a `fn`,
an argument of a parameter declared `const`"; keeps a constant that depends on itself. `E0189` (new): a trait used as a type
(§3.7.10). `E0164` (new): two candidates of one rank (§3.7.8). `E0162` gains "a function declared by two inherent `impl`s whose
headers overlap". `E0185` narrowed: `?` outside a function and a closure stays; `?` where the result type has no `Try` impl is
`E0180`. [CODE-01]

---

## Rows of the error tables written here

`E0125` (gains `trait`; `#[stage]` outside `std`), `E0131` (retired), `E0162` (gains the overlap), `E0164` (new), `E0171` (loses the
stem), `E0182` (used as written, `As`), `E0185` (narrowed), `E0188` (loses `const fn`, gains three positions), `E0189` (new). All
are in the code map of `principles.md`; the phase that raises each is the one that implements the section.

## What this draft could not settle (for the review, T21)

1. **§3.9.4, `const fn`.** The design says `const fn` leaves §3.9.4 and P3.5 says it leaves the language. The draft removes the
   modifier from the `fn_decl` production. Which code a program that still writes it gets (a parse error of Appendix B), and
   whether B.3 accepts it as an ignored modifier, the design does not state.
2. **§1.4.7, the approval note.** The rule carries a quoted user approval of 2026-11-24; the draft keeps its meaning and moves the
   quote to the history. The review may prefer to leave the quote in place.
3. **§1.5.11, `Range<T>`.** The design places §1.5.11 under P2 (elaboration values). The draft says an integer range used as an
   iterator is an elaboration value; whether a `Range<T>` value stored in a `let` has `Repr` is not in the design.
Rulings of the review (T21) on the four points below: 1, `const fn` is the B.3.6 row `E0900` with its own message, never an
ignored modifier; 2, the approval note stays under §1.4.7; 3, `Range<T>` has no `Repr` (§1.5.11 above); 4, the Resolution goes with
the row, as drafted. See `review.md`.

4. **§3.1.9, an associated `const` on a nature.** Dropping `E0132` makes it legal by the retirement alone; the design retires the
   code but does not say the sentence "On a nature or bundle an `impl` holds functions only" of the Resolution goes. The draft
   deletes that Resolution, with the row.
