# Amendment draft: Part VII, the standard library

**Status**: draft of phase 0b (T11), read by the review of T21 against the design. Nothing here is in `docs/spec/` yet.
**Target**: `docs/spec/part_vii_stdlib.md` (§22).
**Sources**: `design.md`, `spec.md`, `principles.md` (T4, this folder) and `d3-cross-tolerances.md`. `P1.5` is statement 5 of
principle P1; `T1` is the table of positions of `principles.md`. The decisions CD-106 to CD-110 and SC-15 to SC-17 are
quoted from the decision log of the review (`/var/tmp/spec-closure/decisions.md`).

**How to read a citation.** The tag at the end of a statement names the requirement (`NAME-01`, `FIX-01`, `SM-18`, ...) or the
decision (`CD-n`, `SC-n`, `Dn`, `A1` to `A3`) the sentence states. A sentence with no tag restates the rule before it.
Each entry gives the section it lands in, what it replaces ("Was") when it replaces text, and the text it will read
("Reads"). A section that is not named here is unchanged.

**Editorial rule for the whole part** (NAME-13, A3). An `Option<T>` written in a signature or an example of this part is
written `T?` (`td: f64?`, `-> f64?`). The two spellings are one type; the signatures below use `T?` and the sections that
are only restated keep the spelling they have until phase 4 moves them.

**Not repeated here.** §22.9 (`RecordValue`, `RecordFields`, `emit`) and `include_str` are drafted with Part VI (T10), and
the operator rows of Appendix H with Appendix H (T14 and its neighbours). This draft states the `std` declarations those
sections name, once.

| Entry | Section | Statements |
| --- | --- | --- |
| 1 | §22 preamble: rules 3, 4, 7; the Resolution that goes; the tables of sources and of the engine | NAME-01, NAME-05, CD-108 |
| 2 | Index: new rows, two corrected cells | CD-108, NAME-03, NAME-11 to NAME-13, FIX-01, SM-18 |
| 3 | §22.1.1 rule 3 | SC-15 |
| 4 | §22.1.4 | CD-107 |
| 5 | §22.1.7 | SC-16 |
| 6 | §22.1.9 (new): `SFix`, `UFix` | FIX-01 |
| 7 | §22.2.11 rule 7 | SC-17 |
| 8 | §22.2.15 rule 6 | CD-108 |
| 9 | §22.5.1 rule 5 | CD-110 |
| 10 | §22.6.4 | CD-106, CD-109, NAME-03, NAME-09 |
| 11 | §22.7: the traits of `std::traits` | NAME-07, NAME-10, NAME-11, NAME-12, NAME-13, NAME-09 |
| 12 | §22.8: the core, with its stages; the new items | NAME-01 to NAME-05, STAGE-04, SM-18 |
| 13 | §22.10: the iterator paragraph (`part_vii_stdlib.md:2518`) | NAME-09, ELAB-06 |
| 14 | §22.11 `Option` | NAME-13, CHK-01 |

---

## Entry 1. §22, the preamble

### Rule 3 (replaceable items)

*Was*: "A project MAY replace any item of this section by declaring an item of the same name in scope. The replacement is an
ordinary item, with no privilege of the item it replaces. `gnd`, `Nature` and `str`, the core names of §14, are not
replaceable (§14 rule 1); the functions and modules of `std::core` are."

*Reads*:

3. A project **MAY** replace any item of this section by declaring an item of the same name in scope: a prelude name is
   shadowed like any imported item (§3.4.8), `Nature`, `str`, `bool` and `u8` included. The replacement is an ordinary item,
   with no privilege of the item it replaces, and the compiler never finds a `std` item by its spelling: it finds it by the
   identity of its declaration (rule 7), so a replacement is never taken for the item it hides. `gnd` is not an item: it is a
   contextual keyword (Appendix A) and no item or binding of a value takes the name (`E0457`). [NAME-01, NAME-05; CD-60, SC-9,
   CD-74]

### Rule 4 (definition and contract)

*Was*: "Where this part gives a definition, the definition is normative. Where it gives only a signature and a contract, the
item is declared `extern "intrinsic"` (§3 rule 10) and the contract is normative."

*Reads*:

4. Where this part gives a definition, the definition is normative. Where it gives only a signature and a contract, the item
   is declared `extern "intrinsic"` (§3 rule 10) and the contract is normative; the contract of an intrinsic item is its
   signature, with the stage attributes `#[stage(S)]` that P4.5 allows on intrinsic items alone (§22.8). The intrinsic items
   are a `struct`, a `trait`, a `fn`, a method or a `module`; `extern "intrinsic"` and `#[stage]` outside `std` are `E0125`.
   An intrinsic trait takes `impl`s in `std` alone (`E0187` elsewhere). [NAME-01, NAME-03, STAGE-04; CD-74, CD-31]

### Rule 7 (new): items found by identity

7. The compiler recognises an item of `std` by the identity of its declaration, never by its spelling or the length of the path
   written: `potential(n)`, `std::core::solve::potential(n)` and a re-export are one call. The one link from a declaration to
   the body the engine gives it is the table of language items (`LanguageItem::PATHS`). The namespaces `std::core::solve`,
   `std::core::analog` and `std::core::structure` (§22.8) carry no meaning: they are names, and where a call may stand is the
   stage and the position of T1, not the namespace. [NAME-01; CD-74, STAGE-04]

### The Resolution that goes

*Was*: the first Resolution after "Implemented by the engine": "The explicit model of unknowns (Appendix G.72) is stated here
before the `std` files hold it: the fences of §22.1 (`Logic`, the operators, `cast`, `same`, `impl Bit`), of §22.3, and of the
items that read a carrier directly are ahead of their files, and `std_excerpts` lists each until the file is brought to the
text. Where the two differ, this part is the specification and the file is the defect."

