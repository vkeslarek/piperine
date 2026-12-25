# Appendix B. Reference

This appendix is normative. It lists the mixed-signal constructs of the language (B.1), where each is allowed (B.2), and the complete grammar of the language (B.3).
B.3 is the grammar authority: syntax excerpts in the parts repeat its productions.

Tokens are defined in Appendix A. B.3.2 holds the productions of the mixed-signal constructs and B.3.7 those of the value language; together they derive every model.

## B.1 The mixed-signal constructs

Every name and form of the language that is not part of the value language of Part I (§1.1 to §1.8, §3.7 to §3.9) or of the value library (Appendix H): what the language has for hardware, time and analysis.
The language has **64** such constructs. Everything else a model uses is the standard library (§22), written in the language.

### B.1.1 Count

| Kind | Items | Count |
| --- | --- | --- |
| keywords | `module` `nature` `signal` `on` `out` `flip` `after` `gnd`; the second uses of `in` and `extern` (A.1) | 10 |
| contextual keywords | `analog`, `digital` before `for` or `<`; `alias` before an identifier | 3 |
| operators | `+>`, `<-` | 2 |
| calls | optional trailing parameters (`Omittable`), named arguments (§3.2) | 2 |
| literals | SI suffixes | 1 |
| types and traits | `Event`, `Analysis`, `uN`/`iN`/`fN`, `Repr`, `Nature`, `Discrete`, `Potential`, `Flow`, `Continuous`, `Conservative` | 10 |
| carrier and value methods | `changed` `prev` `others` `inflow` | 4 |
| events | `at` `cross` `settle` | 3 |
| analog | `potential` `flow` `ddt` `delay` `ddx` `limit` `noise` `ac_stim` `bound_step` `convolve` | 10 |
| environment | `now` `freq` `temperature` `simparam` `analysis` | 5 |
| attributes | `#[derivative]`, `#[derive(Repr)]`, `#[link]` on an extern module | 3 |
| names | ABI strings `"osdi"`, `"cosim"`; reserved streams `sim`, `checks` | 4 |
| forms | carrier fields in a `struct` (bundle); a module's name as a type and `Name { … }` as a value (template); the `Fn(P)` bound on modules; operands and a result on a module; `impl` on a nature or bundle, with a handle as `self`; `pub` on body items; `where` over const generics, on a module or a `fn` | 7 |
| **total** |  | **64** |

### B.1.2 The constructs, one by one

| # | Construct | Kind | What it is | Defined in |
| --- | --- | --- | --- | --- |
| 1 | `module` | keyword | declares a module | §8 |
| 2 | `nature` | keyword | declares a nature | §4 |
| 3 | `signal` | keyword | declares a carrier in a module body | §5.1, §6, §8.2 |
| 4 | `on` | keyword | opens a reaction | §12.1 |
| 5 | `out` | keyword | port or bundle-field direction: driven | §7, §8.1 |
| 6 | `flip` | keyword | reverses every direction of a bundle type | §7 |
| 7 | `after` | keyword | delay of a commit or of a definition | §8.2.4, §12.1 |
| 8 | `in` (new use) | keyword | port or bundle-field direction: read | §7, §8.1 |
| 9 | `extern` (new use) | keyword | a module implemented outside the language | §8.5 |
| 10 | `analog` | contextual keyword | opens an `analog` block | §10, §11 |
| 11 | `digital` | contextual keyword | opens a `digital` block | §10, §12 |
| 12 | `potential` | core `fn` | the generic potential probe, `N: Continuous` | §6 |
| 13 | `flow` | core `fn` | the generic flow probe, `N: Conservative` | §6 |
| 15 | `+>` | operator | contribution to a branch | §11 |
| 16 | `<-` | operator | commit to a discrete carrier | §12.1 |
| 17 | optional trailing parameters | call rule | a trailing parameter whose type implements `Omittable` may be left out; for `T?` it is `None` | §3.2 |
| 18 | named arguments | call rule | `name: value` after the positional arguments | §3.2 |
| 19 | SI suffixes | literal | `1k`, `2.2u`: an `f64` times a power of ten | A.2 |
| 20 | `Event` | type | something that fires at instants | §13 |
| 21 | `Analysis` | type | the closed enum `Dc`, `Transient`, `Ac`, `Noise`, `Static` | §11.1 |
| 22 | `uN` / `iN` / `fN` | types | `UInt<N>`, `Int<N>`, `Float<N>` and their short names | §1 |
| 23 | `Repr` | trait | lays a value type out on levels | §2 |
| 24 | `Nature` | trait | the bound satisfied by every nature | §6 rule 4, §8.3 |
| 25 | `changed` | carrier method | `Event`: the carrier or param changed in this microstep | §5.3, §13 |
| 26 | `prev` | carrier method | the value before the most recent change | §5.3 |
| 27 | `others` | carrier method | `resolve` of every drive but this module's own | §5.2 |
| 28 | `inflow` | port method | flow entering the module at a port | §6 |
| 29 | `at` | event, core module | fires when time reaches its argument | §13 rule 4 |
| 30 | `cross` | event, core function over a carrier | fires on a rising crossing of zero of its potential | §13 rule 5, §17.3 |
| 31 | `settle` | event, core `fn` | fires once per time point, after the instant went quiet | §13, §15 |
| 32 | `ddt` | core function over a carrier | time derivative of its potential | §14.5, §15.2 |
| 33 | `delay` | core function over a carrier | its potential as it was `td` ago | §14.6 |
| 34 | `ddx` | core `fn` | partial derivative with respect to a probe | §14.2 |
| 35 | `limit` | core function over a carrier | its potential with the Newton step limited | §14.7, §18 |
| 36 | `noise` | core module | a noise source | §11.1.8, §14.8 |
| 37 | `ac_stim` | core `fn` | small-signal stimulus | §14.3 |
| 38 | `bound_step` | core `fn` | caps the next time step | §14.10, §17.2.5 |
| 39 | `now` | environment `fn` | the time of the solve | §14.4, §16.2 |
| 40 | `freq` | environment `fn` | the frequency of a small-signal point | §14.4, §16.2 |
| 41 | `temperature` | environment `fn` | the run's temperature, an `f64?` | §8.5.2, §14.4 |
| 42 | `simparam` | environment `fn` | a simulator parameter by name | §14.4 |
| 43 | `analysis` | environment `fn` | whether the current solve belongs to an `Analysis` | §11.1.1, §14.4 |
| 44 | `#[derivative(f, …)]` | attribute | the derivatives of an `extern "C" fn` | §3 rules 2 and 11 |
| 45 | `#[derive(Repr)]` | attribute | derives the level layout | §2 |
| 46 | `#[link(…)]` on an extern module | attribute | names the foreign implementation | §8.5 |
| 47 | `gnd` | keyword | the reference node of every continuous nature | §6 rule 1 |
| 48 | `"osdi"` | ABI string | an OSDI analog model | §8.5 |
| 49 | `"cosim"` | ABI string | a cosimulated discrete model | §8.5 |
| 50 | `sim` | reserved stream | a `finish` record ends the analysis | §19 rule 2 |
| 51 | `checks` | reserved stream | the records of `require`, `cover`, `target` | §19 rule 2 |
| 52 | bundle | form | a `struct` whose fields are carriers | §7 |
| 53 | template | form | a module's name as a type; `Name { … }` as a value | §8.4 |
| 54 | `Fn(P)` bound on modules | form | holds for every module whose port list is `P` | §8.4 |
| 55 | operands and a result | form | a module placed inside an expression | §8.3 |
| 56 | `impl` on a nature or bundle | form | functions with a handle as `self` | §3.1 |
| 57 | `pub` on body items | form | visible to the parent as `inst.name` | §8.2 |
| 58 | `where` over const generics | form | a boolean constraint on a module or a `fn` | §8.1, §3 |
| 59 | `alias` | contextual keyword | names a module with some of its params bound | §8.6 |
| 60 | `convolve` | core function over a carrier | its potential convolved with a kernel over its accepted history | §14.14 |
| 61 | `Discrete` | trait | the capability of a discrete nature: its carriers hold a `V` | §4 |
| 62 | `Potential` | trait | the capability of a continuous nature: its carriers have a potential `Q` | §4 |
| 63 | `Flow` | trait | the capability of a conservative nature: its carriers have a flow `Q` | §4 |
| 64 | `Continuous` | trait | a nature that implements `Potential<Q>` (a blanket impl of `std`) | §4 |
| 65 | `Conservative` | trait | a nature that implements `Flow<Q>` (a blanket impl of `std`) | §4 |

