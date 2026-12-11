# Amendment draft: Appendix A (lexical structure)

**Status**: draft of phase 0b (T13), read by the review of T21 against the design. Nothing here is in `docs/spec/` yet.
**Sources**: `principles.md` (T4: P1.1 to P1.6, P1.12, P1.15 to P1.18, P4.5, T3, the code map, exceptions 4 and 13),
`design.md` (the amendment plan, rows "0", "4" and "9"), `spec.md` (NAME-01, NAME-05, DIAG-01, TEXT-01), and the
decisions CD-39 to CD-44, CD-96, CD-103, CD-111, SC-14, SC-19, SC-20, SC-21 and SC-27.
**How to read it**: each block names the section of `docs/spec/appendix_a_lexical.md` it rewrites, then gives the text as it
will read. The tag at the end of a sentence names the requirement or decision it states; a sentence with no tag restates
the one before it. "Lands in" follows the amendment plan: the lexer rules and A.4 land in phase 9 (T-ids of that phase),
the contextual keyword, rule 8 and the attribute table land in phase 4, the text-only corrections (A.2 rule 5, the `r#out`
example, A.6) land in phase 0 itself.

**Two readings of the plan, settled here.**

- The plan says "A.4 (attribute forms, `stage`, `TableRow` derivable)". The table of attributes is in A.1 today, under the
  heading "Attributes", and A.4 is the doc-comment section (the decisions cite its rule 1 for the doc on a behavior block,
  CD-43). This draft amends the table where it stands (A.1) and A.4 rule 1 where it stands; it moves nothing. [T3; SC-14]
- CD-111 says the tuple-index rule is "one rule in A.8". It is written once, in A.8 (rule 17 below); Appendix B's draft
  (T14) cites it and states only the production. [CD-111]

---

## A.1 Source text and tokens

### The keyword table: one row added

The row for contextual keywords gains `gnd`. The table reads (only the contextual rows shown; the other rows are as today):

