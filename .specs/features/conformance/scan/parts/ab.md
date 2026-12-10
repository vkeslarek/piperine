# Conformance scan, part `ab`: Appendix A (lexical) and Appendix B (grammar, placement)

Coverage, notes and what was not covered. The findings of this part are entries of `../divergences.md` (CD) and `../self_contradictions.md` (SC):

| Finding | Entry | Title |
| --- | --- | --- |
| `ab-1` | CD-37 | `cross` and `at` placed in a `fn` body are accepted |
| `ab-2` | CD-38 | `ddt` and `delay` placed in a definition or an `in` argument are accepted |
| `ab-3` | CD-77 | forms the grammar derives are refused by `Unswept` rows with no GAPS owner |
| `ab-4` | CD-39 | upper-case radix prefixes `0X`, `0O`, `0B` are accepted |
| `ab-5` | CD-40 | a prefixed literal with no digit (`0x_`, `0b_`, `0o__`) is accepted as 0 |
| `ab-6` | SC-19 | `0b1a` is `E0900` in A.2 rule 5 and `E0902` in A.6; the code and its test say `E0902` |
| `ab-7` | CD-41 | `\u{...}` takes more than six digits and a leading underscore |
| `ab-8` | CD-42 | value forms no production derives are accepted: `(,)`, `1..=`, `S { a, .., }` |
| `ab-9` | CD-43 | hardware forms no production derives are accepted |
| `ab-10` | CD-44 | an attribute's shape is not checked: `#[doc("x")]`, `#[doc]`, `#[derive = "Repr"]`, `#[repr = "u8"]` |
| `ab-11` | CD-96 | `E0910` counts the links of each `else if` condition into the chain |
| `ab-12` | SC-20 | the A.1 example of `r#out` is refused by `piperine check` |
| `ab-13` | SC-21 | places where two parts of the grammar disagree (the code follows one of them) |
| `ab-14` | CD-97 | `q.0 = 1;` in a module body is `E0404`, not the parse error of a bad place |
| `ab-15` | CD-111 | what integer token a tuple index is |

Scope: `docs/spec/appendix_a_lexical.md`, `docs/spec/appendix_b_grammar.md` against
`crates/piperine-language/src/msl/` (lexer, parser, printer, formatter) and, for B.2 and `E0904`, the
checker. Probes are under `probes/ab/` (sub-folders `l1 l2 l3 g1..g7 b2 b3
lim pr v w fmt`); every probe was run with
`TMPDIR=<tmp> nice -n 15 taskset -c 0,1,3-11 piperine check <file>`.
A lone file with no port-less module ends in `error: P0011: no top ...` after it passed parse and type
check; the entries below say "passes" for that outcome and for `ok: <name> (2 crates, 0 runs)`.

## Coverage

| Section | Rules | IT | IU | RG | RN | DV | AF | SC | SS | NC |
|---|---|---|---|---|---|---|---|---|---|---|
| A.1 tokens, keywords, attributes | 15 | 12 |  |  |  |  | 1 | 2 |  |  |
| A.2 SI-suffixed reals | 11 | 10 |  |  |  |  |  | 1 |  |  |
| A.4 doc comments | 4 | 2 | 1 |  |  |  | 1 |  |  |  |
| A.5 two operators | 6 | 6 |  |  |  |  |  |  |  |  |
| A.6 errors (E09xx rows) | 10 | 9 |  |  |  | 1 |  |  |  |  |
| A.7 identifiers | 7 | 6 | 1 |  |  |  |  |  |  |  |
| A.8 literals | 18 | 12 | 1 |  | 1 |  | 3 |  | 1 |  |
| A.9 whitespace and comments | 6 | 6 |  |  |  |  |  |  |  |  |
| A.10 punctuation | 3 | 3 |  |  |  |  |  |  |  |  |
| B.1 constructs (count) | 1 | 1 |  |  |  |  |  |  |  |  |
| B.2.1 items and statements | 9 | 9 |  |  |  |  |  |  |  |  |
| B.2.2 expressions | 14 | 11 |  |  |  |  | 2 |  |  | 1 |
| B.2.3 loops and instances | 2 | 1 |  |  |  |  |  |  |  | 1 |
| B.3.1 conventions | 1 | 1 |  |  |  |  |  |  |  |  |
| B.3.2 productions | 34 | 25 |  | 1 | 1 | 1 | 3 | 3 |  |  |
| B.3.3 reading the grammar | 10 | 8 |  |  |  | 1 |  |  |  | 1 |
| B.3.4 statements in behavior blocks | 5 | 5 |  |  |  |  |  |  |  |  |
| B.3.6 forms not part of the language | 24 | 24 |  |  |  |  |  |  |  |  |
| B.3.7 value grammar | 48 | 40 |  |  | 3 |  | 5 |  |  |  |
| printer / formatter round trip | 1 | 1 |  |  |  |  |  |  |  |  |
| total | 229 | 192 | 3 | 1 | 5 | 3 | 15 | 6 | 1 | 3 |

What held without a finding: the keyword table word for word; every SI suffix and A.2 rules 1-4 and
6-8; every row of B.3.6 with the code its row gives (21 rows, 60 probes); the precedence and
associativity table (folded values: `1 + 2 * 3` = 7, `1 << 2 + 1` = 8, `8 >> 1 + 1` = 2,
`10 - 4 - 3` = 3, `64 >> 2 >> 1` = 8, `7 % 4 * 2` = 6, `2 * 3 as usize + 1` = 7; the rest by the Pratt
table at `parser/expression.rs:275-291`); comparison and range do not chain; struct literal versus
block in the five heads; `<` generic versus less-than; the `alias` contextual rule; `>`/`>=`/`>>`/`>>=`
joining; the 256 and 4096 limits at their exact thresholds for delimiters, blocks, prefix operators,
type arguments and binary chains; the `fmt` round trip of raw identifiers, raw strings and literals.