*Reads*: nothing. The Resolution is deleted: `std/logic.msl` and `std/values.msl` hold `Logic<N>`, `logic`, `matches_bits`, the
operator traits that write them and the edges of `Bit<Logic>` (Appendix G.72), and rule 5 of this section already says the
definition governs. The sentence "the fences of §22.3 ... that `std_excerpts` lists" goes with it; Appendix G.72's last
sentence, which repeats it, is amended with Appendix G (T16). [CD-108 item 1]

### The tables of sources and of the engine

- *Sources*: no row is added; `std::traits` (§22.7) now holds the operator traits of rule 11 below and `Try`, `ControlFlow`,
  `Omittable`, `Lift`, `As`, `Zero` and `IntoIterator`; `std::values` (§22.1) holds `SFix` and `UFix`; `std::core` (§14,
  §22.8) holds the intrinsic structs `bool`, `str`, `Event`, `UInt<N>`, `Int<N>`, `Float<N>` and the carrier traits.
  [NAME-02, NAME-04, NAME-11 to NAME-13, FIX-01]
- *Implemented by the engine*, rows added (each is a body only the engine can give):

| Item | Entry | Reason |
| --- | --- | --- |
| `last_accepted` | §22.8.1 | the value at the last accepted point, a state only the solver keeps (§14.15) |
| `impl LogicalOr for Event`, `impl LogicalAnd<bool> for Event` | §22.7 | the event that fires when either fires, or when it fires and the guard is true (§13 rule 1) |
| the `impl`s of the operators of `UInt<N>`, `Int<N>`, `Float<N>`, `str` | §22.7 | the arithmetic of the format (H.1, H.2) |
| the `impl`s of `As<T>` | §22.7 | one per row of §1.4.5, whose text is its body |
| the `impl`s of `Changes<V>`, `Shared<V>`, `Conserved` | §22.8.1 | the history of a carrier, the drives of a resolved net, the current into a port |
| `Fn(A, ..) -> R`, `RecordFields`, `Probe` | §22.8.1 | no MSL text writes them (P1.4) |

- *Implemented by the engine*, rows that go: `impl Option<T>` (§22.11: its methods are MSL, entry 14); `impl bool`
  (§22.12: `then` and `then_some` build an `Option` in MSL; the rest of `bool`'s methods are `extern "intrinsic"` and keep
  the reason "the arithmetic of the format", which the row `impl Float<N>`, `impl UInt<N>`, `impl Int<N>` already gives).
  [NAME-13; CD-92]

---

## Entry 2. The Index

Rows added to the table "Index" (`Item | Kind | Entry | Built on`):

| Item | Kind | Entry | Built on |
| --- | --- | --- | --- |
| `SFix`, `UFix` | value types | §22.1.9 | `Int`, `UInt`, `Add`, `Mul`, `From` |
| `last_accepted` | core module, result `f64?` | §22.8.1 | §14.15 |
| `Add`, `Sub`, `Mul`, `Div`, `Rem`, `Neg` | trait | §22.7 | H.10 |
| `LogicalOr`, `LogicalAnd` | trait | §22.7 | H.10, §13 |
| `As`, `Zero`, `IntoIterator` | trait | §22.7 | §1.4.5, H.7, H.9 |
| `Try`, `ControlFlow` | trait, enum | §22.7 | §1.8.14 |
| `Omittable`, `Lift` | trait | §22.7 | §3.2.2, §3.2.3 |
| `Nature`, `Discrete`, `Conservative`, `Changes`, `Shared`, `Conserved` | intrinsic trait | §22.8.1 | §4, §5 |
| `bool`, `str`, `Event`, `UInt`, `Int`, `Float` | intrinsic struct | §22.8.1 | §1.1, §13 |

Row changed: `Option` reads "value type | §22.11 | §1.2.8, §3.3, H.4" and the row "the methods of the optional value
(`Option::unwrap_or`, `Option::map`, ...) | `extern "intrinsic"` methods" reads "methods written in MSL, `unwrap` alone
`extern "intrinsic"`". The row `PartialEq, Eq, PartialOrd, Ord` keeps its cells; its "Built on" cell is H.8 and H.10.
[NAME-07, NAME-13]

Cells corrected (CD-108 item 2: the "Built on" cell of three rows names `analysis`, a function the definition does not
call). The definitions read `is_static()`, and `inertial` reads `changed`:

| Item | Was | Reads |
| --- | --- | --- |
| `idt` | `ddt`, `analysis` | `ddt`, `is_static` |
| `transition` | `at`, `after`, `now`, `analysis` | `at`, `after`, `now`, `is_static` |
| `inertial` | `at`, `now`, `analysis` | `at`, `changed`, `now`, `is_static` |

The decision says two cells; the check against §22.2.8, §22.2.11 and §22.5.8 finds these three, and all three are
corrected. [CD-108 item 2]

---

## Entry 3. §22.1.1, rule 3 (SC-15)

*Was*: "`x.at(k)` gives the `LogicState` of level `k`, which a `match` covers with four arms. An out-of-range `k` is a panic
(§1 rule 11)."

*Reads*: 3. `x.at(k)` gives the `LogicState` of level `k`, which a `match` covers with four arms. A `k` outside `0..N` gives
`LogicState::X`, as the definition above does: no level is there, so none is determined. [SC-15]

(The definition is normative, rule 5 of §22. The shift `self.binary >> k` of a `k` at or past the width is `0` in `UInt<N>`,
so the body gives X without a branch.)

---

## Entry 4. §22.1.4 `same`, `matches_bits`, `logic` (CD-107)

The table row, the pattern rule and the Resolution are rewritten. `matches_bits` and `logic` take the pattern at stage
`const` (NAME-09 AC 3):

```rust
pub extern "intrinsic" fn matches_bits<const N: usize>(s: Logic<N>, #[stage(const)] pattern: str) -> bool;

pub extern "intrinsic" fn logic<const N: usize>(#[stage(const)] pattern: str) -> Logic<N>;
```

