# Amendment draft: Appendix B (reference and grammar)

**Status**: draft of phase 0b (T14), read by the review of T21 against the design. Nothing here is in `docs/spec/` yet.
**Sources**: `principles.md` (T4: P1.2, P1.4, P1.16 to P1.18, P3.5, P4.3, P4.5, P5.1, P5.4, T1, the grammar items 1 to 11,
exceptions 4 and 13), `design.md` (the amendment plan, rows "0", "4", "5", "6" and "9"), `spec.md` (POS-01, STAGE-04,
NAME-11 to NAME-13, DIAG-01, TEXT-01), and the decisions CD-42 to CD-44, CD-97, CD-111, SC-14, SC-21.
**How to read it**: each block names the section of `docs/spec/appendix_b_grammar.md` it rewrites and gives the text as it
will read. A tag at the end of a sentence names the requirement or decision it states. Lands in: B.2 in phase 5 (T1 is
code then), the productions in phases 4 and 9, the text-only corrections (SC-21, SC-14) in phase 0.

---

## B.1 The mixed-signal constructs

B.1 counts what a reader must learn beyond Part I and Appendix H. The amendment moves the way a name is declared (P1.1: a
keyword or a declaration of some crate) and changes no construct that a model writes, so the total stays **60**. Four
entries change, and one count moves:

1. **`gnd` is a contextual keyword** (A.1). Row 47 reads: `gnd` | contextual keyword | the reference node of every continuous
   nature, a name no item and no binding may take (`E0457`) | §6 rule 1. In B.1.1 the row "contextual keywords" counts 7
   (`analog`, `digital`; `potential`, `flow`, `value`; `alias`; `gnd`) and the row "names" counts 4 (the ABI strings `"osdi"`
   and `"cosim"`, the reserved streams `sim` and `checks`). The total is unchanged. [NAME-05; SC-9]
2. Row 17 reads "optional trailing parameters | call rule | a trailing parameter whose type implements `Omittable` may be
   left out; for `T?` it is `None`" and row 18 is unchanged. The words "`Option` parameters" go. [CALL-01; P5.1, A3]
3. Row 41 (`temperature`) reads "the run's temperature, an `f64?`" and every other cell that says `Option<T>` for a model's
   type reads `T?` (`Option<T>` stays the name of the type in H.4 and §22.11). [NAME-13; P1.18]
4. Rows 20 to 24, 29 to 31, 39 to 43 and 60 are declarations of `std::core` marked `extern "intrinsic"` (P1.2): a `struct`,
   a `trait`, a `fn`, a `module`. B.1 lists them because a reader must learn them, not because the compiler names them. A
   sentence is added under the table: "A construct of kind type, trait, event, analog or environment is a declaration of
   `std::core` that the engine implements; it is found by the name rules of §3.4 and shadowed like any prelude name." [NAME-01,
   NAME-02; CD-74]

---

## B.2 Where each thing is allowed (replaced by the print of T1)

B.2.1 to B.2.3 are replaced. The three tables they held (items and statements, expressions, loops and instances) were three
descriptions of one fact, the position of an expression, and they disagreed in places. The one description is table T1
(P4.3), and **B.2.1 is T1**: the normative table of positions, cited across the specification as "T1 row n". `POSITIONS` in
`piperine-language` is the same table as Rust data, and a guard compares it with B.2.1, so the two cannot differ. [POS-01 to POS-04;
P4.3]

### B.2.1 Positions