A construct of kind type, trait, event, analog or environment is a declaration of `std::core` that the engine implements; it is found by the name rules of §3.4 and shadowed like any prelude name.

> **Resolution.** Names that occur only inside a counted construct are counted with it. Row 14 (`value`, a nature field) is retired and its number is not reused: a nature has no field (§4). The variants of `Analysis` belong to `Analysis` (21). `UInt`, `Int` and `Float` belong to row 22. `#[repr(uN)]` (§2) and `extern "C" fn` (§3) are counted with the value language, not here.

> **Resolution.** `where` on a param (§8.1) is counted with the param form of `module` (1). Row 58 covers only the `where` after a module's port list or a `fn`'s signature.

## B.2 Where each thing is allowed

A construct used outside the positions this part admits is an elaboration error, reported with the code of its position. The three
tables this section held (items and statements, expressions, loops and instances) were three descriptions of one fact, the
position of an expression. The one description is the table of B.2.1, cited across the specification as "B.2.1, row n" (and
as "T1 row n"). `POSITIONS` in `piperine-language` is the same table as Rust data, and a guard compares it with B.2.1, so the
two cannot differ.

### B.2.1 Positions

A construct used outside the positions this table admits is an elaboration error, reported with the code of its row. "Admits"
is the latest stage of the order of §3 (`const` < `param` < `analysis` < `discrete` < `solve` < `continuous` < `linearized`);
"Emits" is whether `emit` may stand there; "Places" is whether an instance may be placed there. A † in a row means a
param read there is structural (§8.1.2). What stands at a position is judged by its content stage (P2.6): its stage, and for a
value that holds a function value (a closure, a function named as a value, one chosen by a selector or held in an aggregate)
what a call of that value reads, the closure's parameters taken as `const`; so a closure over params is a param value and one
that probes is not (`E0321`, §8.1.19). *(PARA REVISÃO, pending user review)*