*Was* (row): "`matches_bits(s, p)` | `true` when every level of `s` is the state the corresponding character of `p` names".

*Reads* (row): "`matches_bits(s, p)` | `true` when every level of `s` matches the corresponding character of `p`: `x` matches any
state, and `0`, `1`, `z` match that state". [CD-107]

*Was* (rule 2): "A pattern has one character per level, highest level first, each of `0`, `1`, `x`, `z`. Any other character, or
a length other than `N`, is `E0702`."

*Reads* (rule 2): 2. A pattern has one character per level, highest level first, each of `0`, `1`, `x`, `z`. Any other
character, or a length other than `N`, is `E0702`. In `matches_bits` the character `x` is a wildcard that matches any state
(the "don't care" of Verilog's `casex`); in `logic` it names the state X. A pattern that requires exactly X on a level is
therefore written with `same(s, logic("..."))`, which compares the four states literally (rule 1). [CD-107]

The Resolution is amended: after "which no definition in the language can do" it reads "... are `extern "intrinsic"`, their
pattern argument is `#[stage(const)]`, and the contract of rules 2 and 3 is normative." [CD-107, NAME-09]

---

## Entry 5. §22.1.7 `every` (SC-16)

*Was* (last row of the table "Consequences of §13 rule 4"): "`period == 0` | re-arms at the current time each microstep; the
instant never goes quiet, which is the error of §15".

*Reads*: "`period == 0` | fires once at `t0`, then never, as `period < 0` does". The rule of `at` (§13 rule 4) arms the next time
only when it lies after the current time; a time equal to the current one is not armed again, so no microstep repeats and
`E0501` is not raised. A model that wants the error of §15 writes a commit that re-arms itself with no delay. [SC-16]

---

## Entry 6. §22.1.9 (new) `SFix` and `UFix`

Fixed-point numbers are a library of `std::values`, written in MSL. No intrinsic, no literal and no `as` rule is involved:
the value is an integer, the scale is the const argument, and the operators are the `impl`s of §22.7. [FIX-01; Q8 (a)]

```rust
/// A signed fixed-point number of `N` bits whose last `F` bits are the fraction: the value is `raw / 2^F`.
#[derive(Repr, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct SFix<const N: usize, const F: usize> {
    pub raw: Int<N>,
}

/// An unsigned fixed-point number of `N` bits whose last `F` bits are the fraction.
#[derive(Repr, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct UFix<const N: usize, const F: usize> {
    pub raw: UInt<N>,
}

impl<const N: usize, const F: usize> From<f64> for SFix<N, F> {
    /// The fixed-point number nearest toward zero: `(x * 2^F)` truncated and clamped as `as` does (§1.4.5).
    fn from(x: f64) -> SFix<N, F> {
        SFix { raw: (x * 2.0.powi(F as i32)) as Int<N> }
    }
}

impl<const N: usize, const F: usize> SFix<N, F> {
    /// The value as a real: `raw / 2^F`.
    pub fn to_f64(self) -> f64 {
        (self.raw as f64) / 2.0.powi(F as i32)
    }
}

impl<const N: usize, const F: usize> Add for SFix<N, F> {
    fn add(self, rhs: SFix<N, F>) -> SFix<N, F> {
        SFix { raw: self.raw + rhs.raw }
    }
}

impl<const N: usize, const F: usize, const M: usize, const G: usize> Mul<SFix<M, G>, SFix<{ N + M }, { F + G }>> for SFix<N, F> {
    fn mul(self, rhs: SFix<M, G>) -> SFix<{ N + M }, { F + G }> {
        SFix { raw: (self.raw as Int<{ N + M }>) * (rhs.raw as Int<{ N + M }>) }
    }
}
```

`UFix` has the same `impl`s over `UInt`, with `to_f64` and `From<f64>` clamping at zero by the same `as`. `Sub`, `Neg` (`SFix`
alone) and the comparisons are written as `Add` is, over the same fields; `Div` is not declared.

1. `SFix::<16, 4>::from(2.5)` holds the bits of the `Int<16>` 40, and `to_f64()` gives 2.5. [FIX-01 AC 2]
2. `+` and `-` of two values of equal `N` and `F` give the integer sum or difference, wrapping as `Int<N>` does. [FIX-01 AC 3]
3. Two values of different `F` added or compared have no impl: `E0180`, naming the missing impl (`Add<SFix<16, 4>> for SFix<16, 6>`).
   [FIX-01 AC 4; P1.10]
4. `SFix<N, F> * SFix<M, G>` is `SFix<{ N + M }, { F + G }>` and holds the exact product, because each operand is widened to
   `N + M` bits before the integer product, and the product of two values of `N` and `M` bits fits `N + M` bits. [FIX-01 AC 5;
   EVAL-04]
5. Nothing narrows the result: a model that wants `SFix<N, F>` back writes the narrowing it means (a shift of `raw`, then
   `as Int<N>`), where the loss is visible. [FIX-01]

Per-analysis: a pure `fn` over values has no table (§22 reading rule).

---

## Entry 7. §22.2.11 `transition`, rule 7 (SC-17)

*Was*: "`xd` starts at `0.0`, so the first value of `x` arrives `td` later, with a ramp from `0.0`."

*Reads*: 7. `xd` starts at `0.0` and takes the first value of `x` after `td`. The output is already at the value of `x` there
(rule 10: an equilibrium solve gives the input), so no ramp starts at the first value; the first change of `xd` after it
starts an edge from the current output, as rule 5 says. [SC-17]

The signature is written with `T?` (editorial rule): `transition(in x: Bit<f64>, td: f64?, tr: f64?, tf: f64?) -> f64`.

---

## Entry 8. §22.2.15 `table_model`, rule 6 (CD-108 item 3)

*Was*: "`E0705` is a panic (§1 rule 11): it fails the analysis. The diagnostic **MUST** name the instance and the call."

*Reads*: 6. `E0705` is a panic (§1 rule 11): it fails the analysis. The diagnostic **MUST** name the instance and the call, and
the call is named by its position, `file:line:column` of the call in the source. [CD-108]

The Errors table row `E0705` reads "`table_model` input outside the table under extrapolation `E`: a panic (§1 rule 11) with its
own code, naming the instance and the `file:line:column` of the call | run". The control string is `#[stage(const)]`:
`table_model<const N: usize>(x: f64, table: [(f64, f64); N], #[stage(const)] control: str) -> f64`. [CD-108, NAME-09]

---

## Entry 9. §22.5.1, rule 5 (CD-110)

*Was*: "No monitor fires at `(0, 0)`. Each reads its history there before the first commit is recorded; `since` is still `inf`."

*Reads*: 5. No monitor reports a violation at `(0, 0)`. Each reads its history there before the first commit is recorded;
`since` is still `inf`, so the check passes: the reaction runs and the `require` writes a passing record on `checks`
(§22.6.3), and nothing fails. [CD-110]

Rule 6 is unchanged: from then on `Setup` and `MinPulse` measure from that first commit.

---

## Entry 10. §22.6.4 `include_str`, `parse_table`, `parse_hex`

The text parameters are `#[stage(const)]` (T1 row 1, NAME-09 AC 3):

```rust
pub const extern "intrinsic" fn parse_table<Row: TableRow, const N: usize>(#[stage(const)] text: str) -> [Row; N];

pub const extern "intrinsic" fn parse_hex<T: Integer, const N: usize>(#[stage(const)] text: str) -> [T; N];
```

`TableRow` and `Integer` are intrinsic traits (P1.4), declared here and implemented in `std` text: `Integer` for `UInt<N>`
and `Int<N>`; `TableRow` for the number types, `bool` and `Option<T>`, and structurally (P1.12) for a tuple, an array and a
struct whose every part has it. [NAME-03; CD-31]

*Was* (rule 7): "The core implements `TableRow` for `f64` and for a tuple of `f64`, and `Integer` for the integer types; a
`const` whose element type does not implement the bound is `E0180`."

*Reads* (rule 7): 7. `TableRow` and `Integer` are the bounds of the two functions. `std` implements them as P1.4 states; a
`const` whose element type does not implement the bound is `E0180`. [NAME-03]

The Resolution of `parse_hex` gains the case of CD-106:

> **Resolution.** In `parse_hex`, ... A digit `x` or `z` is `E0706`: the elements are integers, which hold no X or Z. **A word
> that does not fit the element type (`1FF` in a `[u8; 4]`) is `E0706`**: the text is a format error of the element, not a
> misfit of the `const`'s length (rule 5). An index the text does not write is a misfit under rule 5. [CD-106]

The Resolution of `parse_table` is rewritten (CD-109). *Was*: "Numbers are the language's real literals, SI suffixes
included."

> **Resolution.** In `parse_table`, blank lines are skipped and `#` starts a comment that runs to the end of the line. A number
> is an optional sign followed by a decimal integer, or by a real literal with no type suffix, with an SI suffix when it has
> one; `.5` and `1.` are accepted. So `1`, `-1`, `+1.0`, `.5` and `1.` are numbers, as a table exported from a spreadsheet or
> from ngspice writes them. [CD-109]

---

## Entry 11. §22.7 Traits

The sentence that opens the section ("the built-in types implement them by §2 and H.8 rule 7 ...") is restated: the number
types, `bool` and `str` implement the traits by `impl`s written in `std`, a tuple, an array and a struct structurally (P1.12),
and the engine gives an impl only where no MSL text can (P1.4). [NAME-03, NAME-08; CD-31, CD-16]

### Rule 2, `PartialOrd`

```rust
/// `<`, `<=`, `>` and `>=` (H.8 rule 3, H.10).
pub trait PartialOrd<Rhs = Self>: PartialEq<Rhs> {
    /// `self < other`.
    fn lt(self, other: Rhs) -> bool;
    /// `self <= other`.
    fn le(self, other: Rhs) -> bool;
    /// `self > other`.
    fn gt(self, other: Rhs) -> bool;
    /// `self >= other`.
    fn ge(self, other: Rhs) -> bool;
}
```

*Was*: `pub trait PartialOrd: PartialEq {}`, a trait with no function. [NAME-07; CD-15]

### Rule 4, the operator traits

Rule 4 reads "The operator traits are those of H.10", and the block gains the six arithmetic traits. Each names the type of its
result, and its parameters have defaults: an `impl` that writes none (`impl Add for SFix<N, F>`) is `Add<SFix<N, F>, SFix<N, F>>`.
An operator is typed as the path form `Add::add(a, b)` (P1.10, D-10). [NAME-07; CD-15, CD-18, D-6, D-10]

```rust
/// `a + b` (H.10).
pub trait Add<Rhs = Self, Out = Self> {
    /// `self + rhs`.
    fn add(self, rhs: Rhs) -> Out;
}

/// `a - b` (H.10).
pub trait Sub<Rhs = Self, Out = Self> {
    /// `self - rhs`.
    fn sub(self, rhs: Rhs) -> Out;
}

/// `a * b` (H.10).
pub trait Mul<Rhs = Self, Out = Self> {
    /// `self * rhs`.
    fn mul(self, rhs: Rhs) -> Out;
}

/// `a / b` (H.10).
pub trait Div<Rhs = Self, Out = Self> {
    /// `self / rhs`.
    fn div(self, rhs: Rhs) -> Out;
}

/// `a % b` (H.10).
pub trait Rem<Rhs = Self, Out = Self> {
    /// `self % rhs`.
    fn rem(self, rhs: Rhs) -> Out;
}

/// `-a` (H.10).
pub trait Neg<Out = Self> {
    /// `-self`.
    fn neg(self) -> Out;
}
```

The number types get their operators from `impl`s in `std/numbers.msl` whose bodies are `extern "intrinsic"` (P1.11): `Add`,
`Sub`, `Mul`, `Div` for `UInt<N>`, `Int<N>` and `Float<N>`, `Rem` for the four float widths as well as the integers (SM-16),
`Neg` for `Int<N>` and `Float<N>`, `PartialEq` and `PartialOrd` for the numbers and for `str` (lexicographic by code point),
`PartialEq` for `bool`. What a type lacks it lacks by having no impl: floats have no `Eq`, `Ord` or `Hash`; `bool` has no
`PartialOrd`; `bool`, the integers, the floats and `str` have no `Default`. [NAME-07; CD-16, SM-16]

### Rule 4 (new block): `||` and `&&`

```rust
/// `a || b`: `b` is passed as a closure, so a body written in MSL evaluates it only when `a` does not decide (§13 rule 1).
pub trait LogicalOr<Rhs = Self, Out = Self> {
    /// `self || rhs()`.
    fn logical_or<F: Fn() -> Rhs>(self, rhs: F) -> Out;
}

/// `a && b`: `b` is passed as a closure.
pub trait LogicalAnd<Rhs = Self, Out = Self> {
    /// `self && rhs()`.
    fn logical_and<F: Fn() -> Rhs>(self, rhs: F) -> Out;
}

impl LogicalOr for bool {
    fn logical_or<F: Fn() -> bool>(self, rhs: F) -> bool {
        if self { true } else { rhs() }
    }
}

impl LogicalAnd for bool {
    fn logical_and<F: Fn() -> bool>(self, rhs: F) -> bool {
        if self { rhs() } else { false }
    }
}

/// Two events: fires in a microstep when either fires; a reaction on it runs once there (§13 rule 1).
impl LogicalOr for Event {
    extern "intrinsic" fn logical_or<F: Fn() -> Event>(self, rhs: F) -> Event;
}

/// An event and a guard: fires when the event fires and the guard, called in that microstep, is true (§13 rule 1).
impl LogicalAnd<bool> for Event {
    extern "intrinsic" fn logical_and<F: Fn() -> bool>(self, rhs: F) -> Event;
}
```

1. `a || b` is `LogicalOr::logical_or(a, || b)` and `a && b` is `LogicalAnd::logical_and(a, || b)`. The short circuit of `bool`
   is the body of its impl, an `if`, and no rule of evaluation: `i < n && xs[i] > 0` does not panic at `i == n`. [NAME-11
   AC 1, 2; A1, D-16]
2. `!` has no `Not` impl on `Event`, and `bool && Event` has no impl: outside a guard and a reaction body both are `E0180`,
   naming the missing impl (`Not for Event`, `LogicalAnd<Event> for bool`). `E0440` is retired. In a guard or a reaction body an
   `Event` that is the receiver or operand of a function its own type has no impl of is read as the `bool` "fired in this
   microstep" (P2.8, the second rank of P1.9), so `!en.changed()` and `if a.rise() || busy { .. }` use `bool`'s impls. `settle()
   || ev` is `Event || Event`. [NAME-11 AC 5, 6; A1]
3. A model may implement `LogicalOr` and `LogicalAnd` for a type of its crate; `||` and `&&` then call that impl with the right
   operand as a closure. [NAME-11 AC 7]

### New rules 6 to 9: `As`, `Zero`, `IntoIterator`, `Try`, `Omittable`, `Lift`

```rust
/// `x as T` (§1.4.5): one `impl` per row of the table, each with the row's text as its intrinsic body. An enum without fields
/// implements `As<uN>` and `As<iN>` by its declaration. A model writes no impl of `As`.
pub trait As<T> {
    /// `self as T`.
    fn cast(self) -> T;
}

/// The additive identity of a number type, for `sum` (H.7).
pub trait Zero {
    /// The zero of the type.
    const ZERO: Self;
}

/// What `zip` takes (H.7): an iterator, an integer range or an array.
pub trait IntoIterator<T> {
    /// The iterator over the elements.
    fn into_iter(self) -> Iterator<T>;
}

/// How `?` leaves a value: `x?` is `match Try::branch(x) { ControlFlow::Continue(v) => v, ControlFlow::Break(r) => return r }`,
/// `R` being the result type of the enclosing function or closure (P5.2).
pub trait Try<T, R> {
    /// Continue with the payload, or break with the result to return.
    fn branch(self) -> ControlFlow<T, R>;
}

/// The two outcomes of `Try::branch`.
pub enum ControlFlow<C, B> {
    /// The value goes on.
    Continue(C),
    /// The function returns this.
    Break(B),
}

/// A type whose parameter may be left out (§3.2.2): the maximal trailing run of parameters whose type implements `Omittable`
/// are the optional ones, and a left-out one is `Omittable::omitted()`.
pub trait Omittable {
    /// The value of a left-out parameter.
    fn omitted() -> Self;
}

/// The one implicit conversion (§3.2.3): an argument that does not unify with its parameter type `Self` is passed through the
/// one impl of `Lift<U>` that accepts it, one step, at an argument position alone.
pub trait Lift<U> {
    /// The parameter value an argument `x` becomes.
    fn lift(x: U) -> Self;
}
```

1. `impl<T, U> Try<T, Option<U>> for Option<T>` is written in MSL (§22.11). A function or a closure whose result type has no
   `Try` impl for the operand: `?` is `E0180`, naming the missing impl; `?` outside a function and a closure is `E0185`. A
   model may implement `Try` for its own types. [NAME-12 AC 1 to 4; A2, D-17]
2. `Option` is the one `std` type that implements `Omittable` (`omitted()` is `None`) and `impl<T> Lift<T> for Option<T>` is the
   one `std` impl of `Lift`. `Lift` is consulted only at the argument of a call, a connection and a param-block value, after
   unification fails, one step, never at a bare type parameter; two impls that accept one argument are `E0181`; it does not
   enter method lookup, so it cannot make an `E0164`. A model may implement either trait. [NAME-13, CALL-01; A3, D-18]

### Rule 5, `Resolve`

Rule 5 gains one sentence: a nature may have several `impl Resolve<X, V>`, one per driven type (§5.2.15); a drive picks its
impl by the type it drives, two driven types on one carrier are `E0225`, a literal that several impls accept is `E0181`.
[NAME-04; CD-66]

---

## Entry 12. §22.8 Core primitives

### Preamble and rules 1 to 6

*Was*: rules 1 to 6 read the position a primitive may stand in from the namespace that declares it (`std::core`,
`::solve`, `::analog`, `::structure`).

*Reads*: the opening paragraph reads: "The core primitives of §14 are declared in `std::core`, file `core.msl`, and re-exported
by the prelude with the enum `Analysis` ... Only the simulator can give their value or their body, so each is `extern
"intrinsic"`, and its declaration is its signature with the **stage** of each argument and of its result (§14, P4.5)." Rules 1
to 6 are replaced by:

1. An intrinsic item states its contract in one attribute, `#[stage(S)]`: on the item the stage of its result (left out, the
   latest stage of its arguments), on a parameter the latest stage that argument admits, with the code of T1. The stage is the
   one of the order `const` < `param` < `analysis` < `discrete` < `solve` < `continuous` < `linearized` (§3 rule 0). [STAGE-04;
   CD-74]