A construct used outside the positions this table admits is an elaboration error, reported with the code of its row. "Admits"
is the latest stage of P4.1's order (`const` < `param` < `analysis` < `discrete` < `solve` < `continuous` < `linearized`);
"Emits" is whether `emit` may stand there; "Places" is whether an instance may be placed there. The word "dagger" in a row means a
param read there is structural (§8.1.2).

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
| 20 | body `let`; argument of a value input; result expression; event head of `on`; the other inputs of the core modules, the input of `last_accepted` included (its result is `solve`, so it has no direct dependence on its input, §8.3.5) | `continuous` | no | yes | `E0450` (reworded: "an expression of stage `linearized` outside `analog`, written there or reached through a function") |
| 21 | connection of a carrier or node port | a reference (identity only) | no | no | `E0133`; an expression at an `out` port `E0314`, at a carrier port that is no `in` port `E0315` |
| 22 | reaction body: guard, statements, the value and the `after` of a commit, the field values of an `emit` | `continuous` | yes | no (`E0350`, an event source included) | `E0450` |
| 23 | `analog` block: statements, the right side of `+>`, the field values of an `emit` | `linearized` | yes, a trace: never `sim`, `checks` (`E0603`) | yes | none |
| 24 | body of a `fn`, a method, a closure | what the call site admits, at most `continuous` | if the call site does | no (`E0350`) | `E0450` for `linearized`; otherwise, at the call, the code of the caller's position |

`emit` where the position does not emit is `E0601`. `<-` and `+>` in a block of the wrong kind are `E0404`, in a `fn` `E0121`.
[POS-01 to POS-04; STAGE-03]

### B.2.2 What follows from the table

The old B.2.2 listed which expression forms stand in which position. Each is now a consequence of the stage of the form
(P4.1) against the "Admits" column, and is no longer written out. The statements the old tables made that a reader still
looks for:

1. A probe, a read of a discrete carrier, `now()`, `freq()`, `gmin()`, `source_scale()` and `is_static()` have the stages
   `continuous`, `discrete` and `solve` that P4.1 gives them, so a definition (row 12, `discrete`) reads no probe and a
   reaction (row 22, `continuous`) reads them. `temperature()`, `simparam(..)`, `analysis(..)` and `multiplicity()` are
   `analysis`, so they stand wherever `analysis` or later is admitted and in no `const` position (rows 1 to 7). [STAGE-01,
   STAGE-02; P4.1]
2. `ddx`, `ac_stim` and `bound_step` stand in the `analog` block, written there (row 23); a body `let`, a value input, a
   reaction and the body of a `fn` admit at most `continuous` (row 20, 22, 24), and the `fn` row excludes a `ddx` by exception
   12. [STAGE-06; CD-64]
3. Placing a module is allowed where "Places" says yes and nowhere else: a placement in a reaction body or in a `fn` is
   `E0350`, an instance in a `for` whose trip count is not `const` is `E0351` (row 18). Placing `cross` or `at` in an
   `analog` block is a placement like any other there; in a reaction body it is `E0350` (`E0443` is retired). [ELAB-06;
   P2.7]
4. A generation `for` or `if` (rows 3 and 4) unrolls over `const` values, one instance per iteration; under a `const`
   condition an `if` or `match` in `analog` elaborates one arm (P3.7), and under any other every arm exists. [EVAL-06; P3.7]
5. The environment functions are not elaboration constants: none of them stands in a `const` position. [P4.1]

### B.2.3 Notes (kept from the old B.2.1)

1. Inside a block or a `fn`, a `let` declares a value-level local, and every local may be assigned again (§1.5.12). A body
   `let` of a module is not a local (§8.2.12). Locals are allowed wherever statements are.
2. A reaction reads a body `let` that names an instance. It does not place one (§8.3.4, `E0350`).
3. `nature`, `module`, `alias`, `analog for` and `digital for` are items at namespace scope: a file or an inline `mod`. A block
   may sit in any namespace of its module's file (§3.4.3). An `alias` in a module body, a block or a `fn` is `E0383`
   (§8.6.1). *(Other drafts and G.73 cite this note as "B.2 note 3".)*
4. `after` is allowed on a definition and on a commit, nowhere else.

[POS-01; TEXT-01]

---

## B.3 The grammar

### B.3.1 Conventions, one Resolution amended

Convention 3 stays: "`( X ',' )*` denotes a comma-separated list of `X`. The comma after the last element is optional."