| # | Position | Admits | Emits | Places | Code when exceeded |
| --- | --- | --- | --- | --- | --- |
| 1 | initializer of a `const`; array length; bound of a range index; const generic argument; discriminant; `where` of a `fn` † | `const` | no | no (`E0352`) | `E0188` (its row gains "a discriminant, the `where` of a `fn`"); a false `fn` `where` is `E0127` |
| 2 | integer or float width † | `const` | no | no | `E0103` |
| 3 | range or condition of a `for`/`if` at the statement level of a module body or of a `digital` block (generation) † | `const` | no | no | `E0340` |
| 4 | the template at the head of a placement; a condition, index or call that chooses structure: a connection, the target of a contribution or a definition, an event head † | `const` | no | no | `E0362` (template), `E0188` (an index that does not fold), `E0133` (a condition or a call) |
| 5 | argument of a parameter declared `#[stage(S)]` (a param read there is structural where `S` is `const`, in a stream name not) | `S` | no | no (`E0352`, where the code is `E0188`) | `E0188`, or the code the item's section gives: `E0602` for the stream name of `emit`, `E0607` for one that is not identifiers joined by `.`; `E0444` for the `ttol` and `etol` of `cross` (**D-3**), a value that is not finite and positive, known at elaboration, being `E0510` there, at the run otherwise; `E0458` for `second_integral`, `steady`, `response`, `reltol` and `abstol` of `convolve` |
| 6 | argument of `include_str` | `const` | no | no | `E0611` (reworded: "not a `str` known at elaboration") |
| 7 | default of a param † | `const` | no | no (`E0352`) | `E0321`; `E0323` when the excess is an `analysis`-stage read |
| 8 | bound param value (a placement's block, an alias's block, a template) | `param` | no | no (`E0352`) | `E0321`; `E0323` likewise |
| 9 | `where` of a param (this param and earlier ones); `where` of a module (const generics and params) | `param` | no | no | `E0318`; module: `E0304`, and `E0802` when a host `set` makes it false |
| 10 | initial value `= expr` of a signal, a port, a bundle field, a node | `param` | no | no | `E0210`; `E0323` for an `analysis`-stage read |
| 11 | `where` of a signal (the committed value, and what a param `where` reads) | `param` | no | no | `E0318`; `E0231` when it is false |
| 12 | definition, anonymous definition, the delay of its `after` | `discrete` | no | yes | `E0336` |
| 13 | argument of an `in` port | `discrete` | no | yes | `E0316` |
| 14 | argument of `at` | `discrete` | no | yes | `E0442` |
| 15 | `td` of `delay` when `max` is left out; `max` of `delay` (whether it is given: †, §8.1.2) | `analysis` | no | yes | `E0452` |
| 16 | selector of a contribution to a branch that has a potential contribution (§11 rule 3) | `solve` | no | n/a | `E0414`. When every selector of the branch is at most `param`, those params are structural and two kinds enabled together are `E0415`; else `E0418` in the run |
| 18 | trip count of a loop whose body places or contributes † | `const` | no | n/a | `E0416` |
| 20 | body `let`; operand of a module with a result; result expression; event head of `on`; the operands of the core modules; the arguments of a function over a carrier (`ddt`, `delay`, `last_accepted`, `convolve`) other than the carrier and other than those rows 5 and 15 name (`td` when `max` is given) | `linearized` | no | yes | none |
| 21 | connection of a carrier or node port | a reference (identity only) | no | no | `E0133`; an expression at an `out` port `E0314`, at a carrier port that is no `in` port `E0315` |
| 22 | reaction body: guard, statements, the value and the `after` of a commit, the field values of an `emit` | `continuous` | yes | no (`E0350`, an event source included) | `E0450` |
| 23 | `analog` block: statements, the right side of `+>`, the field values of an `emit` | `linearized` | yes, a trace: never `sim`, `checks` (`E0603`) | yes | none |
| 24 | body of a `fn`, a method, a closure | what the call site admits | if the call site does | no (`E0350`) | at the call, the code of the caller's position |

Rows 17 and 19 are retired, row 5 holding them, and their numbers are not reused.

Row 16 is judged by elaboration, which alone knows the branch a contribution reaches (`E0414`, `E0415`; `E0418` in the run): which contributions share a branch is known only once the nodes a port, an alias or an index names are resolved; the content stage of a selector adds nothing to its stage. The carrier and the `b` of a function over a carrier are references, read as a probe's are, and are in no row; the function stands where a probe stands (rows 20, 22, 23 and 24) and the result of `last_accepted` is `solve`. In row 20 the operands are those of a module placed in a module body: inside `analog` they are statements of row 23. Rows 20 and 24 admit `linearized` as row 23 does (SM-23, user-approved 2026-12-22): `ddx`, `ac_stim` and `bound_step` stand wherever the module computes a run-time value, and only a reaction body (row 22) refuses them, `E0450`, since no small-signal sweep exists at an event instant (PARA REVISÃO). A `linearized` read in a definition is the code of row 12, `E0336`. Row 15 holds the `max` of `delay` beside its `td`: either sizes the delay line once per analysis (§14.6.2). *(PARA REVISÃO, pending user review)*

`emit` where the position does not emit is `E0601`; of row 22, the guard does not (§19 rule 10). `<-` and `+>` in a block of the wrong kind are `E0404`, in a `fn` `E0121`.

### B.2.2 What follows from the table

Which expression forms stand in which position is a consequence of the stage of the form
(§3) against the "Admits" column, and is not written out. The statements a reader looks for:

1. A probe, a read of a discrete carrier, `now()`, `freq()`, `gmin()`, `source_scale()`, `is_static()` and `is_operating_point()` have the stages
   `continuous`, `discrete` and `solve` that §3 gives them, so a definition (row 12, `discrete`) reads no probe and a
   reaction (row 22, `continuous`) reads them. `temperature()`, `simparam(..)`, `analysis(..)` and `multiplicity()` are
   `analysis`, so they stand wherever `analysis` or later is admitted and in no `const` position (rows 1 to 7).
2. `ddx`, `ac_stim` and `bound_step` stand wherever the module computes a run-time value: the `analog` block (row 23), a body
   `let`, an operand of a module placed in a module body (row 20), and a `fn` or closure as its call site admits (row 24). A
   reaction admits at most `continuous` (row 22) and refuses them (`E0450`) (§14.2.1).
3. Placing a module is allowed where "Places" says yes and nowhere else: a placement in a reaction body or in a `fn` is
   `E0350`, an instance in a `for` whose trip count is not `const` is `E0416` (row 18). Placing `at` in an
   `analog` block is a placement like any other there; in a reaction body it is `E0350`; in the body of a `fn` whose result is `Event` it is placed
   where the `fn` is called (*PARA REVISÃO, pending user review*); and `E0443` is retired: the `Event` of a `cross` or an `at` that stands as a definition or an argument is judged as any `Event` there (`E0441`, Part IV §13 rules 10 and 22). `ddt`,
   `delay`, `convolve`, `last_accepted`, `limit` and `cross` are functions over a carrier: they place nothing and stand where a probe stands, in a
   reaction body and a `fn` too (§14 rule 3a).
4. A generation `for` or `if` (rows 3 and 4) unrolls over `const` values, one instance per iteration; under a `const`
   condition an `if` or `match` in `analog` elaborates one arm, and under any other every arm exists.
5. The environment functions are not elaboration constants: none of them stands in a `const` position.

> **Amendment.** (question 18, decided 2026-12-24 by delegation) B.2.2 rule 2: the rule follows §14.2.1. *(PARA REVISÃO)*

### B.2.3 Notes

1. Inside a block or a `fn`, a `let` declares a value-level local, and every local may be assigned again (§1.5.12). A body
   `let` of a module is not a local (§8.2.12). Locals are allowed wherever statements are.