2. A call stands where its stage fits the position (T1): `now()` reads at most the position that admits `solve`, a probe where
   `continuous` is admitted, `ddx` in `analog` alone. The namespaces `solve`, `analog` and `structure` are kept as names and
   mean nothing: the modules `ddt`, `delay`, `limit`, `noise`, `convolve` and `last_accepted` are placed where instances go, and
   a placement in a `fn`, a closure or a reaction body is `E0350` (T1 rows 22 and 24), in a const context `E0352`. [STAGE-03,
   STAGE-04]
3. `cross`, `at` and `settle` have an `Event` result and stand in an event position only (§13). The event of the settle phase is
   the call `settle()`; the bare name is the function. [NAME-11]
4. The second argument of `ddx` is a `Probe`: `std` declares the trait, and the engine gives it to a probe call of a potential or a
   flow of a branch of the module (§14.2.2) and to nothing else. A probe call checked against a `P: Probe` bound is the reference
   to the branch it names; anywhere else it is its `f64` value (P1.4). [NAME-03]
5. The argument of `analysis` is a variant of `Analysis`, written with its enum (`Analysis::Dc`). `Static` is no analysis: the
   equilibrium solve is `is_static()`.

### §22.8.1 `std::core`, declarations

The primitive types are intrinsic structs of `std::core`, with no fields (no struct expression makes one, `E0186`):