> **Resolution.** Convention 3 fixes the reading of every list in this grammar. **A list with no element has no comma: `(,)`
> and `f(,)` are not derived and are `E0900`. The same holds for the field list of a struct expression and the names of a
> behavior block.** Read literally, the design's productions would require a comma after the last element, which its own
> examples omit.

[CD-42, CD-43; DIAG-01]

### B.3.2 Productions

Only the productions that change are given; every other production is as in `docs/spec/appendix_b_grammar.md`. A change is
tagged at the line.

```
// ---- the file -------------------------------------------------------------------------------

file           ::= INNER_DOC* item*                                          // SC-21: the inner docs of A.9 rule 5

// ---- natures, bundles, functions ------------------------------------------------------------

impl_block     ::= 'impl' generics? type ( 'for' type )? '{' impl_item* '}'  // SC-21: `impl<T, const N: usize> [T; N]`, a type and not a path
fn_decl        ::= ( 'extern' STRING )? 'fn' IDENT generics? '(' ( fn_param ',' )* ')' ( '->' type )? ( 'where' expr )? ( block | ';' )
                                                                              // `const fn` leaves the grammar (P3.5)
fn_param       ::= attrs ( 'self' | IDENT ':' type | '..' IDENT ':' type )    // attrs: `#[stage(S)]` in `std` alone (P4.5); E0904 for any other

// ---- calls ----------------------------------------------------------------------------------

argument       ::= expr | IDENT ':' expr | '..' IDENT                            // §3.2.15
args           ::= '(' ( argument ',' )* ')'                                    // SC-21: the forwarded `..name` was missing from B.3.7's `args`
instance       ::= callee args ( '{' ( IDENT ( ':' expr )? ',' )* '}' )?
callee         ::= path | call | '(' expr ')'                                   // SC-21: no `generic_args?` after `path`; a `path` carries its own (`path_seg`)
template       ::= path '{' ( IDENT ( ':' expr )? ',' )* '}'                    // SC-21: likewise

// ---- modules --------------------------------------------------------------------------------

module_item    ::= attrs 'pub'? ( param | signal_decl | 'let' pat1 '=' expr ';' )   // SC-21: `pat1`, as the `let` of `stmt`
                 | attrs place '=' expr ( 'after' expr )? ';'
                 | gen<module_item>

// ---- behavior -------------------------------------------------------------------------------

behavior_block ::= attrs 'analog'  names? 'for' path generic_args? '{' ( stmt | contribution )* '}'     // CD-43: `attrs`, so a doc comment is legal here
                 | attrs 'digital' names? 'for' path generic_args? '{' digital_item* '}'
names          ::= '<' IDENT ( ',' IDENT )* '>'                                  // no trailing comma (CD-43)

// ---- attributes (the closed table of A.1, one production per row) ----------------------------