2. A reaction reads a body `let` that names an instance. It does not place one (§8.3.4, `E0350`).
3. `nature`, `module`, `alias`, `analog for` and `digital for` are items at namespace scope: a file or an inline `mod`. A block
   may sit in any namespace of its module's file (§3.4.3). An `alias` in a module body, a block or a `fn` is `E0383`
   (§8.6.1). *(Other drafts and G.73 cite this note as "B.2 note 3".)*
4. `after` is allowed on a definition and on a commit, nowhere else.

## B.3 The grammar

### B.3.1 Conventions

The notation is that of the index (§0). In addition:

1. `stmt`, `expr`, `type`, `pat`, `block`, `generics`, `generic_args`, `path`, `attrs` and `const_item` are the productions of the value grammar, B.3.7.
2. `IDENT` and `STRING` are token classes (Appendix A). The tokens `+>`, `<-` and the SI-suffixed literal are defined in Appendix A and are not repeated here.
3. `( X ',' )*` denotes a comma-separated list of `X`. The comma after the last element is optional.
4. `gen<X>` is a production parameterized by the production `X`.

> **Resolution.** Convention 3 fixes the reading of every list in this grammar. **A list with no element has no comma: `(,)` and `f(,)` are not derived and are `E0900`. The same holds for the field list of a struct expression and the names of a behavior block.** Read literally, the design's productions would require a comma after the last element, which its own examples omit.

### B.3.2 Productions

```
// ---- items ---------------------------------------------------------------------------------

file           ::= INNER_DOC* item*                                          // the inner docs of A.9 rule 5
item           ::= nature_decl | module_decl | alias_decl | behavior_block | value_item

// ---- natures, bundles, functions ------------------------------------------------------------

nature_decl    ::= attrs 'pub'? 'nature' IDENT generics? ';'   // no body: a nature's capabilities are impls (§4); a body is `E0900`
struct_field   ::= attrs 'pub'? dir? IDENT ':' ( type | sigtype ) ( '=' expr )?   // carrier fields make a bundle; `= expr` on an `in` or `out` carrier field only (§7 rule 10)
impl_block     ::= 'impl' generics? type ( 'for' type )? '{' impl_item* '}'  // `impl<T, const N: usize> [T; N]`: a type, not a path
impl_item      ::= attrs 'pub'? ( fn_decl | const_item )
fn_decl        ::= ( 'extern' STRING )? 'fn' IDENT generics? '(' ( fn_param ',' )* ')' ( '->' type )? ( 'where' expr )? ( block | ';' )   // `const fn` leaves the grammar (P3.5)
fn_param       ::= 'self' | attrs ( IDENT ':' type | '..' IDENT ':' type )    // attrs: `#[stage(S)]` alone, on a parameter of an `extern "intrinsic"` item in `std` (§3 rule 10); another attribute is `E0904`, a doc comment `E0900` (B.3.6); `self` takes no attrs (an attribute on it is `E0904`)

// ---- calls ----------------------------------------------------------------------------------

call           ::= path '(' ( argument ',' )* ')'                                // §3.2
method_call    ::= expr '.' IDENT generic_args? '(' ( argument ',' )* ')'
argument       ::= expr | IDENT ':' expr | '..' IDENT                            // §3.2.15
instance       ::= callee args ( '{' ( IDENT ( ':' expr )? ',' )* '}' )?
callee         ::= path | call | '(' expr ')'                                   // a `path` carries its own `generic_args` (`path_seg`)
template       ::= path '{' ( IDENT ( ':' expr )? ',' )* '}'                    // likewise

// ---- modules --------------------------------------------------------------------------------

module_decl    ::= attrs 'pub'? ( 'extern' STRING )? 'module' IDENT generics?
                   '(' ( port ',' )* ')' ( '->' type )? ( 'where' expr )? '{' module_item* expr? '}'
port           ::= attrs dir? IDENT ':' ( sigtype | type ) ( '=' expr )?         // a value type: an operand, in a module with a result (§8.1.4); attrs: doc comments and `#[doc]`; `#[stage(S)]` on a port of an `extern "intrinsic"` module; any other attribute is `E0904`
dir            ::= 'in' | 'out'
sigtype        ::= 'flip'? path generic_args? | '[' sigtype ';' expr ']'
module_item    ::= attrs 'pub'? ( param | signal_decl | 'let' pat1 '=' expr ';' )   // `pat1`, as the `let` of `stmt`
                 | attrs place '=' expr ( 'after' expr )? ';'                    // a definition
                 | gen<module_item>
param          ::= IDENT ':' type ( '=' expr )? ( 'where' expr )? ';'
signal_decl    ::= 'signal' IDENT ':' sigtype ( '=' expr )? ( 'where' expr )? ';'
alias_decl     ::= attrs 'pub'? 'alias' IDENT generics? '=' path generic_args? ( '{' ( IDENT ( ':' expr )? ',' )* '}' )? ';'   // §8.6

// ---- behavior -------------------------------------------------------------------------------

behavior_block ::= attrs 'analog'  names? 'for' path generic_args? '{' ( stmt | contribution )* '}'     // `attrs`, so a doc comment is legal here
                 | attrs 'digital' names? 'for' path generic_args? '{' digital_item* '}'
names          ::= '<' IDENT ( ',' IDENT )* '>'                                  // no trailing comma
digital_item   ::= reaction | gen<digital_item>
gen<X>         ::= attrs 'for' pat 'in' expr '{' X* '}'
                 | attrs 'if' expr '{' X* '}' ( 'else' ( '{' X* '}' | gen<X> ) )?
reaction       ::= attrs 'on' expr '{' ( stmt | commit )* '}'                      // expr has type Event
contribution   ::= attrs expr '+>' expr ';'                                         // left side: a probe
commit         ::= attrs place '<-' expr ( 'after' expr )? ';'
place          ::= path ( '[' expr ']' | '.' IDENT | '.' TUPLE_INDEX )*         // a carrier, an element or a field of one


// ---- attributes -------------------------------------------------------------------------------