```rust
/// `bool`, `str` and `Event`: the types the engine alone lays out.
pub extern "intrinsic" struct bool;
pub extern "intrinsic" struct str;
pub extern "intrinsic" struct Event;

/// `UInt<N>`, `Int<N>` and `Float<N>`: the numbers of `N` bits. The header of `UInt` names itself: `usize` is `UInt<64>`.
pub extern "intrinsic" struct UInt<const N: usize>;
pub extern "intrinsic" struct Int<const N: usize>;
pub extern "intrinsic" struct Float<const N: usize>;
```

`uN`, `iN`, `fN`, `usize` and `isize` are names the prelude answers for every `N` (`u8` is `UInt<8>`): a family of prelude names,
not of tokens, shadowed like every prelude name. [NAME-02; CD-27]

The traits of natures and carriers:

```rust
/// A declared nature (§4): every `nature` declaration implements it.
pub extern "intrinsic" trait Nature {}
/// A nature with a discrete value `V` (the `value: V` of its declaration).
pub extern "intrinsic" trait Discrete<V> {}
/// A nature with a flow (the `flow` of its declaration).
pub extern "intrinsic" trait Conservative {}

/// The history of a carrier: `changed()` and `prev()` (§5.3).
pub trait Changes<V> {
    /// The event of a change of the carrier.
    fn changed(self) -> Event;
    /// The value before the latest change.
    fn prev(self) -> V;
}
/// The drives of a resolved carrier (§5.2).
pub trait Shared<V> {
    /// The value the other drivers give.
    fn others(self) -> V;
}
/// The current into a port.
pub trait Conserved {
    /// The flow into the port.
    fn inflow(self) -> f64;
}

impl<V, N: Discrete<V>>      Changes<V> for N { extern "intrinsic" fn changed(self) -> Event; extern "intrinsic" fn prev(self) -> V; }
impl<X, V, N: Resolve<X, V>> Shared<V>  for N { extern "intrinsic" fn others(self) -> V; }
impl<N: Conservative>        Conserved  for N { extern "intrinsic" fn inflow(self) -> f64; }
```