attr_derive     ::= '#' '[' 'derive' '(' ( path ',' )* ')' ']'                   // the derivable set of A.1; `RecordValue` is never written
attr_repr       ::= '#' '[' 'repr' '(' UINT_TYPE ')' ']'                         // UINT_TYPE: `uN`; on an enum
attr_derivative ::= '#' '[' 'derivative' '(' ( path ',' )* ')' ']'               // on an extern "C" fn
attr_link       ::= '#' '[' 'link' '(' STRING ( ',' IDENT '=' STRING )* ')' ']'  // on an extern module
attr_doc        ::= '#' '[' 'doc' '=' STRING ']'                                  // the form of a doc comment (A.4)
attr_stage      ::= '#' '[' 'stage' '(' STAGE ')' ']'                            // on an extern "intrinsic" item or its parameter, in `std` alone
STAGE           ::= 'const' | 'param' | 'analysis' | 'discrete' | 'solve' | 'continuous' | 'linearized'
```

[CD-43, CD-44; STAGE-04; SC-21 for the lines so tagged]

`alias_decl` and `reaction` are as they are. `names` repeats the module's generics: B.3.3 item 14 is the check that `names` is the module's list. A doc comment or an attribute
before `analog for` or `digital for` is **legal** and is kept in the metadata of the block (A.4 rule 1); the trailing comma in
`analog<T, U,>`, `flip flip B` and a trailing expression in an `analog` block are `E0900`. [CD-43]

### B.3.3 Reading the grammar, items changed

4. A `place` takes no parentheses, in a definition and in a commit alike: `(q) = 1;` and `(q) <- 1;` are parse errors
   (`E0900`). A tuple index is not a `.IDENT` step: `q.0 = 1;` and `q.0 <- 1;` are parse errors too, **and all four forms give
   the one message "expected a place", whether the statement stands in a module body or in a block** (before this, `q.0 = 1;`
   in a module body said "expression statement in a module body", `E0404`, which does not name the fault). A `place` names
   levels: a commit to `st.n` or `sh[3]` writes those levels of the carrier and no others. [CD-97]
6. `value_item` is the item of the value language (B.3.7): `fn`, `struct`, `enum`, `trait`, `impl`, `const`, `mod`, `use`.
   Their `struct_field`, `impl_block` and `fn_decl` are the productions above. *(`const fn` is not among them: `const` begins
   a `const_item` only.)* [P3.5]

Constraint 10 reads (the second half is new): "The body of an `extern` module holds `param` items only, and no result; the body
of an `extern "intrinsic"` module is empty (§8.5). An `extern "intrinsic"` item of any kind, and `#[stage]`, stand in the
crate `std` alone (`E0125`)." [STAGE-04; P1.2]

### B.3.5 Amendments to the design's listing, rows changed and added

| # | Production | Change | Required by |
| --- | --- | --- | --- |
| 3 | `fn_decl`, `fn_param` | **the optional `const` is removed**; `self` as a parameter; a named variadic `..name: F` (§3.2.11); an `attrs` on a parameter (for `#[stage]`) | `pub fn celsius(self)` (§3.1); P3.5, P4.5 |
| 11 | `trait_decl` | new: `( 'extern' STRING )?` in front, `extern "intrinsic" trait` in `std` | P1.2, P1.4 |
| 12 | `type`, `cast_expr` | new: the type form `T?` and its reading after `as` (B.3.7) | P1.18 |
| 13 | `impl_block` | `type`, not `path generic_args?`, after `impl` and `for` | SC-21 |
| 14 | `args`, `callee`, `template`, `struct_expr`, `module_item`, `file` | six corrections to what the parser does (B.3.2, B.3.7) | SC-21 |
| 15 | `behavior_block` | `attrs` in front | CD-43 |
| 16 | `attr_repr`, `attr_doc`, `attr_stage` | new: one production per attribute row | CD-44, P4.5 |
| 17 | `postfix` | the tuple index is the token `TUPLE_INDEX` of A.8 rule 17 | CD-111 |

> **Resolution.** Rows 11 to 17 add no construct to B.1: the first is a form of a declaration `std` already makes (P1.2), the
> second is type syntax for `Option<T>`, and the rest make the grammar say what the parser reads.

### B.3.6 Forms that are not part of the language

The table gains two rows and one row narrows. The row for raw-pointer types stays `E0900`; the `E0101` row of §1 now says so
([A.6](appendix_a_lexical.md), SC-14).

| Form | Reported as | Write instead |
| --- | --- | --- |
| `const fn` (`const fn f() {}`) | `E0900` | `fn f() {}`: any function whose call the evaluator finishes is callable in a const context (§3.9) |
| attributes and doc comments on a generic parameter or a struct-literal field (`fn f<#[a] T>()`); a doc comment on a parameter; an attribute other than `#[stage]` on a parameter | `E0900` (the first two), `E0904` (the attribute on a parameter) | the attribute or comment on the item |
| references and borrows (`&T`, `&mut T`, `&x`, `&&x`, `*x`, a `&p` pattern, `&self`, `&mut self`), and `unsafe`, `async`, `await` and `dyn` | `E0101` | the value itself: every value is copied where it is used (§1.4.6) |

