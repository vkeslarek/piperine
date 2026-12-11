# Amendment draft: Part III (structure)

**Status**: draft of phase 0b (T7), read by the review of T21 against the design. Nothing here is in `docs/spec/` yet.
**Target**: `docs/spec/part_iii_structure.md`. Each entry is the text of the section as it will read; "replaces" names the sentence that
goes, and a section not mentioned keeps its text. Citations, `P1` to `P5`, `T1` to `T3`, "exception n" and the phase that moves each
entry into `docs/spec/` (see **Lands in** below) are those of
`principles.md` (T4) and of the design's "Spec amendment plan". `Option` types are written `T?`.
**Lands in** (rewritten by the fix of phase 0, round 3, R3-4: each section lands with the task that changes the code it states; the one list, row by row, is `compat/draft-receivers.md`): phase 0, T26 (§8 rule 6, §8.3.2, `E0353`); T57 (§8.3's instance with a value input); T63 and T287 (§8.1.19); T103 (§8.3.5 and §8.3.6 on `last_accepted`); T121 (§8.1.18, §8.3.7); T204 (§8.1.2, §8.1.21, §8.2.5, §8.3.4 and the stage words); T234 (§8.2.12, §8.2.14, §8.3.14, §8.4.1, §8.4.6); T308 (§8.2.7, §8.3.3, §8.3.6, §8.3.12, the heads of §8.4 and §8.6, §8.4.4, §8.6.1 to §8.6.11); T331 (§8.1.1, §8.1.7, §8.1.17, §8.2.10); T363 (`W0301`); T435 (the `Dram1T1C` declaration).

---

## §8 Modules

**§8 rule 6** (replaces; SC-11) The behavior blocks of a module are not an `impl`; what they share is a named expression of the body
(§8.2). A module takes `impl` as [§3.1.4](part_i_values.md#31-impl) says, `impl Tr for M { .. }` and an inherent `impl M { .. }`, and
so does an alias (§8.6.2). [CALL-05; SC-11, CD-33]

## §8.1 Ports and params

**§8.1.1** (replaces) `where` is a `bool` expression over this param and the params declared earlier in the body (T1 row 9, stage
`param`): one that reads a later param, a carrier, a probe or anything later than `param` is `E0318`. It is checked at elaboration
(`E0317`) and on every host `set` (`E0802`). The host reads it as the param's bounds (§23.2). The `where` of a module, after its port
list, is the same position: a `bool` expression over const generics and params, `E0304` when it is not, false at elaboration `E0317`,
and false after a host `set` `E0802`. The `where` of a **signal** is a position of its own (T1 row 11): [§5.1.8](part_ii_carriers.md).
[CHK-01, POS-02; CD-13, CD-86, SC-4, F2]

**§8.1.2** (replaces) A param is **structural** when it is read in a position that admits only `const` (T1, the rows marked with a
dagger; the required class of P3.3): generation (§8.2.7), a const generic argument, an array length, an integer or float width, a
discriminant, the default of a later param (§8.1.16), the template at the head of a placement and every condition, index and call that
chooses structure (P2.4), the trip count of a loop whose body places or contributes (§8.3.4). Nothing else makes one structural: the
class of the conditional `if` reads this classification and does not feed it. One reader is not of this kind and is kept as today
(**exception** 11): a param that alone selects the kind of a branch is structural ([§11](part_iv_behavior.md#11-analog) rule 3). A
structural param is fixed at elaboration; a host `set` of it during a run is refused (§8.1.24). This sentence replaces the list of
readers. [STAGE-05, POS-01; CD-65, exception 11]

**§8.1.7** (replaces) `= expr` on a port is the first commit of this module's drive of that port (§5.2, T2). It is allowed on an
`out` port and on a port of a resolved nature, and it is an expression of stage `param` (T1 row 10) over constants, const generics and the module's params wherever the body
declares them, as the `where` of a module reads them (§8.1.1): `out q: Bit<T> = reset` with `reset: T;` in the body is legal (E.1).
`E0210` when it reads a carrier or a probe, `E0323` when it reads an `analysis`-stage function. On an `in` port it is the value used when no instance connects it,
which is the top; where an instance connects it, the connection gives the value and the `= value` is discarded, with the warning
`W0301`. `= expr` on a port of a continuous nature or on a value input is `E0311`; on a bundle port, `E0264`. [OWN-02; T2, CD-126, SC-2]

**§8.1.17** (replaces) A param with no default is **required**, except a param whose type implements `Omittable`
(P5.1), which is `Omittable::omitted()` when nothing binds it: `None` for `T?` and for `Option<T>`. Every instance and every template
**MUST** bind a required param (`E0319`). For the top module the host binds it. A param holds the last value that bound it, in the
order: default, an alias's block, the placement's block, the host. [OWN-02, CALL-01; CD-14, T2]

**§8.1.18** (replaces the second sentence) Params are bound in a block, `Name(ports) { name: value }`, under the one argument rule of
[§3.2](part_i_values.md#32-parameters-and-calls): a left-out optional param is `Omittable::omitted()`, and a value that does not unify
with its param's type and has a `Lift` is lifted (`Some` for a `T` given for a `T?`). A name **MUST** be a param of the module and
**MUST NOT** repeat (`E0320`). [CALL-01, CALL-05]

**§8.1.19** (replaces) A bound value is an expression over the parent's params, constants and const generics (T1 row 8, stage
`param`). A value later than `param` is `E0321`, and `E0323` when what it reads is an `analysis`-stage function. A bound value of an
elaboration-value type is legal when its content stage is at most `param`: a text, a template, a closure over params and constants; a
closure that probes and a reference are no param values (`E0321`), a reference being passed by a port (P2.10). The host cannot `set` a param of such a type: the metadata lists it as not settable and a `set` of it is `E0803` (§23.1 rule 7; D-15).
[POS-02, ELAB-09; SM-04, L87, L93, D-15]

**§8.1.21** (replaces) The environment functions of §14.4 whose stage is `analysis` or later **MUST NOT** appear in a position T1
bounds at `const` or `param`: the code is the position's (`E0188`, `E0321`, `E0323`). [POS-01, POS-02]

**Errors** (rows) `E0304`: the `where` after the port list is false, or is not a `bool` expression over const generics and params
(reworded). `E0311`: `= expr` on a port of a continuous nature or on a value input (§8.1.7); the row says "n/a" for the node. `E0318`:
a `where` that is not `bool`, or reads later than `param`; **gains the `where` of a signal**. `E0321`/`E0323` as above. `W0301` (new, a warning): an `in` port with `= value` that an instance connects; the connection gives the value, the `= value` is discarded, and the report names the port (T2) | elaboration. §23.1 rule 6: a host `set` that makes a `where` false (`E0802`). [CODE-01]

## §8.2 The body

**The discrete and the continuous expression** (replaces the paragraph that defines them) A definition, an anonymous definition and the
delay of an `after` are positions that admit the stage `discrete` at most (T1 rows 12 and 13). An expression of a later stage is the
code of the position (`E0336` in a definition, `E0316` at an `in` port), written there or reached through a `let`, a function or a
result: the message names the chain (P4.4). The words "discrete expression" and "continuous expression" survive only as a reading of
P4's order: *discrete* is the stage `discrete` or earlier; *continuous* is any later one. [STAGE-03; CD-20, CD-21, SC-13]

**§8.2.5** (replaces) A definition is recomputed only when a carrier or param it reads changes. Its expression and its delay admit at
most the stage `discrete` (T1 row 12): no probe, no `now()`, `freq()`, `gmin()`, `source_scale()`, `is_static()` or
`last_accepted(..)`, directly or through a `let`, a function or a result (`E0336`). It **MAY** read `temperature()`, `simparam(..)` and
`analysis(..)`, whose stage is `analysis`. An analog value is sampled in a reaction (§12.1). The four restatements of this rule (the
paragraph above, §8.1.12, §8.3.4's table and §8.3.9) state the same row of T1 and add nothing to it. [STAGE-03, POS-03; CD-20, CD-21]

**§8.2.7** (replaces the last two sentences and adds) **Generation** is `for` and `if` at the statement level of a body or a `digital`
block. It runs at elaboration; it is the rule of P3.7 in a position that requires a `const` condition (T1 row 3): a range or condition
that is not `const` is `E0340`, and no separate construct stands for it. A module **MAY** place itself under an `if`; elaboration
unrolls it. A recursion whose depth is not `const` and whose body makes structure is `E0126`; a nesting of instances beyond the limit of
Appendix C.2 is `E0341`. **Generated arrays**: an item declared under a generation `for` is an array keyed by iteration
(`for k in 0..3 { pub signal q: Bit; }` declares `q[0..3]`), and the parent reaches `m.q[1]`; an inner `if` that elaborates the item for
some iterations only leaves **gaps**: the array holds an element for those iterations alone. An index known at elaboration that names a
gap or lies outside the array is `E0342`; an index known only in the run is a panic of the run, `E0105`. [EVAL-06, GEN-01; CD-3, CD-63,
CD-84, L76, L94]

**§8.2.10** (replaces the table; T2) The target `place` of a definition or a commit **MUST** name a discrete carrier, or an element or
field of one, that this module may drive. **T2 is the one table** of what a module drives and of what `= expr` means on each
declaration; the rows below are its "who drives" column, per target:

| Target | A definition or commit by module `M` |
| --- | --- |
| a discrete signal declared in `M` | allowed (`M` holds the drive unless it hands the carrier to an `out` port, whose instance then holds it) |
| an `out` port of `M`; a bundle field `M` produces (§7) | allowed |
| a port or signal of a resolved nature that `M` sees, a `pub` one of its instances included | allowed: `M` holds its own drive, one per module that can name it |
| an `in` port of `M`; a bundle field `M` consumes | `E0222` |
| a one-driver carrier of an instance of `M`, `pub` or not | `E0222`: a parent never writes a child's drive |
| a carrier already handed to an instance's `out` port (§8.1.11) | `E0220` (a second drive) |
| a node, a param, a value input, a `let` name | `E0222` |

A definition, a commit, an initial value and a connection of an array of carriers are those of each element. [OWN-01, OWN-02; T2,
CD-7, CD-32, CD-58]

**§8.2.12** (replaces the second sentence) A body `let` names an expression of the module: **a named value**, evaluated once in each
context that reads it, whose every read in that context is the same value (§8.2.27). It is not a local and not a place (§1.5.12):
assigning it is `E0183`. A local is declared by a `let` inside a block or a function. Which body and `analog` `let`s the host reads by path, and how a shadowing `let` is listed, is
[§21](part_vi_io.md#21-metadata) rule 5. [SM-03, ELAB-06;
H4, D-14]

**§8.2.14** (replaces) A `let` whose expression is the placement of a module **names the instance**, whether the module has a result
or not and whether it has a value input or not (§8.3.3, SM-11): `let v1 = VoltageSource { dc: Some(1.0) }(a, gnd, None);` names the
instance `v1`. Its pattern **MUST** be an identifier. For a module with no result, the name is then used only as the head of `inst.name`
(§8.2.8); for a module with a result, the name reads the result (P5.4) and member access applies to that value. The name is the
instance's path component, which the host reads (§21). [CALL-03, SM-11; CD-11, P5.3]

**Errors** (rows) `E0336`: a definition, its delay or an anonymous definition reads a stage later than `discrete` (T1 row 12), written
or reached through a function, a `let` or a result. `E0338`: unchanged. `E0340`: a generation range or condition is not `const`.
`E0341`: **defined** as the instance-depth limit of Appendix C.2. `E0342`: a reference to an item whose generation arm was not
elaborated, a gap, or an index outside a generated array known at elaboration (§8.2.7). `E0343`: `inst.name` or a path
`a.b[i].c` names an item that is not `pub`; a path that names no item is `E0161` (GEN-02 AC 2). [CODE-01, GEN-01, GEN-02]

## §8.3 Instances inside expressions

**The head** (adds) **A placement is an instance**: `M(conns) { block }` creates one instance of `M` wherever it is written and
elaborated, as a statement, bound by a `let`, or inside an expression (P5.3). **An instance with a value input is named like any
other** (SM-11): bound by a `let` it has the `let`'s name, and `i(v1)` and `v1.dc` are read and swept by the host as for a module with
no value input; whatever an implementation fuses (Appendix C), the path and the branch currents of the instance are kept in the
metadata, and the host is never answered `E0801` for them. [CALL-03, SM-11; CD-11, D-20]

**§8.3.1** (replaces the second sentence) A value input is a connection: the instance reads the argument expression in the placer, at
the stage T1 gives it (T1 row 20), and the expression is **read where the instance reads it** and differentiated as written. A flow
probe is a legal value input (`BehavioralVoltageSource { }(out, gnd, 2000.0 * i(vin, mid))`), and `ac` linearizes the source in the
sensed flow. [CALL-04, SM-10; P5.4, P3.9]

**§8.3.2** (adds) The result is a **named value**: the placer may read it any number of times and every read is the same value. [CALL-04,
SM-02]

**§8.3.3** (replaces) **Every placement is one instance**, per elaborated copy of the enclosing module and per unrolled iteration. A
body **MAY** name one, `let acc = idt(v(a));`; then `acc` reads its result in every block, and every read is the same instance. A
placement not bound by a `let` is **anonymous**: its path component is `<module>#[<k>]`, spelled and numbered as
[§21](part_vi_io.md#21-metadata) rule 3 says. The host reads it under that path; a model that wants to name it binds it by a `let`. Two placements with equal arguments are two
instances. [CALL-03, GEN-03; CD-11, CD-120, D-4]

**§8.3.4** (replaces the table; the table is T1) **Where.** A placement is a call of a module and is checked where it is written, by
T1: the row of a position says whether it **places** and the code when it does not.

| Position (T1 row) | Placement | Code |
| --- | --- | --- |
| a body `let` (20) | yes | |
| a definition, an anonymous definition (12) | yes | the result admits at most `discrete` (`E0336`) |
| a connection or value input of another placement (13, 20) | yes | an `in` port argument is an anonymous definition |
| an `analog` block (23) | yes | |
| the event of an `on` (20) | yes | one instance per reaction |
| a `fn`, a method, a closure (24); a reaction body (22) | no | `E0350`, the code of every placement there, an event source (`cross`, `at`) included (P2.7; `E0443` is retired) |
| a loop whose trip count is not `const` and whose body places (18) | no | `E0351` |
| a const context (1); a bound param value (8) | no | `E0352` |

A param block applies to a placement as to any instance. A `cross` or an `at` in an `analog` block is a placement like any other. A
condition that selects which template is placed is `const` (P2.4, `E0362`, `E0133`). [STAGE-03, ELAB-06; CD-61, L59, L87, L93]

**§8.3.5** (replaces the last sentence and adds) **Feedback** is legal when the result does not depend on the input within one solve
or one microstep, for every instance alike: a cycle of named expressions, value inputs and results in which every result has a direct
dependence on the input it is entered by closes a loop with no unknown in it, `E0353`. The result of `last_accepted(x)` has stage
`solve` and **no direct dependence on `x`**, so `let q = charge(last_accepted(q), ..);` is legal feedback. [CALL-04, SM-18; SM-10]

**§8.3.6** (replaces) **The core is modules too.** `ddt`, `delay`, `limit`, `noise`, `convolve`, `cross`, `at` and `last_accepted` are
intrinsic modules of `std::core` (§14), found by the identity of their declaration (P1.7); they follow §8.3.1 to §8.3.5 and no others.
The result of each has a direct dependence on its value inputs **except** `last_accepted`, whose result has the stage `solve` and none
(§14.15). [NAME-01, SM-18; SM-18, CD-74]

**§8.3.7** (replaces the first sentence) Arguments follow the one rule of §3.2: connections and value inputs are positional, in port-list
order, and trailing optional value inputs (those whose type implements `Omittable`) **MAY** be left out or passed by name; a value that
does not unify and has a `Lift` is lifted. [CALL-01; A3]

**§8.3.12** (replaces) **Evaluation of a result.** The result of an instance is a named value (P5.4): a read of a placement, or of a name
bound to one, gives the value of the callee's result expression, with each value input it reads evaluated where the instance reads it,
in the caller's scope; every read in one context is the same value. The text no longer says where an implementation evaluates it, or
whether it hoists, copies or fuses: that is a choice of the plan (Appendix C), not a fact of the language. [CALL-03, CALL-04; SM-02,
SM-11]

**§8.3.14** (replaces) **An instance exists whatever run-time control flow surrounds its placement.** Its blocks run and its state
advances as for any instance; the surrounding control flow decides only whether the result is used at that evaluation. A placement in
an arm that P3.7 prunes (an `if` or a `match` whose condition is `const` and whose other arm is taken) makes no instance and its items
do not exist; an `if` over a run-time value does not prune, and every arm exists. [EVAL-03, EVAL-06; CD-65]

**Errors** (rows) `E0350`: a placement in a `fn`, a method, a closure or a reaction body, an event source included. `E0351`: a
placement in a loop whose trip count is not `const`. `E0352`: a placement in a const context or a bound param value. `E0353`: a
feedback cycle with no unknown in it, and the flow of a branch that is read by a contribution to that branch. [CODE-01]

## §8.4 Templates and swappable modules

**The head** (replaces the first paragraph) **A template is a module with some params bound.** `X { p: v, .. }` binds params of `X`,
where `X` is a module, an alias or a template value, and may be applied again; `X(conns) { block }` means `X { block }(conns)`: this is
the definition of the form, and the POM keeps each as written. [CALL-05; CD-62]

**§8.4.1** (replaces the second sentence) A template is an elaboration value (P2.1) whose leaves are the template expressions of the
source; it goes wherever a value of its type goes (P2.7) and has no `Repr`, so it is never carried (§1). A module's bare name used as a
value is the template `Cell {}` (the amendment of 2026-11-24 stays). [ELAB-01, ELAB-06; CD-61]

**§8.4, the `Dram1T1C` declaration** (adds one sentence after it; SC-23, phase 11) "Its behavior is the `analog for Dram1T1C` block of
[F.3](appendix_f_gallery_mixed.md)." The block is written once, in F.3 (`galleries.md`). [SC-23, PROOF-02 AC 2]

**§8.4.4** (replaces) A placement whose head is a template value, an alias or a module takes connections and a param block:
`cell(connections) { params }` is `cell { params }(connections)`. A template value is not complete in the sense of "closed to
further binding": applying it again binds more params (P5.5). `E0361` is retired. [CALL-05; CD-62, G.53]

**§8.4.6** (replaces) A template-valued expression is evaluated at elaboration. The template at the head of a placement is `const`
(T1 row 4, `E0362`): its selector **MUST** be `const`, which leaves one leaf. A template that is a bound param value has content
stage at most `param` (T1 row 8): every param it reads is structural (§8.1.2) where it chooses the head, and a param of template type
is. [ELAB-03, POS-01; CD-61, CD-65]

**Errors** (row) `E0361`: **retired** (a template value takes a block, §8.4.4). [CODE-01]

## §8.6 Aliases

**The head** (replaces the first paragraph) An **alias** is a **named template that is an item of its own**: it has its own generic
list, takes `impl` and attributes as a module does, and stands wherever a module name may. It stores only its own bindings, as
written; the chain to its module is a derived walk, never stored (the rule of the POM). [CALL-05; CD-33, CD-34, CD-35, F8]

**§8.6.1** (adds) The name of an alias is in both tables (§3.4.5), and an alias is checked where it is declared, under its own
generics, whether or not a placement uses it. [CALL-05; CD-35]

**§8.6.2** (replaces) The target **MUST** be a module with a body (declared with `module`), an `extern` module that is not
`extern "intrinsic"`, or another alias. A core primitive, an intrinsic module (`alias A = ddt {}`), a function, a type or a nature is
not a target (`E0380`; **exception** 3). An `impl` or an attribute written on an alias is accepted as on a module (§3.1.4). [CALL-05;
CD-33, exception 3]

**§8.6.3** Each name of the block **MUST** be a param of the target module and **MUST NOT** repeat in the block (`E0320`, as in a
placement). A name of the block written alone stands for `name: name`.

**§8.6.4** (replaces) Each value is a bound param value (T1 row 8) over constants (§3.9) and the alias's own const generics (§3.8), of
the param's type under the one argument rule (§3.2): a `T` given for a `T?` is lifted and `None` binds an optional param to absent. A
namespace has no params, so a bound value never reads one (`E0321`). [POS-02, CALL-01]

**§8.6.5** (replaces) The **bindings of an alias** are the ones it wrote, as written: its own block. The **bindings it contributes to a
placement** are those of its target when the target is an alias, with each name of its own block added or replaced, a derived walk.
The **module of an alias** is its target, or the module of its target when the target is an alias. Generic arguments written on an
alias or a module with no generic list, or that do not match its list, are `E0187`. An alias **MUST NOT** depend on itself, directly or
through other aliases (`E0381`). [CALL-05; CD-35, F8]

**§8.6.6** (replaces the last sentence) The block's names and values follow §8.1.18 and §8.1.19. `Alias(ports) { params }` is
`Alias { params }(ports)`. [CALL-05]

**§8.6.9** (replaces the last sentence) An alias goes wherever a module name may go: a template-typed param, a function's result, an
argument for a bound `C: Fn(P)`, and the head of an `impl` (§8.6.11). [CALL-05]

**§8.6.10** (replaces) A placement whose head is a template value takes a param block too (§8.4.4); the block binds params further and
the result is the placement `X { block }(conns)`. The difference between an alias and a template value that remains is this: an alias is
a name that is known where it is written. [CALL-05; CD-62]

**§8.6.11** (replaces) An alias is an item, not a type. In a type position other than the head of an `impl` the module's name is
written; an alias there is `E0382`. `impl Tr for Alias { .. }` and `impl Alias { .. }` are accepted and are the `impl` of the alias's
module for the placements through it. [CALL-05; CD-33]

**§8.6.14** (adds) An instance placed through an alias is an instance of the alias's module in every respect. The metadata lists where
each param's value comes from (§21 rule 11). [CALL-05]

**Errors** (rows) `E0380`: the target of an alias is not a module with a body, an `extern` module (not intrinsic) or an alias
(reworded). `E0381` unchanged. `E0382`: an alias in a type position other than the head of an `impl` (narrowed). [CODE-01]

---

## What this draft could not settle (for the review, T21)

Rulings of the review (T21): 1, confirmed (an object-file `extern` module is a target, `extern "intrinsic"` is not); 2, confirmed
(P5.5); 3, `E0105` stands (P2.3: an index known only in the run is checked in the run); 4, §8.2.12 now cites §21 rule 5, which states
it once; 5, §8.1.19 stays and lands in phase 0 with the T1 row 8 sections (its D-15 sentence lands in phase 6 with ELAB-09), §8.1.21
lands in phase 5 with P4; 6, accepted. See `review.md`.

1. **§8.6.2, "extern module that is not `extern "intrinsic"`".** The design's row says "the target is not a module with a body, an
   `extern` module or an alias" and the exception says "cannot target an intrinsic module"; the draft reads the first as an `extern`
   module of an object file (`#[link]`, §8.5.17) and the second as the ABI string `"intrinsic"`. The design does not say the two
   sentences are about different kinds of `extern`; the review should confirm.
2. **§8.4.4, `cell(connections) { params }` on a template value.** P5.5 says `X(conns) { block }` means `X { block }(conns)` for any
   `X`, a template value included, and retires `E0361`. The draft therefore removes the "connections only" of §8.4.4 and §8.6.10. The
   old Resolutions that defend it (G.53) go with it, and Appendix G records that.
3. **§8.2.7, `E0105` for an index known only in the run.** From GEN-01 AC 3; the design's amendment plan names only "generated arrays,
   gaps". The code is taken from the requirement.
4. **§8.2.12, "listed once with the value of its last binding".** From SM-03 AC 4 (H4); the text of §21 states it, and the review
   should check that Part VI's draft (T10 or T11) says the same.
5. **§8.1.19 and §8.1.21 are not in T7's list.** They were rewritten because §8.1.2's new reading (T1 rows 7 and 8) and the retired
   `E0122` leave them saying the old thing; the review may move them out.
6. **§8.3.12, "hoisting leaves the normative text".** The draft states only the observable fact (one value per context, the same on
   every read). Appendix C.1.1's note that an implementation may inline is T-owned elsewhere (phase 6), not by this file.