| Class | Words | Reserved |
| --- | --- | --- |
| contextual keywords | `analog`, `digital` | only before `for` or `<` at item position |
| contextual keywords | `potential`, `flow`, `value` | only as a field name inside a `nature` declaration |
| contextual keywords | `alias` | only before an identifier, at the start of an item, a module body item or a statement ([§8.6](part_iii_structure.md#86-aliases)) |
| contextual keywords | `gnd` | wherever a value name is read: it is the literal of the reference node of every continuous nature ([§6](part_ii_carriers.md#6-continuous-carriers) rule 1). It is the one contextual keyword that no item and no binding of a value may take (rule 6 below) |

[NAME-05; SC-9, CD-56, CD-60]

### Rule 6 (contextual keywords), one sentence added

> 6. A contextual keyword is an ordinary identifier outside its context. `potential` and `flow` are also the names of the
>    generic probes ([§6](part_ii_carriers.md#6-continuous-carriers)). `alias` is an identifier wherever no identifier follows
>    it: `alias: f64;`, `let alias = 1;`, `use a::b as alias;` and `fn alias()` keep the name. Where an identifier follows
>    it, it opens an alias item; in a module body, a block or a function that item is `E0383`
>    ([§8.6.1](part_iii_structure.md#86-aliases)). **`gnd` has no context in which it is an ordinary identifier as a value
>    name: an item of any kind (a `mod` included), a port, a signal, a `let`, a param, a function or closure parameter, a loop
>    variable and a pattern binding named `gnd` are `E0457`. A field and an enum variant named `gnd` stay legal: they are read
>    after `.` or `::`, never as a value name.** [NAME-05; SC-9, CD-56, CD-60]

(The original rule 6 has no "`gnd`" sentence; the bold sentence is the addition. Exception 13 of `principles.md` is the
statement of this one name reserved in one name space only, and this sentence is where the specification says "exception".)

### Rule 8 (core names), rewritten

The rule that said "`gnd`, `Nature` and `str` are core names, as are `inf`, and `settle`, the environment functions and the
core primitives of §14, which `std::core` declares. No core name is a keyword." is replaced by:

> 8. Every name a model can write is a keyword (this section) or a declaration of some crate; there is no third kind.
>    `Nature`, `str`, `bool`, `Event`, `uN`, `iN`, `fN`, `inf`, `settle`, the environment functions and the core primitives of
>    [§14](part_iv_behavior.md#14-core-primitives) are declarations of `std::core` (§3 rule 10), so they are shadowed like any
>    prelude name ([§3.4.8](part_i_values.md#34-names-and-scope)). `gnd` is not a core name: it is the contextual keyword of the
>    table above. No other word of this rule is a keyword. [NAME-01, NAME-05; SC-18, CD-60, CD-74]

### The `r#out` example, corrected

The example that follows the "Resolution. `out` is reserved" note declared a `bool` signal with no initial value, which
§3.3.4 refuses (`E0187`). It reads, and is a complete program that `piperine check` accepts:

```rust
nature Bit { value: bool }
module Gate() {
    signal r#out: Bit = false;
    let y = r#out;
}
```

[SC-20; TEXT-01 AC 2: the guard runs `check` over every example marked as a complete program]

### The Resolution on reserved words, narrowed

The sentence "Using one where no production accepts it is a parse error (`E0903`); so is a value keyword outside its
productions." is narrowed to the reading the code row of §1 already gives:

> Using a reserved word where no production accepts it is a parse error (`E0903`); so is a value keyword outside its
> productions. Four reserved words are the forms that [§1](part_i_values.md#1-value-types) rule 2 leaves out and are
> reported under that rule's code instead: `unsafe`, `async`, `await` and `dyn` are `E0101`. `mut`, `ref` and `move` are
> `E0903` at the word, and [B.3.6](appendix_b_grammar.md#b36-forms-that-are-not-part-of-the-language) says what to write.

[SC-21 (one of its six points; the other five are productions and are in Appendix B's draft)]

### The attributes table, amended

The table of recognized attributes (the one after "Attributes. An attribute is `#[path]`...") becomes the closed table of
forms of T3. The form of each row is checked, not only the name: the wrong form is `E0904`, as is a listed attribute on
the wrong kind of item. [CD-44, CD-103; T3, which keeps the attribute table closed and gains `TableRow` and `stage`]

| Attribute | Form | On | Defined in |
| --- | --- | --- | --- |
| `#[derive(…)]` | a parenthesized list of paths: `Repr` and the traits of [Appendix H](appendix_h_library.md) that H.8 lists as derivable (`PartialEq`, `Eq`, `PartialOrd`, `Ord`, `Hash`, `Debug`, `Default`) and `TableRow`; `RecordValue` is never written (`E0904`), a struct or an enum is one without it | `struct`, `enum` | [§2](part_i_values.md#2-repr) |
| `#[repr(uN)]` | one unsigned integer type in parentheses | `enum` | [§2](part_i_values.md#2-repr) |
| `#[derivative(f, …)]` | a parenthesized list of paths | `extern "C" fn` | [§3](part_i_values.md#3-functions) rules 2 and 11 |
| `#[link(…)]` | a string, then `key = "value"` pairs | `extern` module | [§8.5](part_iii_structure.md#85-run-settings-and-extern-modules) |
| `#[doc = "…"]` | `= string` only: `#[doc("x")]` and `#[doc]` are `E0904` | any item | A.4: the form a doc comment stands for |
| `#[stage(S)]` | one of `const`, `param`, `analysis`, `discrete`, `solve`, `continuous`, `linearized` | an `extern "intrinsic"` item, or a parameter of one, in `std` alone | [§3](part_i_values.md#3-functions) rule 10; P4.5 |

`#[derive = "Repr"]` and `#[repr = "u8"]` are `E0904` for the same reason: the form is the one of the row. `#[stage]` outside
`std` is `E0125`, whose row gains it (`principles.md`, code map); on an item of `std` that is not `extern "intrinsic"` it is `E0904`, a listed attribute on the wrong kind of item. There is
no `#[needs]`. [CD-44, CD-103; STAGE-04; T3]

The Resolution that follows the table reads "An attribute that is not in this table is an error". It reads, with the code:

> **Resolution.** An attribute that is not in this table is `E0904`, `#[cfg]` and `#[allow]` included: a design has one
> elaboration and the language has no lints. Attributes are not an extension point ([G.61](appendix_g_scope.md)).

[DIAG-01; CD-44]

---

## A.2 SI-suffixed reals

### Rule 5, corrected

> 5. Only decimal literals take an SI suffix. In `0xf` the letter is a hexadecimal digit, and in `0b1a` it is an SI suffix on a
>    non-decimal literal (`E0902`, A.6).

The rule gave `E0900`; A.6 gave `E0902` for the same literal. The table wins, because `E0902` is the code of "a malformed SI
literal: ... on a non-decimal literal". [SC-19]

### Rule 8, widened

> 8. A literal out of range is `E0909`: an SI-suffixed float whose nearest `f64` is infinite (a 310-digit number followed by
>    `T`; an unsuffixed float is read in the format of its position, so `1e999` is `E0909` as an `f64` and is the finite value
>    it names as an `f128`, A.8 rule 8), and an integer that exceeds `2^N - 1` with a suffix `uN`, `2^(N-1)` with a suffix
>    `iN`, `2^128 - 1` without a suffix, **or the integer type its position gives it ([§1.4.2](part_i_values.md#14-typing-inference-and-conversion)),
>    which is found at elaboration, when the position's type is known**: `let a: u8 = 300;` is `E0909`. The token is still
>    produced.

[SC-27]

---

## A.4 Doc comments

### Rule 1, one sentence changed

The sentence "Neither goes on a parameter, a generic parameter or a struct-literal field" and the list before it change in two
ways. A behavior block takes attributes and doc comments (CD-43), and a parameter takes the one attribute `#[stage(S)]`, in
`std` alone (P4.5):

> 1. A doc comment, like an attribute, attaches to the node that follows it: a module, a port, a param, a signal, a `let`, a
>    nature, a type, a function, **an `analog for` block and a `digital for` block**. Beyond these, an attribute may precede
>    every statement, a reaction, a definition, a generation `for` or `if`, a nature field, a contribution and a commit; a doc
>    comment is an attribute and goes in the same places. **The doc of a behavior block is kept in the metadata of that block,
>    beside the module it is `for` ([§21](part_vi_io.md#21-metadata)).** Neither goes on a generic parameter or a struct-literal
>    field, and a doc comment goes on no parameter ([B.3.6](appendix_b_grammar.md#b36-forms-that-are-not-part-of-the-language)).
>    **The one attribute a parameter takes is `#[stage(S)]` (A.1), on a parameter of an `extern "intrinsic"` item in `std`;
>    any other attribute on a parameter is `E0904`.** A doc comment followed by `}`, by `else` or by the end of input documents
>    nothing and is `E0900`.

[CD-43 (the user: "Doc comment permitido para a implementação"); STAGE-04; DIAG-01]

---

## A.6 Errors

The table changes in five rows, and one note is added. Rows not named are as today.

| Code | Condition | Phase |
| --- | --- | --- |
| `E0900` | a syntax error no other row names: an unexpected token (the message names the token found and the constructs expected), an unterminated block comment or string literal, an unexpected character, an unknown literal suffix, an unmatched closing delimiter, or source that is not valid UTF-8; **and the literal and value forms that no production derives: an upper-case base prefix (`0X`, `0O`, `0B`), a prefixed literal with no digit (`0x_`, `0b_`, `0o__`), a `\u{…}` with no digit first or with more than six digits, `(,)`, `1..=`, a struct expression with `..` (`S { a, .., }`), a trailing comma in the names of `analog<T, U,>`, `flip flip`, a trailing expression in an `analog` block, a tuple index with a leading zero, an underscore or a suffix (A.8 rule 17), and a place that is a tuple index (`q.0 = 1;`)** | parse |
| `E0902` | a malformed SI literal: a suffix with an exponent, with a type suffix, or on a non-decimal literal (`0b1a`) | parse |
| `E0904` | an attribute that A.1 does not list, **a listed attribute written in a form its row does not give**, or a listed attribute on the wrong kind of item | elaboration |
| `E0909` | a float literal whose nearest `f64` is infinite, or an integer literal that exceeds its suffix type or, without a suffix, 128 bits (parse); an integer literal that exceeds the type its position gives it (elaboration) | parse; elaboration |
| `E0910` | nesting deeper than 256 levels (delimiters, blocks, prefix operators, closures, `return` and `break` operands, type arguments), or more than 4096 chain links summed over the tokens of one statement (binary operators, postfix `.`, call, index, `as` and `?`, and `else if` arms, the links of each arm's condition included) | parse |

[CD-39, CD-40, CD-41, CD-42, CD-43, CD-97, CD-111 (the `E0900` row); CD-44 (`E0904`); SC-19 (`E0902`); SC-27 (`E0909`); CD-96
(`E0910`)]

**CD-96, stated for the reader.** The bound protects the parser; it is not a promise to the user. It counts the links of a
whole statement, so the practical limit of an `else if` chain is about 2048 arms with one comparison each. [CD-96]

**The `E0101` row.** A raw-pointer type (`*const T`, `*mut T`) is `E0900`, as
[B.3.6](appendix_b_grammar.md#b36-forms-that-are-not-part-of-the-language) says. The `E0101` row of §1 carries the matching
words "(a raw-pointer type is `E0900`, B.3.6)" and cites `await` among the reserved words of the narrowed Resolution of A.1;
those two edits are in Part I's draft (T5), and this draft repeats the sentence so that the two cannot disagree. [SC-14,
SC-21]

> **Resolution.** `E0906` and `E0908` stay retired (§0.2: numbers are not reused). *(unchanged)*

---

## A.8 Literals

### The production of the `\u` escape (CD-41)

The line `'\u{' HEX_DIGIT ( HEX_DIGIT | '_' )* '}'` of the `ESCAPE` production is replaced by a form that carries the limit:

```
ESCAPE        ::= ...
                | '\x' OCT_DIGIT HEX_DIGIT
                | '\u{' UNICODE_DIGITS '}'
UNICODE_DIGITS ::= HEX_DIGIT ( '_'* HEX_DIGIT ){0,5} '_'*       // one to six digits, the first position a digit
```

`{0,5}` means at most five repetitions. Underscores are ignored and do not count as digits. [CD-41]

### Rules changed or added

> 1. An integer literal is written in decimal, or with the prefix `0x` (hexadecimal), `0o` (octal) or `0b` (binary). The prefix
>    is lower case: **`0X`, `0O` and `0B` are not prefixes. After a leading `0`, the letter is a suffix that no rule gives,
>    so each is an unknown literal suffix (`E0900`, rule 9).** A hexadecimal digit is in either case. [CD-39]
>
> 2. An underscore between or after digits is ignored: `1_000_000` is `1000000`. A literal starts with a digit, and a prefixed
>    literal has at least one digit after the prefix, **a real digit and not an underscore: `0x_`, `0b_` and `0o__` are
>    `E0900`.** [CD-40]
>
> 11. *(the escape list, the last clause)* `\u{H…}` the Unicode scalar value with that hexadecimal code (**one to six digits,
>     the first position a digit, so `"\u{00000041}"` and `"\u{_41}"` are `E0900`**). Any other escape is `E0900`. [CD-41]

A new rule closes the integer rules:

> 17. **Tuple indexes.** After the `.` of a field access, a tuple index is a sequence of decimal digits with no `_`, no suffix
>     and no leading zero: `0`, or a digit from `1` to `9` followed by any digits. `t.01`, `t.0x1`, `t.1u8` and `t.1_0` are
>     `E0900`. This is the rule of Rust and the one a reader expects. `t.0.1` is two tuple indexes (A.10 and B.3.7 reading
>     rule 7). [CD-111]

The production of `postfix` that reads a tuple index (`'.' INT_LITERAL`) becomes `'.' TUPLE_INDEX` in Appendix B (T14), with

```
TUPLE_INDEX   ::= '0' | NONZERO_DIGIT DEC_DIGIT*      // no '_', no suffix; DEC_DIGIT is a digit with no underscore
```

[CD-111]

---

## A.10 Punctuation

Two rows of the table change, because the operators `&&`, `||` and `?` are the functions of `std` traits and the type form
`T?` shares the token:

| Tokens | Use |
| --- | --- |
| `&&` `\|\|` | the operators of the traits `LogicalAnd` and `LogicalOr` ([§1.5](part_i_values.md#15-expressions), [H.10](appendix_h_library.md)); `\|\|` also opens a closure without parameters |
| `#` `@` `_` `?` | attribute; pattern binding; wildcard and inferred type; the `?` operator, the function of `Try` ([§1.8.14](part_i_values.md)), and the postfix of the type form `T?`, which is `Option<T>` ([B.3.7](appendix_b_grammar.md#b37-the-value-grammar)) |

[NAME-11, NAME-12, NAME-13; A1, A2, A3]

---

## What this draft does not touch

A.3 (retired), A.5 (two operators), A.7 (identifiers), A.9 (whitespace and comments) and the keyword table's other rows are
as they are today. The lexer rules of CD-42 and CD-43 that are productions (`(,)`, `1..=`, `S { a, .., }`, `flip flip`, the
trailing comma, the trailing expression) are stated as refusals in the `E0900` row above and as productions in Appendix B's
draft (T14). The count of "contextual keywords" and of "names" in B.1.1 moves with the `gnd` row; that count is Appendix B's.