The rows for `type` aliases, associated types, `static`, trait-bound `where`, `impl Trait`, qualified paths, restricted
visibility, loop labels, pattern parameters, the markers `mut`, `ref` and `move`, half-open range patterns, a leading `::`,
inner attributes, the never type, raw-pointer types, named function-pointer parameters, `union`, `extern` blocks and
`extern crate` are as they are. [P3.5; P4.5; SC-14; SC-21]

The sentence "A front end cannot reject struct-update syntax in a template (§8.4) ... at parse: the grammar has no production
for them, so they are ordinary syntax errors" stays for a template; a struct expression with `..` (`S { a, .., }`) is `E0900`
at parse like any form the grammar does not derive. [CD-42]

### B.3.7 The value grammar, productions and reading rules changed

```
trait_decl     ::= ( 'extern' STRING )? 'trait' IDENT generics? ( ':' path ( '+' path )* )? '{' impl_item* '}'

type           ::= type_base '?'*                                            // `T?` is `Option<T>` in every type position (P1.18); `T??` is `Option<Option<T>>`
type_base      ::= path
                 | '(' ')' | '(' type ',' ( type ',' )* ')' | '(' type ')'
                 | '[' type ';' expr ']'
                 | 'fn' '(' ( type ',' )* ')' ( '->' type )?
                 | '_'

cast_expr      ::= unary_expr ( 'as' type_base '?'* )*                        // after `as`, a `?` is the operator: `x as T?` is `(x as T)?` (rule 3)

postfix        ::= '.' IDENT                                                   // a field
                 | '.' TUPLE_INDEX                                             // a tuple index (A.8 rule 17)
                 | '.' IDENT generic_args? args                                // method_call (B.3.2); generic_args after '::'
                 | args ( '{' ( IDENT ( ':' expr )? ',' )* '}' )?               // call; with the braces, an instance (B.3.2)
                 | '[' expr ']'
                 | '?'

struct_expr    ::= path '{' ( IDENT ( ':' expr )? ',' )* '}'                   // SC-21: no `generic_args?`; the path carries them. No `..` (CD-42)
```

**Reading rule 3** reads: "After `as type_base`, a `?` is the operator, not a part of the type: `x as T?` is `(x as T)?`, and a
`T??` after `as` is the operator twice. To cast to `Option<T>` write `Option<T>` as the type. After `as type_base`, a `<` or
`<<` belongs to the type: `a as u8 < b` is a parse error; write `(a as u8) < b`." [NAME-13 AC 3, AC 4; P1.18]

**Reading rule 7** reads: "`>=`, `>>` and `>>=` are formed as A.10 rule 2 says. A tuple index is the token of A.8 rule 17, so
`t.0.1` is two tuple indexes and `t.01` is `E0900`." [CD-111]

**Reading rule 9** reads: "`(e)` is a parenthesized expression, `(e,)` a tuple of one field, and `(,)` is `E0900`. `(T)` is
the type `T`, `(T,)` a tuple type. `(p)` is the pattern `p`." [CD-42]

**Range expressions.** `range_expr` is unchanged and derives no `a..=` without an upper bound: `1..=` is `E0900`. [CD-42]

---

## Grammar kept as grammar: where each item is stated

The eleven items of `principles.md` ("Grammar kept as grammar") are each stated in the section of their form, and Appendix B
states these: item 2 (`path(..)` and `path { .. }` by what the path resolves to), in B.3.3's classification table; item 3
(`nature`, `module`, `alias` and behavior blocks at namespace scope), in B.2.3 note 3; item 4 (a behavior block repeats its
module's generics), in B.3.3 item 14; item 5 (`after`), in B.2.3 note 4; items 6 and 7 (the place of a definition takes no
parentheses; the left side of `+>` is a probe call), in B.3.3 items 4 and 13; item 8 (the Rust forms), in B.3.6; item 9 (the
attribute table and the quantity keys are closed), in B.3.2's attribute productions and A.1; item 11 (the type form `T?`), in
B.3.7 reading rule 3. Items 1 and 10 (the contextual `analog` and `digital`; the path keywords) are Appendix A's. [EXC-01;
EX-S]
