# Amendment draft: Part II (carriers)

**Status**: draft of phase 0b (T6), read by the review of T21 against the design. Nothing here is in `docs/spec/` yet.
**Target**: `docs/spec/part_ii_carriers.md`. Each entry is the text of the section as it will read; "replaces" names the sentence that
goes, and a section not mentioned keeps its text. Citations, `P1` to `P5`, `T1` to `T3`, "exception n" and the phase that moves each
entry into `docs/spec/` are those of `principles.md` (T4) and of the design's "Spec amendment plan" (phase 4 for §4 rule 11, the
per-method lists and `gnd`; phase 8 for §5.2 and §7 rule 10; phase 6 for §7 rule 9; phase 0 for the §7 production). `Option` types are
written `T?`.

---

## §4 Natures

**§4 rule 11** (replaces) **`Nature`** is an intrinsic trait of `std::core` (P1.2), bounded by nothing, that every `nature`
declaration implements (P1.4: `Nature`, and by what the nature declares `Discrete<V>` for a `value: V` and `Conservative` for a
`flow`, are impls the engine gives because no MSL text can write them, exception 6). A module or function generic over `N: Nature`
is checked **at each instantiation**, for probes and for carrier methods: a probe of a field that `N` does not declare is an error
there (`E0206`), and `changed`, `prev`, `others` and `inflow` are looked up on a value whose type is `N` when `N` is known, not in
the generic definition. This is **exception** 10: every other generic is checked in its definition. [NAME-04, NAME-01; CD-2, CD-66,
CD-74, exception 10]

> **Superseded by amendment A4** (T464): this rule 11 states exception 10, which A4 deleted, and `E0206`, which A4 retired. It is
> not landed: T120 leaves today's rule 11 in place, and T475 lands the rule of `a4-devices-and-instances.md` 11.34 and 11.35 (a
> generic over a nature is checked in its definition, by its bounds). Rule 13 below, landed by T25, is rewritten by 11.34 (T474).

**§4 rule 13** (adds, the statement of exception 2) The two notions of "the same nature" are the two halves of this rule: discrete
natures connect by name, continuous natures by the names of their quantities. This is **exception** 2; no principle absorbs it,
because it is a definition of which carriers connect. [EXC-01; exception 2]

## §5 Discrete carriers

### §5.1 Declaring and reading