The impls of the three carrier traits are found by the lookup of §3.7.8 and are written in `std` alone (`E0187` elsewhere). A
receiver with no impl keeps its code: `E0230` (`changed`, `prev` on a node), `E0224` (`others` on a one-driver carrier),
`E0243` (`inflow()` needs a port), `E0211` (any of them on an array of carriers or a bundle). The engine gives the impl of
`Changes<V>` to a param name (§5.3.1) and to a field or element of a discrete carrier. [NAME-04; CD-2, CD-66]

The functions and modules, with their stages (the namespace modules `solve`, `analog` and `structure` go; the items are
declared at the top of `core.msl`):

```rust
/// `Some` of the run's temperature in kelvin when the run set it, else `None` (§14.4).
#[stage(analysis)] pub extern "intrinsic" fn temperature() -> f64?;

/// `Some` of the session parameter `name` when the run gave it, else `None` (§14.4.6).
#[stage(analysis)] pub extern "intrinsic" fn simparam(#[stage(const)] name: str) -> f64?;

/// Whether the analysis is of the kind `kind` (§11.1.1).
#[stage(analysis)] pub extern "intrinsic" fn analysis(kind: Analysis) -> bool;

/// The located event: fires when `e` goes from `<= 0` to `> 0` between two successive solutions; `ttol` and `etol` are `param`
/// values (T1 row 17, D-3).
pub extern "intrinsic" module cross(e: f64, #[stage(param)] ttol: f64?, #[stage(param)] etol: f64?) -> Event {}

/// The scheduled event: fires when time reaches `t`, a discrete expression (§13 rule 11, §14.9).
pub extern "intrinsic" module at(#[stage(discrete)] t: f64) -> Event {}

/// The event of the settle phase (§13 rule 17, §14.9).
pub extern "intrinsic" fn settle() -> Event;

/// The potential and the flow of a branch (§14.1).
#[stage(continuous)] pub extern "intrinsic" fn potential<N: Nature>(a: N, b: N?) -> f64;
#[stage(continuous)] pub extern "intrinsic" fn flow<N: Nature>(a: N, b: N?) -> f64;

/// What is fixed during one solve (§14.4).
#[stage(solve)] pub extern "intrinsic" fn now() -> f64;
#[stage(solve)] pub extern "intrinsic" fn freq() -> f64;
#[stage(solve)] pub extern "intrinsic" fn gmin() -> f64;
#[stage(solve)] pub extern "intrinsic" fn source_scale() -> f64;
#[stage(solve)] pub extern "intrinsic" fn is_static() -> bool;

/// The partial derivative of `e` with respect to the branch quantity `probe` reads (§14.2), the small-signal stimulus
/// (§14.3) and the step bound (§14.10): the stage of the `analog` block.
#[stage(linearized)] pub extern "intrinsic" fn ddx<P: Probe>(e: f64, probe: P) -> f64;
#[stage(linearized)] pub extern "intrinsic" fn ac_stim(mag: f64, phase: f64?) -> f64;
#[stage(linearized)] pub extern "intrinsic" fn bound_step(dt: f64);

/// The core modules with state the solver reads; their other inputs admit `continuous` (T1 row 20) (§14.5 to §14.8, §14.14).
pub extern "intrinsic" module ddt(x: f64, #[stage(analysis)] abstol: f64?) -> f64 {}
pub extern "intrinsic" module delay(x: f64, td: f64, #[stage(analysis)] max: f64?) -> f64 {}
pub extern "intrinsic" module limit<F: Fn(f64, f64) -> f64>(x: f64, f: F, seed: f64?) -> f64 {}
pub extern "intrinsic" module noise(psd: f64, #[stage(const)] name: str?) -> f64 {}
pub extern "intrinsic" module convolve<K: Fn(f64) -> f64, R: Fn(f64) -> (f64, f64)>(
    x: f64,
    #[stage(analysis)] second_integral: K,
    #[stage(analysis)] steady: f64,
    #[stage(analysis)] response: R,
    #[stage(analysis)] reltol: f64?,
    #[stage(analysis)] abstol: f64?,
) -> f64 {}

/// The value `x` had at the last accepted time point (§14.15): `None` where no time point precedes. The result is at stage
/// `solve`, so it has no direct dependence on `x` (§8.3.5), and its tangent is 0.
#[stage(solve)] pub extern "intrinsic" module last_accepted(x: f64) -> f64? {}
```