// the closed table of A.1, one production per row
attr_derive     ::= '#' '[' 'derive' '(' ( path ',' )* ')' ']'                   // the derivable set of A.1; `RecordValue` is never written
attr_repr       ::= '#' '[' 'repr' '(' UINT_TYPE ')' ']'                         // UINT_TYPE: `uN`; on an enum
attr_derivative ::= '#' '[' 'derivative' '(' ( path ',' )* ')' ']'               // on an extern "C" fn
attr_link       ::= '#' '[' 'link' '(' STRING ( ',' IDENT '=' STRING )* ')' ']'  // on an extern module
attr_doc        ::= '#' '[' 'doc' '=' STRING ']'                                  // the form of a doc comment (A.4)
attr_stage      ::= '#' '[' 'stage' '(' STAGE ')' ']'                            // on an extern "intrinsic" item or its parameter, in `std` alone
STAGE           ::= 'const' | 'param' | 'analysis' | 'discrete' | 'solve' | 'continuous' | 'linearized'
```

`names` repeats the module's generics: B.3.3 item 14 is the check that `names` is the module's list. A doc comment or an attribute before `analog for` or `digital for` is legal and is kept in the metadata of the block (A.4 rule 1); the trailing comma in `analog<T, U,>`, `flip flip B` and a trailing expression in an `analog` block are `E0900`.

### B.3.3 Reading the grammar

1. `where` and `;` end a param's default without lookahead.
2. `flip` belongs to the type, so `rx: flip Stream<T>` and `[flip Stream<T>; N]` both parse.
3. A `{` after the head of `on`, `if`, `match`, `while` or `for` opens the block. An instance with a param block, or a template, is parenthesized there: `on cross(a) { … }` is a reaction.
4. A `place` takes no parentheses, in a definition and in a commit alike: `(q) = 1;` and `(q) <- 1;` are parse errors (`E0900`). A tuple index is a step of a place as a field name is, a tuple's field being `.0` (§1.2.4): `q.0 = 1;` and `q.0 <- 1;` name the field, and `n.0.1` the field of a field. The two parenthesized forms give the one message "expected a place", whether the statement stands in a module body or in a block. *(PARA REVISÃO: amended at the end of `spec-closure`; a tuple index was no place.)* A `place` names levels: a commit to `st.n` or `sh[3]` writes those levels of the carrier and no others.
5. A trailing `expr` in a module body is the module's result (§8.3.2). It is allowed only when the head has `-> type`.
6. `value_item` is the item of the value language (B.3.7): `fn`, `struct`, `enum`, `trait`, `impl`, `const`, `mod`, `use`. Their `struct_field`, `impl_block` and `fn_decl` are the productions above. (`const fn` is not among them: `const` begins a `const_item` only.)

In the param block of an `instance` and in a `template`, a field written as an `IDENT` with no `:` is the field-init shorthand of a struct expression (§1.3.3): `{ r }` means `{ r: r }`, so `R(p, n) { r }` and `R { r, c: 1p }` are well formed. The tree keeps the authored form: a field without `:` is a shorthand field, and `r: r` is not.

Classification that the grammar leaves to name resolution:

| Shape | Is | When |
| --- | --- | --- |
| `path '(' … ')'` | an `instance` | the callee names a module or an alias (§8.6), or a value of a module type (§8.4) |
| | a `call` | otherwise |
| `path '{' … '}'` | a `template` | the path names a module or an alias (§8.6.9) |
| | a bundle literal | the path names a bundle (§7) |
| | a struct expression | otherwise |
| `IDENT ':' T` in a port list | a carrier or bundle port | `T` names a nature, a bundle, or an array of them |
| | an operand | `T` is a value type, in a module with a result |
| `IDENT ':' T` in a `struct` | a carrier field, making the struct a bundle | `T` names a nature or a bundle |

Constraints on the productions that are checked after parsing; item 7 is checked at parse and items 8 to 13 at elaboration, during name resolution:

8. In an argument list no positional argument follows a named one (§3.2.4) (parse, `E0142`); a forwarded `..name` is not a positional argument (§3.2.15).
9. A param block `{ … }` after an argument list is allowed only on an `instance` (elaboration, at name resolution; `E0180` on a function call).
10. The body of an `extern` module holds `param` items only, and no result; the body of an `extern "intrinsic"` module is empty (§8.5). An `extern "intrinsic"` item of any kind, and `#[stage]`, stand in the crate `std` alone (`E0125`) (elaboration, at name resolution).
11. `dir` on a `port` or `struct_field` is allowed only on a carrier of a one-driver discrete nature, or on a bundle as `in` (§7, §8.1) (elaboration, at name resolution).
12. `= expr` on a `port` is allowed where §8.1.7 allows it: an `out` port, a port of a resolved nature and an `in` port
    (`E0311`, `E0264`) (elaboration, at name resolution).
13. The left side of a `contribution` is a probe call (§11 rule 1) (elaboration, at name resolution).
14. `names` repeats the generic names of the module, the same names in the same order; bounds come from the module (§10 rule 1, rule 6) (elaboration, at name resolution).

> **Amendment.** (question 19, decided 2026-12-24 by delegation) B.3.3 rules 9 and 12 and B.3.7 rule 11: rules 9 (question 41), 12 (question 19) and 11 of B.3.7 (question 20) state what §8.1.7 and B.3.2 give. *(PARA REVISÃO)*

### B.3.4 Statements inside behavior blocks

The productions `behavior_block` and `reaction` extend `stmt` at the top level of their blocks. The extension reaches nested blocks:

1. Inside an `analog` block, every nested block takes `stmt | contribution`. Nested blocks are the blocks of `if`, `else`, `match` arms, `for`, `while`, `loop` and plain `{ }`.
2. Inside a reaction, every nested block takes `stmt | commit`, in the same positions.
3. The body of a closure and the body of a `fn` are not nested blocks in this sense. A `contribution` or a `commit` there is a parse error.
4. A `contribution` and a `commit` are statements. Neither is an expression; a `match` arm that commits has a block body.
5. A `contribution` or a `commit` may be written in a nested block that is used as a value, as in `let x = { i(a) +> 1.0; 2.0 };`: the block still sits inside the behavior block.

> **Resolution.** The design's productions list `contribution` and `commit` only at the top level of their blocks. Its examples write them under `if`, `match` and `for` (§11, §12.1), so the extension is recursive. Part IV states the same rule (§10 rule 8).

### B.3.5 Amendments to the design's listing

The productions of B.3.2 differ from the design's listing in the places below. Each is a resolution.

| # | Production | Change | Required by |
| --- | --- | --- | --- |
| 1 | `nature_decl`, `module_decl` | `attrs 'pub'?` in front | `pub module idt` (§8.3), the prelude exports of §22 |
| 2 | `nature_decl` | no body: `;` after the name and generics, the capabilities written as impls (a body is `E0900`, its help naming each `impl`) | the declarations of §4 |
| 3 | `fn_decl`, `fn_param` | `self` as a parameter; a named variadic `..name: F` (§3.2.11); an `attrs` on a parameter, `#[stage(S)]` alone (any other attribute, `#[doc]` included, is `E0904`, a doc comment `E0900`; an attribute on `self` is `E0904`; B.3.6) | `pub fn celsius(self)` (§3.1); §3 rule 10 |
| 4 | `impl_block`, `impl_item` | an `impl` may hold `const` items | `pub const Z: Logic` (§22.3) |
| 5 | `method_call` | new: a method call takes named arguments too | §3.2: one rule covers methods |
| 6 | `instance`, `callee` | the callee may be a call or a parenthesized expression | `nch(0.13u, 2u)(d, g, s, b)` (§8.4) |
| 7 | `gen<X>` | `else` may be followed by another `if` | chained generation conditions |
| 8 | `attr_*` | new productions for the three attributes of B.1; `attr_derivative` takes a list | §2, §3 rule 11, §8.5 |
| 9 | `item` | new: the additions at file scope | §3.4 |
| 10 | `item`, `alias_decl` | new: the alias item, a language amendment (G.73) | §8.6 |
| 11 | `trait_decl` | new: `( 'extern' STRING )?` in front, `extern "intrinsic" trait` in `std` | §3 rule 10, §22.7 |
| 12 | `type`, `cast_expr` | new: the type form `T?` and its reading after `as` (B.3.7) | §1.2.8 |
| 13 | `impl_block` | `type`, not `path generic_args?`, after `impl` and `for` | `impl<T, const N: usize> [T; N]` |
| 14 | `args`, `callee`, `template`, `struct_expr`, `module_item`, `file` | six corrections to what the parser does: the forwarded `..name` in `args`; no `generic_args?` after a `path` that carries its own; `pat1` in the `let` of a module body; the inner docs of the file | the parser's behavior (A.9 rule 5, §3.2.15) |
| 15 | `behavior_block` | `attrs` in front | A.4 rule 1 |
| 16 | `attr_repr`, `attr_doc`, `attr_stage` | new: one production per attribute row | A.1 |
| 17 | `postfix` | the tuple index is the token `TUPLE_INDEX` of A.8 rule 17 | A.8 rule 17 |

> **Resolution.** Rows 11 to 17 add no construct to B.1: the first is a form of a declaration `std` already makes, the second is type syntax for `Option<T>`, and the rest make the grammar say what the parser reads.

> **Resolution.** Amendments 1–9, 13 and 14 complete the grammar so that every example of this specification parses. None adds a construct to B.1. Amendment 10 is a change to the language, not to the design's listing: it adds row 59 of B.1.2.

> **Resolution.** Amendment 4 keeps §3.1's rule that an `impl` has no time: a `const` item is a value, like a function.

> **Resolution.** The head of a module or of a `fn` with `where expr` is followed by `{`. B.3.3 item 3 applies there too: a template or an instance with a param block inside that `expr` is parenthesized.

> **Resolution.** The stream of an `emit` is a text known at elaboration (§19). A body `let` takes no type annotation: its type is that of its expression.

### B.3.6 Forms that are not part of the language

The grammar of B.3.2 and B.3.7 is complete: a form it does not derive is a parse error. The forms of this table are those a front end **MUST** report with the code of their row, once each, in place of a plain syntax error. This table, together with §1 rule 2, §3.2 and A.1, is the complete list of what a front end rejects at parse under a code of its own.

> **Note (informative).** Each form of the table is part of Rust. A reader who knows Rust will look for them; the third column says what to write.

> **Resolution.** The rows of references and of the three markers are the forms pure value semantics removes (§1.4.6, G.71). Each is reported under the code its token class already has: `E0101` for a form §1 rule 2 leaves out, `E0903` for a reserved word no production accepts.

| Form | Reported as | Write instead |
| --- | --- | --- |
| type aliases (`type T = f64;`) | `E0903` | write the type out; an `alias` (§8.6) names a module with params bound, never a type |
| associated types (`type X;` in a trait or an `impl`) | `E0903` | name the type where it is used |
| `static` items | `E0903` | a `const` item (§1 rule 3); state lives in signals (§0) |
| trait-bound `where` clauses (`where T: Tr`) on a function, struct, enum, trait or `impl` | `E0900` | a bound in the generic list: `<T: Tr>` (§3.8.8) |
| `impl Trait` types | `E0900` | a named generic: `<T: Tr>` |
| qualified paths (`<T as Tr>::X`) | `E0900` | a path through the type: `T::X` |
| restricted visibility (`pub(crate)`, `pub(super)`) | `E0900` | `pub` or no visibility |
| loop labels (`'a: loop`, `break 'a`) | `E0905` | restructure the loop |
| references and borrows (`&T`, `&mut T`, `&x`, `&&x`, `*x`, a `&p` pattern, `&self`, `&mut self`), and `unsafe`, `async`, `await` and `dyn` | `E0101` | the value itself: every value is copied where it is used (§1.4.6); a method takes `self` and returns what it changed (§3.1.10) |
| pattern parameters (`(a, b): (u8, u8)`) | `E0900` | a plain name, then `let` |
| the markers `mut`, `ref` and `move` (`let mut x`, `ref x`, a `move` closure) | `E0903` | the plain form: every local may be assigned (§1.5.12), a pattern binds a copy (§1.6.9), a closure captures by value (§1.5.14) |
| half-open range patterns (`..x`) | `E0900` | `..=x` or a guard |
| a leading `::` in a path or a `use` (`::a::b`) | `E0900` | a path from a name in scope |
| inner attributes (`#![..]`) | `E0900` | an outer attribute on the item |
| the never type (`!`) | `E0900` | a unit return type |
| raw-pointer types (`*const T`, `*mut T`) | `E0900` | a value or an array |
| named function-pointer parameters (`fn(x: f64) -> f64`) | `E0900` | the types only: `fn(f64) -> f64` |
| attributes and doc comments on a generic parameter or a struct-literal field (`fn f<#[a] T>()`); a doc comment on a parameter; an attribute other than `#[stage]` on a parameter, other than `#[stage]` and `#[doc]` on a port, or any attribute on `self` | `E0900` (the first two), `E0904` (the attribute) | the attribute or comment on the item |
| `union` items | `E0900` | a `struct` or an `enum` |
| `extern` blocks | `E0900` | an `extern "C" fn` item |
| `extern crate` items | `E0900` | a dependency named under `[dependencies]` of the manifest |
| `const fn` (`const` before `fn`) | `E0900` | `fn`: any function may be called in a const expression (§3.9.4) |

Two forms that look absent are part of the language:

- function-pointer types `fn(T, ..) -> U` (§1.2.10);
- a negative literal as a const generic argument (`Int< -1 >`, `Int<{ -1 }>`; `Int<-1>` is reported at the `<-` token).

A front end cannot reject struct-update syntax in a template (§8.4) or a blocking write, `wait` or `sleep` (§12.2) at parse: the grammar has no production for them, so they are ordinary syntax errors. A struct expression with `..` (`S { a, .., }`) is `E0900` at parse like any form the grammar does not derive.

> **Resolution.** `static` items are in the table because a model keeps state only in signals (§0). The design names `const` as the only constant form and does not mention `static`.

### B.3.7 The value grammar

The productions of the value language. Their meaning is Part I; the tokens are Appendix A. `fn_decl`, `fn_param`, `impl_block`, `impl_item`, `struct_field`, `call`, and `method_call` are in B.3.2.

```
// ---- items ----------------------------------------------------------------------------------

value_item     ::= attrs 'pub'? ( fn_decl | struct_decl | enum_decl | trait_decl | impl_block | const_item | use_decl | mod_decl )
struct_decl    ::= ( 'extern' STRING )? 'struct' IDENT generics? ( '{' ( struct_field ',' )* '}' | '(' ( tuple_field ',' )* ')' ';' | ';' )
tuple_field    ::= attrs 'pub'? type
enum_decl      ::= 'enum' IDENT generics? '{' ( variant ',' )* '}'
variant        ::= attrs IDENT ( '{' ( struct_field ',' )* '}' | '(' ( tuple_field ',' )* ')' )? ( '=' expr )?
trait_decl     ::= ( 'extern' STRING )? 'trait' IDENT generics? ( ':' path ( '+' path )* )? '{' impl_item* '}'
const_item     ::= 'const' IDENT ':' type ( '=' expr )? ';'
mod_decl       ::= 'mod' IDENT ( ';' | '{' item* '}' )
use_decl       ::= 'use' use_tree ';'
use_tree       ::= ( use_seg '::' )* ( '*' | '{' ( use_tree ',' )* '}' | use_seg ( 'as' IDENT )? )
use_seg        ::= IDENT | 'self' | 'super' | 'crate'

// ---- attributes -----------------------------------------------------------------------------

attrs          ::= ( DOC_COMMENT | attr )*                                      // DOC_COMMENT: an outer doc comment (A.4, A.9)
attr           ::= '#' '[' path ( '(' ( attr_arg ',' )* ')' | '=' expr )? ']'
attr_arg       ::= literal | IDENT '=' literal | path

// ---- paths and generics ---------------------------------------------------------------------

path           ::= path_seg ( '::' path_seg )*
path_seg       ::= ( IDENT | 'self' | 'Self' | 'super' | 'crate' ) ( '::'? generic_args )?   // in an expression the '::' is required
generics       ::= '<' ( generic_param ',' )* '>'
generic_param  ::= IDENT ( ':' bound ( '+' bound )* )? ( '=' type )?
                 | 'const' IDENT ':' type ( '=' ( literal | block ) )?
bound          ::= path | path '(' ( type ',' )* ')' ( '->' type )?             // the second form: Fn(A, B) -> R
generic_args   ::= '<' ( generic_arg ',' )* '>'
generic_arg    ::= type | literal | '-' literal | block

// ---- types ----------------------------------------------------------------------------------

type           ::= type_base '?'*                                            // `T?` is `Option<T>` in every type position; `T??` is `Option<Option<T>>`
type_base      ::= path
                 | '(' ')' | '(' type ',' ( type ',' )* ')' | '(' type ')'
                 | '[' type ';' expr ']'
                 | 'fn' '(' ( type ',' )* ')' ( '->' type )?
                 | '_'

// ---- patterns -------------------------------------------------------------------------------

pat            ::= '|'? pat1 ( '|' pat1 )*
pat1           ::= '_'
                 | '..'                                                         // inside a tuple, tuple-struct or array pattern
                 | IDENT ( '@' pat1 )?
                 | pat_bound ( '..' pat_bound? | '..=' pat_bound )?            // alone: a literal or a path pattern
                 | '..=' pat_bound
                 | path '(' ( pat ',' )* ')'
                 | path '{' ( IDENT ( ':' pat )? ',' )* '..'? '}'
                 | '(' ( pat ',' )* ')'
                 | '[' ( pat ',' )* ']'
pat_bound      ::= '-'? ( INT_LITERAL | FLOAT_LITERAL ) | STRING | 'true' | 'false' | path

// ---- statements -----------------------------------------------------------------------------

block          ::= '{' stmt* expr? '}'
stmt           ::= ';'
                 | attrs 'let' pat1 ( ':' type )? ( '=' expr ( 'else' block )? )? ';'
                 | attrs expr ';'
                 | attrs block_expr ';'?
                 | value_item

// ---- expressions, loosest binding first -----------------------------------------------------

expr           ::= range_expr ( assign_op expr )?
assign_op      ::= '=' | '+=' | '-=' | '*=' | '/=' | '%=' | '&=' | '|=' | '^=' | '<<=' | '>>='
range_expr     ::= or_expr ( '..' or_expr? | '..=' or_expr )?
                 | '..' or_expr? | '..=' or_expr
or_expr        ::= and_expr ( '||' and_expr )*
and_expr       ::= cmp_expr ( '&&' cmp_expr )*
cmp_expr       ::= bitor_expr ( cmp_op bitor_expr )?
cmp_op         ::= '==' | '!=' | '<' | '>' | '<=' | '>='
bitor_expr     ::= bitxor_expr ( '|' bitxor_expr )*
bitxor_expr    ::= bitand_expr ( '^' bitand_expr )*
bitand_expr    ::= shift_expr ( '&' shift_expr )*
shift_expr     ::= add_expr ( ( '<<' | '>>' ) add_expr )*
add_expr       ::= mul_expr ( ( '+' | '-' ) mul_expr )*
mul_expr       ::= cast_expr ( ( '*' | '/' | '%' ) cast_expr )*
cast_expr      ::= unary_expr ( 'as' type_base '?'* )*                        // after `as`, a `?` is the operator: `x as T?` is `(x as T)?` (reading rule 3)
unary_expr     ::= ( '-' | '!' ) unary_expr | postfix_expr
postfix_expr   ::= primary postfix*
postfix        ::= '.' IDENT                                                   // a field
                 | '.' TUPLE_INDEX                                             // a tuple index (A.8 rule 17)
                 | '.' IDENT generic_args? args                                // method_call (B.3.2); generic_args after '::'
                 | args ( '{' ( IDENT ( ':' expr )? ',' )* '}' )?               // call; with the braces, an instance (B.3.2)
                 | '[' expr ']'
                 | '?'
args           ::= '(' ( argument ',' )* ')'                                    // `argument` (B.3.2) carries the forwarded `..name`
primary        ::= literal
                 | 'gnd'                                                        // the reference node (§6 rule 1)
                 | path
                 | struct_expr
                 | '(' expr ')'
                 | '(' ')' | '(' expr ',' ( expr ',' )* ')'                     // a tuple
                 | '[' ( expr ',' )* ']' | '[' expr ';' expr ']'               // an array
                 | block_expr
                 | closure
                 | 'return' expr? | 'break' expr? | 'continue'
literal        ::= INT_LITERAL | FLOAT_LITERAL | STRING | 'true' | 'false'
struct_expr    ::= path '{' ( IDENT ( ':' expr )? ',' )* '}'
closure        ::= ( '||' | '|' ( closure_param ',' )* '|' ) ( expr | '->' type block )
closure_param  ::= pat1 ( ':' type )?
block_expr     ::= block | if_expr | match_expr | while_expr | loop_expr | for_expr
if_expr        ::= 'if' cond block ( 'else' ( if_expr | block ) )?
cond           ::= 'let' pat '=' expr | expr                                   // no struct expression at the top (§1.5.17)
match_expr     ::= 'match' expr '{' match_arm* '}'                              // no struct expression at the top of expr
match_arm      ::= attrs pat ( 'if' expr )? '=>' ( block ','? | expr ',' | expr )   // the last form: the final arm only
while_expr     ::= 'while' cond block
loop_expr      ::= 'loop' block
for_expr       ::= 'for' pat1 'in' expr block                                  // no struct expression at the top of expr
```

Reading the value grammar:

1. The operator productions give the precedence and associativity of §1.5: a production lower in the list binds tighter, `cmp_expr` and `range_expr` do not chain, and `expr` assigns right to left.
2. In an expression path, generic arguments follow `::` (`idt::<Heat>(x)`); in a type they follow the name directly (`Bit<u8>`). A generic argument that is a single name is read as a `type`; name resolution finds the const parameter or constant it names (§3.8.5).
3. After `as type_base`, a `?` is the operator, not a part of the type: `x as T?` is `(x as T)?`, and a `T??` after `as` is the operator twice. To cast to `Option<T>` write `Option<T>` as the type. After `as type_base`, a `<` or `<<` belongs to the type: `a as u8 < b` is a parse error; write `(a as u8) < b`.
4. A struct expression, and the param block of an instance, are not allowed at the top level of the expression in the head of `if`, `while`, `match`, `for` and `on`, where the `{` opens the body (B.3.3 item 3).
5. A `block_expr` at the start of a statement is the whole statement: `{ a } - b;` is a block and then the statement `-b;`. Parenthesize a block that is an operand.
6. The operand of `return` and `break`, and the body of a closure without `-> type`, extend as far to the right as an `expr` can.
7. `>=`, `>>` and `>>=` are formed as A.10 rule 2 says. A tuple index is the token of A.8 rule 17, so `t.0.1` is two tuple indexes and `t.01` is `E0900`.
8. At the start of an operand `||` opens a closure without parameters. A `&`, `&&` or `*` at the start of an operand is not an operator: it is a reference form (B.3.6).
9. `(e)` is a parenthesized expression, `(e,)` a tuple of one field, and `(,)` is `E0900`. `(T)` is the type `T`, `(T,)` a tuple type. `(p)` is the pattern `p`.
10. `range_expr` derives no `a..=` without an upper bound: `1..=` is `E0900`.
10. In a `stmt`, the `;` after an expression may be left out only before the `}` that closes the block: the expression is then the value of the block (§1.7.1).
11. `signal` is an item of a module body and `on` of a `digital` block (B.3.2), never statements; written elsewhere they are reported by §10 rule 8.
12. A `value_item` in a `stmt` carries its own `attrs`.

> **Resolution.** B.3.7 writes out the grammar of every value form the parts use. It adds no construct: each production is a form of Part I.