**§5.1.5** (replaces) The initial value `= expr` has the nature's `value` type, or for an array an array of it. It is an expression
of stage at most `param` (T1 row 10): it reads params and constants, no carrier and no probe (`E0210`), and an `analysis`-stage read
(`temperature()`, `simparam(..)`) is `E0323`. A carrier with no initial value starts at `Default::default()` of its value type
([§3.3.4](part_i_values.md#33-uncertainty-and-absence)), as T2 states per declaration. A type without `Default` requires the
initial value (`E0187`), except for what §3.3.4 excepts. An initial value written with a `where` is checked as §5.1.8 says. [POS-02,
OWN-02; T1, T2, CD-87, CD-126, SC-2]

**§5.1.7** (replaces) `changed`, `prev` and `others` are the functions of the intrinsic traits `Changes<V>` and `Shared<V>` of
`std::core` (P1.5) and apply to **one carrier**, a param name or a field or element of a carrier. On an array of carriers and on a
bundle they are written on an element or a field: `lines[k].changed()`; applied to the array or the bundle itself they are `E0211`.
Two receivers are not a nature type, so the engine gives their impl of `Changes<V>`: a param name (§5.3.1) and a field or element of a
discrete carrier. [NAME-04; CD-66]

**§5.1.8** (new, T1 row 11) A signal may carry a `where`: `signal code: Bit<u8> = 0 where code <= 168;`. It is a `bool` expression of
stage `param`: it reads the committed value and what a param `where` reads (`E0318` when it reads later). It is checked at **each
commit** to the carrier, in the run, and a commit that makes it false is `E0231`; a false initial value is `E0231` at elaboration.
After a host `set` of a param the `where` reads, the first commit of the analysis is checked like any commit. [CHK-01; CD-13, CD-86,
SC-4, D-8]

**Errors** (rows) `E0210` loses the `analysis`-stage read, which is `E0323` (T1 row 10). `E0211` is used as written: a carrier method
applied to an array of carriers or to a bundle. `E0231` (new): the `where` of a signal is false at a commit (run) or for its initial
value (elaboration). [CODE-01, CHK-01]

### §5.2 Drives

The paragraph that defines a drive stays. It gains: **T2 is the table of who drives and of what `= expr` means**, and the rules below
state its rows one by one.

**§5.2.1** (adds) The drive of a one-driver carrier is the declaring module's, or the instance's when the carrier is handed to an
`out` port (T2, row 2). A second drive is `E0220`, naming the nature and `Resolve`. [OWN-01; CD-58]

**§5.2.3** (replaces) `= expr` on a signal or an `out` port is the first commit of the declaring module's drive
([§16](part_v_execution.md#16-the-operating-point) step 2); on a resolved carrier it is the first commit of the declarer's drive,
of type `X`. A carrier's initial value is given once, by its driver. For a top-level `in` port the value is the order of
[§23.1](part_viii_host.md#231-testbenches) rule 9 (T2, row 4); for an `in` port that an instance connects, §8.1.7 says what its
`= value` becomes (`W0301`). A resolved carrier whose declarer holds no drive needs no initial value: its value is `resolve` of its drives. [OWN-01, OWN-02; CD-126, SC-2, D-11]

**§5.2.4** (replaces the last sentence) An element of an array of carriers is one carrier for this rule only when written as the
array; a definition, a commit, an initial value and a connection of an array of carriers are those of **each element** (T2). [OWN-01]

**§5.2.6** (replaces) When a module passes a one-driver carrier it declares to an `out` port of an instance, the instance holds the
drive: the declaring module then holds none, and its `signal` **MUST NOT** have an initial value (`E0223`, the code of an initial
value given by a module that does not hold the drive, or given twice). An array of carriers is judged per element: the instance holds
the drive of the elements handed to it only, so an initial value is the value of the elements no `out` port holds, and is `E0223`
only once every element is handed. [OWN-02; CD-58]

**§5.2.7** (replaces) `s.others()` is the function of `Shared<V>` and applies to a **resolved carrier** (the nature has an
`impl Resolve<X, V>`): `impl<X, V, N: Resolve<X, V>> Shared<V> for N`. It gives a `V`. On a one-driver carrier there is no impl and the
call is `E0224`. [NAME-04; CD-66]

**§5.2.8** (replaces) A one-driver carrier with no drive is allowed. It holds its initial value in every analysis; its value type
implements `Default` or it is `E0187` (T2: "the drive starts at the `Default` of the driven type, else `E0187`"). [OWN-02]

**§5.2.12** (replaces) A drive with no `= expr` starts at `Default::default()` of the driven type; a type without it is `E0187` (§5.1
errors). A resolved carrier has one drive per module that can name it, and **each drive starts at the `Default` of its driven type**,
which is the type that drive's impl of `Resolve` accepts (§5.2.15); a module that holds no drive gives none and needs none (§5.2.3).
It is a drive from `(0, 0)` on, and `resolve` receives it. A module that never writes a carrier has no drive of it. [OWN-02; T2,
CD-7, CD-32]

**Errors** (rows) `E0220` to `E0225` are used as written, with these changes: `E0223` is "an initial value given by a module that does
not hold the drive, or given twice: for an array, over every element handed to `out` ports"; `E0224` is "`others()` on a one-driver
carrier, there being no impl of `Shared`"; `E0225`'s message names both modules and both types. §8.1.7: a connected `in` port discards its `= value`
(`W0301`). [CODE-01, OWN-02]

### §5.3 History

**§5.3.1** (replaces) `changed()` and `prev()` are the functions of `Changes<V>` and apply to a discrete carrier and to a param (the
engine's impl for a param name, P1.5). On a param, a change is a host `set` ([§9](part_iii_structure.md#9-quantities)). [NAME-04]

**§5.3.2** (replaces) A node has no `prev()` and no `changed()`: the nature of a node has no `Discrete<V>`, so there is no impl, and
the call is `E0230`. A value one step ago would depend on the step size. [NAME-04; CD-66]

**§5.3.8** (adds) At `(0, 0)` the first commit is a change, but `rise()` and `fall()` do not fire: a carrier that starts high has not
risen at `(0, 0)`. This is one of the definitions kept as definitions (item 9). [EX-S-55]

**Errors** (row) `E0230`: `prev()` or `changed()` on a node, or on anything whose nature has no `Discrete<V>` (the receiver has no impl
of `Changes<V>`). [CODE-01, NAME-04]

## §6 Continuous carriers

**§6 rule 1** (replaces) **`gnd`** is a **contextual keyword** (Appendix A): the literal of the reference node of every continuous
nature, wherever a value name is read. It is not a global net: a model reaches any other node only through its ports. No item and no
binding of a value takes the name: an item of any kind (a `mod` included), a port, a signal, a `let`, a param, a function or closure
parameter, a loop variable and a pattern binding named `gnd` are `E0457`. A field and an enum variant named `gnd` stay legal: they
are read after `.` or `::`, never as a value name. This is **exception** 13. [NAME-05; SC-9, CD-56, CD-60]

**§6 rule 10** (replaces) `inflow()` is the function of `Conserved` (P1.5) and applies to a port of a nature with `flow`
(`impl<N: Conservative> Conserved for N`): on anything that is not a port, the call is `E0243`, the one condition of a carrier method
that its trait bound cannot state (**exception** 9). `flow` and its alias apply to a nature with `flow`. [NAME-04; CD-2, exception 9]

**§6 rule 11** (replaces) `gnd` is a contextual keyword (§6 rule 1). It may be passed as a connection and named in a branch. It has no
initial value, no flow probe of its own and no `inflow()`. [NAME-05; CD-56]

**Resolution** (replaces the Resolution that names `gnd`, `Nature` and `str` as core names) `gnd` is the one name the language
reserves in the name space of values; `Nature` and `str` are declarations of `std` (§3.4.2), and a model may shadow them like any
prelude name. `E0457` keeps its number; its row loses `Nature` and `str` and gains the bindings. [NAME-05, NAME-01; SC-9, CD-60]

**§6 rule 5** (adds the statement of exception 9) `p.inflow()` is the total flow of all this module's branches at `p`; it needs a
port (`E0243`): this is **exception** 9. [EXC-01]

**Errors** (rows) `E0243` is used as written. §14 rule 1: an item or a binding of a value named `gnd` (`E0457`; Part IV's table
holds the row, whose set changes as the code map says). [CODE-01; SC-9]

## §7 Bundles

**The production** (replaces; SC-10) `struct_field ::= attrs 'pub'? dir? IDENT ':' ( type | sigtype ) ( '=' expr )?`, copied from
Appendix B.3: `= expr` on an `in` or `out` carrier field only (rule 10). [SC-10, OWN-02]

**§7 rule 9** (replaces) A **bundle is a reference**, an elaboration value (P2.1): it is not carried, committed or stored where a `Repr`
value is required (`E0112`), and it does not implement `Repr`. A param of bundle type is a bound param value of T1 row 8, whose
content stage must be at most `param`, so a bundle is no param value (`E0321`): a bundle is passed by a port (P2.10). A bundle is a
function parameter and a function result as any reference is; an operand of an operator reads its value (P2.8), and a bundle has none,
so it is `E0264` there. A bundle is not the type argument of a nature. [ELAB-01, ELAB-09; CD-76, CD-102]

**§7 rule 10** (replaces the last two sentences, T2) A bundle signal or port has no initial value: **`= expr` on a bundle port is
`E0264`** (T2, row 7). A field's initial value comes from its driver ([§5.2.3](#52-drives)), or from the field's own declaration: an
`in` or `out` carrier field may carry `= value` after its type, `out valid: Bit = false`, `in ready: Bit = false`. It is the initial
value of the carrier the field becomes on the side that drives it: the producer's port leaf for an `out` field, the `flip`
consumer's port leaf for an `in` field, and a bundle signal's leaf for either. The leaf on the reading side is an input and takes
none. The value is the field declaration's, not the port's. A field of a value `struct`, a nested bundle field and a field with no
direction take none (`E0261`). A side that commits a field it drives needs one, as it needs one on any `out` port of a type with no
`Default` (`E0187`, whose help names the field with the direction its `struct` writes). On the connection of a bundle, the initial
value of a field follows the rule of its carrier (T2, rows 2 to 4). [OWN-02; T2, CD-32, CD-126, SC-10]

**§7 rule 13** (replaces) A function takes a bundle as a reference (§3 rule 7). Through it every field is read-only, whatever the
view. [ELAB-07]

**Errors** (row) `E0264`: a bundle given an initial value, a bundle used where a value of a `Repr` type stands (an operand, a
param, a carried or committed value). [CODE-01; T2, P2.9]

## The rows T2 states that sit in Part III's tables

`E0338` is Part III's row, unchanged (`part_iii_structure.md`, §8.2 errors). `E0223` and `E0231` above. The row `E0311` (an `= expr` on a port of a
continuous nature or a value input, T2 row 6) is in `part_iii_structure.md` (T7). [CODE-01, OWN-02]

---

## What this draft could not settle (for the review, T21)

Rulings of the review (T21): 1, §8.1.7 states the `in` port's `W0301` once and §5.2.3 cites it; 2, the `E0338` row stays in Part III
alone; 3, the literal reading of P2.10 stands: a param of a bundle type is legal as a type and refused at any value that binds it
(`E0321`, a default included). See `review.md`.

1. **§5.2.3, an `in` port connected by an instance.** The design (T2, row 4) says "a connection gives the value and the `= value`
   is discarded, with the warning `W0301`". The draft states it in §5.2.3; Part III §8.1.7 states the port side (T7). The two must
   say it once each, from the same row.
2. **`E0338` sits in Part III's error table** but the task names it for this file; the review may move the row to
   `part_iii_structure.md` and keep a cross reference here.
3. **§7 rule 9, "a bundle is no param value (`E0321`)".** Follows from P2.10 ("a reference is no param value"); the old rule said a
   bundle may not be a param type at all. The draft reads P2.10 literally: the param is legal as a type and refused at its bound
   value. Whether a param of bundle type with a default is refused at its declaration (T1 row 7, `E0321`) is the same code.