(The stages written are those of T1 and of P4.5's examples; the exact attribute of each argument of `ddt`, `delay`, `noise`
and `limit` is T1 row 15, 19 and 20. The text of `§14` and `§22.8` agree by T21's review.) [STAGE-04; POS-03, D-3, SM-18]

### §22.8.5 (new) `last_accepted`

`last_accepted(x)` gives the value `x` had at the last accepted time point of a transient. It is declared in `std::core` as the
intrinsic module above, with `#[stage(solve)]` on its result, its input admitting at most `continuous` (T1 row 20). A module,
because it keeps state between time points as `delay` does; an `f64?`, because "no previous point" is a value a model branches
on, as `c · v` for the first step of a Meyer charge. [SM-18 AC 1; SC-21, D-19]

1. In an analysis with no time (`op`, `dc`, `ac`, `noise`, `sens`) and at the operating point of a transient, the result is
   `None`. [SM-18 AC 2]
2. When a transient solves its time point `n >= 1`, the result is `Some` of the value `x` had at the last solution of point
   `n - 1`, the operating point being point 0: the first step reads the DC solution. [SM-18 AC 3]
3. The value changes at the acceptance of a solution and nowhere else. A rejected step, a retaken step and the internal TR stage
   of TR-BDF2 leave it at the last accepted value, and reading it makes no jump and restarts nothing (§15.2). The solver keeps
   it as a term of its own kind (ABI §6.1, Annex C). [SM-18 AC 4; D-19, R-17]
4. The tangent of an expression that reads `last_accepted(x)` is 0 against every leaf, and the result has no direct dependence
   on `x` (§8.3.5), so `let q = charge(last_accepted(q), ..);` is legal feedback. [SM-18 AC 5]
5. The sensitivity of `last_accepted(x)` to a param, along a transient (§23.3), is that of `x` at the previous accepted point,
   as for the history of a `delay` term. [SM-18 AC 6]
6. A `linearized` input is `E0450`; placed in a reaction body or a `fn` the module is `E0350`. No code is new. [SM-18 AC 7]

| Result | Equilibrium solve | Transient step | Jump solve | Small-signal sweep |
| --- | --- | --- | --- | --- |
| `last_accepted(x)` | `None` | `Some(x` at the last accepted point`)`, `None` at point 0 | as the step of the point it lies in | `None` |

(The jump-solve column is this draft's reading: a jump solve lies inside the instant of a time point and accepts nothing, so
it reads what the step of that point reads. §14.15 and the review T21 confirm it.)

```rust,fragment
let q = if last_accepted(q).is_some() { last_accepted(q).unwrap() + (v - v_prev) * (c + c_prev) / 2.0 } else { c * v };
```

---

## Entry 13. §22.10, the iterator paragraph (`part_vii_stdlib.md:2518`)

The doc comment of `impl<T> Iterator<T>` and the paragraph that opens §22.10 say that `and_then` alone wants a closure literal.
Both are rewritten: `and_then` takes any `Fn` value, as `map` and `then` do. [NAME-09 AC 2; ELAB-06 AC 5; P1.14]

*Was* (the doc comment): "... a closure literal argument is inlined, any other argument (a function's name, a closure
variable) is called as a function value, except for `and_then`, which wants a closure literal."

*Reads*: "... a closure literal argument is inlined, any other argument (a function's name, a closure variable) is called as a
function value."

*Was* (the opening paragraph, last sentence): "... `and_then` alone wants a closure literal, because a function whose result is
an `Option` is no value."

*Reads*: the sentence goes: a function whose result is an `Option` is a value like any, with the type `fn(..) -> T?`.

The same two sentences of the paragraph of §22.11 go (entry 14). `sum` is bounded by `Add` and `Zero` (`fn sum(self) -> T where T:
Add + Zero`); `fold` types its accumulator by the expected type (P5.2); `zip` takes any `IntoIterator<T>`; `rev` is declared on
the trait the reversible sources implement. The note "The elements added with `+` from zero; `T` is an integer or a float type"
becomes "The elements added with `+` from `T::ZERO`; `T: Add + Zero`". [NAME-09 AC 2; P1.14]

---

## Entry 14. §22.11 `Option`

*Was*: the opening paragraph says the core gives `Option` its layout, and the methods of H.4 are `extern "intrinsic"` methods
of `impl<T> Option<T>`.

*Reads*: "The optional value is an ordinary enum of `std::option`, file `option.msl`, with `#[derive(..)]` like any enum; the
prelude re-exports it and its two variants, so `Some(x)` and `None` are written bare. No rule of the compiler, the checker, the
elaborator or the transpiler names `Option`. `T?` is its type in every type position (§1.2.8, Appendix B); `?` (§1.8.14),
a trailing parameter left out (§3.2.2) and the implicit `Some` of an argument (§3.2.3) are the traits `Try`, `Omittable` and
`Lift` of §22.7, implemented here; a model's own `Option` is another enum with none of them. Its layout is the layout of every
enum with a payload (§2): one tag level, true for `Some`, then `T`. The methods of H.4 are written in MSL in the same file,
found by the ordinary method lookup." [NAME-13 AC 1 to 3; A3, CD-92]

```rust
/// A value of type `T` or none (§3.3), written `T?`. The enum is ordinary: its tag and its layout are those of §2's rule for an enum.
#[derive(Repr, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Option<T> {
    /// No value.
    None,
    /// A value of type `T`.
    Some(T),
}

impl<T> Default for Option<T> {
    /// `None`: the value a carrier of type `T?` starts at.
    fn default() -> T? { None }
}

/// `?` on an option (§1.8.14): continue with the payload, or return `None`.
impl<T, U> Try<T, U?> for T? {
    fn branch(self) -> ControlFlow<T, U?> {
        match self {
            Some(v) => ControlFlow::Continue(v),
            None => ControlFlow::Break(None),
        }
    }
}

/// A parameter of type `T?` may be left out (§3.2.2).
impl<T> Omittable for T? {
    fn omitted() -> T? { None }
}

/// The implicit `Some` of an argument (§3.2.3).
impl<T> Lift<T> for T? {
    fn lift(x: T) -> T? { Some(x) }
}

/// The methods of `Option` (Appendix H.4).
impl<T> Option<T> {
    /// Whether the value is a `Some`.
    pub fn is_some(self) -> bool {
        match self { Some(_) => true, None => false }
    }

    /// Whether the value is `None`.
    pub fn is_none(self) -> bool {
        match self { Some(_) => false, None => true }
    }

    /// The payload of a `Some`; panics on `None` (§1 rule 11). MSL has no text that panics, so the body is the engine's.
    pub extern "intrinsic" fn unwrap(self) -> T;

    /// The payload of a `Some`, `d` on `None`; `d` is always evaluated.
    pub fn unwrap_or(self, d: T) -> T {
        match self { Some(v) => v, None => d }
    }

    /// The payload of a `Some`, `f()` on `None`; `f` is called only then.
    pub fn unwrap_or_else<F: Fn() -> T>(self, f: F) -> T {
        match self { Some(v) => v, None => f() }
    }

    /// `Some(f(v))` for `Some(v)`, `None` for `None`.
    pub fn map<U, F: Fn(T) -> U>(self, f: F) -> U? {
        match self { Some(v) => Some(f(v)), None => None }
    }

    /// `f(v)` for `Some(v)`, `None` for `None`.
    pub fn and_then<U, F: Fn(T) -> U?>(self, f: F) -> U? {
        match self { Some(v) => f(v), None => None }
    }

    /// The value when it is a `Some`, `o` otherwise.
    pub fn or(self, o: T?) -> T? {
        match self { Some(v) => Some(v), None => o }
    }
}
```

1. `Option::expect` leaves `std`: a call is `E0161` (CHK-01 AC 6); `unwrap` stays. [CHK-01 AC 6; CD-92]
2. `Option<u8>` is ordered by the derive (`None` below every `Some`); `Option<bool>` is not, because `bool` has no
   `PartialOrd`. `() == ()` holds. [NAME-08; CD-16]
3. `Option` carries `RecordValue` and `TableRow` by the structural impls of P1.4 (a record field or a table cell of type `T?`
   whose `T` has them), not by a rule that names it. [NAME-03]
4. `x as T?` is `(x as T)?`. The POM keeps `T?` as written. [NAME-13 AC 3, 4]
5. The closure of `map` and `and_then` is any `Fn` value; the sentence "a closure literal is inlined and a function's name or
   a closure variable is called as a value, except in `and_then`, which wants a literal" loses its exception (entry 13).
   [ELAB-06 AC 5]
