# Piperine mixed-signal language: specification

This document specifies the Piperine mixed-signal language (MSL). It is the entry point of the
specification: scope, notation, conformance terms, the concept table, the file map and the
glossary index.

## 0. Concepts

### 0.1 Scope

MSL is a language for mixed-signal models. It describes digital, analog and mixed circuits for
simulation and optimization. MSL is a language based on Rust: its value language (types,
expressions, patterns, items, generics) takes Rust's design, and Rust's designers are credited
for it. MSL is not Rust, and this specification is complete by itself: every construct of the
language is defined here ([§0.4](#04-a-complete-specification)).

1. Every outcome of a simulation is a function of the source and of the host's actions alone.
   There are no races ([§12.1](part_iv_behavior.md#121-reactions)).
2. A model reuses existing models through `extern` modules: Verilog-A compiled to OSDI, and
   other simulators by cosimulation ([§8.5](part_iii_structure.md#85-run-settings-and-extern-modules)).
3. A bench, the top module that places a design with its stimulus and its monitors, is
   written in MSL. Sweeps, Monte Carlo, optimization and regression live in the host, a
   program outside the language ([§23](part_viii_host.md#23-testbenches-and-optimization)).
4. What is out of scope, and every open question, is listed in
   [Appendix G](appendix_g_scope.md). An open item has an id `G.n`.

Two things are deliberately not concepts. Output is one function, `emit`
([§19](part_vi_io.md#19-streams-and-checks)): no model reads it back. The host is outside the
language: it sets params, drives the top ports and reads everything.

### 0.2 Notation

**Section numbers.** Sections are numbered §1 … §23 across Parts I–VIII. Numbers are stable
across files. Appendices are lettered A–I; their items are cited as `A.2`, `B.3`, `G.6`.

**Rule numbers.** One convention holds in every file.

| Form | Cites |
| --- | --- |
| `§8.2.3` | rule 3 of subsection 8.2 |
| `§11 rule 3` | rule 3 of a top-level section; `§11.3` would name a subsection |
| `§15 step 3.3`, `§16 step 2` | a step of the procedure of §15 or §16 |
| `§15 T2`, `§15 I3`, `§15 S1`, `§16 O2`, `§16 H4`, `§17.2 A3` | an item of a lettered list of [Part V](part_v_execution.md): ticks, invariants, settle commit, operating point, held nodes, advance |
| `§22.2.12 rule 1` | a rule of a standard-library entry |
| `A.2 rule 3`, `B.3.3 item 4` | a rule or item of an appendix |

Rule numbers are identifiers. Within a section the rules are grouped under *Static semantics*
and *Dynamic semantics*, so they need not appear in ascending order. Each rule appears once.

**Warning codes.** A warning is a diagnostic of severity `warning`. It has a code `Wppnn`, with
the same `pp` as an error of the same part, and is listed in the table of the part that states
it: `W0101` (`x as T` with `x: T`, §1.4.5), `W0301` (a connected `in` port discards its `= value`,
§8.1.7), `W0501` (a non-finite value of a `cross` expression, §17.3). A warning changes no result
and no exit status; with `--deny-warnings` the implementation treats each as an error.

**Code font.** `monospace` marks source text: keywords, operators, names, literals and
grammar symbols. An example block is MSL source unless it is labelled otherwise.

**Defined terms.** A term is set in **bold** at its single defining occurrence. Every other
use refers to that definition. [§0.9](#09-glossary-index) lists where each term is defined.

**Grammar.** Syntax is given in EBNF. The complete grammar of the language is
[Appendix B.3](appendix_b_grammar.md); excerpts in the parts repeat it verbatim.

| Notation | Meaning |
| --- | --- |
| `name ::= …` | a production |
| `'text'` | a terminal: the token spelled `text` |
| `IDENT`, `STRING` | a token class ([Appendix A](appendix_a_lexical.md)) |
| `a b` | `a` followed by `b` |
| `a \| b` | `a` or `b` |
| `( … )` | grouping |
| `x?` | zero or one `x` |
| `x*` | zero or more `x` |
| `gen<X>` | a production parameterized by the production `X` |
| `// …` | a comment, not part of the grammar |

The nonterminals `stmt`, `expr`, `type`, `pat`, `block`, `generics`, `generic_args`, `path` and
`attrs` belong to the value grammar. Their productions are
[Appendix B.3.7](appendix_b_grammar.md#b37-the-value-grammar), and their meaning is
[Part I](part_i_values.md).

**Notes.** A block that starts with `> **Resolution.**` marks a place where this specification
fixes a behavior that the design left vague or silent. Such a note is normative.

**Error codes.** An error condition has a code `Eppnn`: `pp` is the part that owns the rule,
`nn` a number inside it. Each error table gives the code, the condition and the phase.
A code names one condition, and a condition has one code, owned by the part that states the
rule. Another part's table lists that condition as a row keyed by the owning section, with
the code in parentheses. **A gap in a sequence means nothing.** A code that was used and
retired is listed in [Appendix G](appendix_g_scope.md) under the section that retired it, and
only there; a number is not reused, whether it was retired or never assigned.

| Prefix | Owner |
| --- | --- |
| `E01xx` | [Part I](part_i_values.md) |
| `E02xx` | [Part II](part_ii_carriers.md) |
| `E03xx` | [Part III](part_iii_structure.md) |
| `E04xx` | [Part IV](part_iv_behavior.md) |
| `E05xx` | [Part V](part_v_execution.md) |
| `E06xx` | [Part VI](part_vi_io.md) |
| `E07xx` | [Part VII](part_vii_stdlib.md) |
| `E08xx` | [Part VIII](part_viii_host.md) |
| `E09xx` | [Appendix A](appendix_a_lexical.md) |

**The `E0511` row.** `E0511` carries the prefix of [Part V](part_v_execution.md), and its rule is
[§8.2.3](part_iii_structure.md#82-the-body) of Part III. Its row, with the text and the phase
*run*, is written once, in Part III's table; Part V's table keys it by §8.2.3, with the code in
parentheses, as the rule above says.

### 0.3 Conformance

The words **MUST**, **MUST NOT**, **SHALL**, **SHOULD** and **MAY** are used as in RFC 2119.

1. A **conforming implementation** accepts every conforming model and gives it the behavior
   this specification defines. An implementation that violates a **MUST** is non-conforming.
2. A **conforming model** is source text that raises no parse error and no elaboration error
   under this specification.
3. An implementation **MUST** reject a model that meets an error condition of phase *package*,
   *parse* or *elaboration*. It **MUST** fail the analysis when a condition of phase *run* is met. A
   condition of phase *host* refuses one host operation, or answers it with a diagnostic; the
   analysis continues. A check of the design that fails stops the run: elaboration does not
   begin on a design whose check has failed.
4. A diagnostic **MUST** identify the source location or the hierarchical path the condition
   names. It **SHOULD** carry the error code.
5. A statement without a normative word that describes the language is normative. Examples,
   and text labelled as a note or as guidance, are informative.
6. Numeric defaults of the reference implementation ([Appendix C.2](appendix_c_implementation.md))
   are informative. The guarantees of [Part V](part_v_execution.md) are normative.
7. A diagnostic whose code begins with `P` is **not an error of the specification**: it is a
   statement about the implementation that raised it. A conforming model never meets one, and a
   conforming implementation never raises one for a model the specification accepts, except as
   these two codes say.

> **Amendment.** (question 27, decided 2026-12-24 by delegation) §0.3 rule 4: which token of the construct a diagnostic marks is the implementation's choice. *(PARA REVISÃO)*

   | Code | Means |
   | --- | --- |
   | `P0001` | the form is **valid by this specification and not implemented**: the implementation refuses it by name. It is raised for no form the specification forbids (a forbidden form has its own `Eppnn`, never `P0001`) |
   | `P0004` | an **invariant of the implementation failed**: the program it was given is not at fault, and the message names the invariant |

   An implementation that raises `P0001` for a conforming model is non-conforming for that form
   until the form is implemented; the implementation lists each such refusal with its owner (in
   this repository, `GAPS.md`). A `P` code is never a phase of the table below: it is raised in
   the phase where the implementation met the form. Other `P` numbers are the implementation's
   own.

An error is raised in one of five phases.

| Phase | When | Defined in |
| --- | --- | --- |
| **package** | the manifests are read, the dependencies located and the crate graph fixed | [§3.6](part_i_values.md#36-packages) |
| **parse** | the source text is turned into tokens and a syntax tree | [Appendix A](appendix_a_lexical.md), [Appendix B](appendix_b_grammar.md) |
| **elaboration** | names and types are resolved, generics and generation are expanded, params are checked, and the netlist is fixed | [Part III](part_iii_structure.md), [§16](part_v_execution.md#16-the-operating-point) step 1 |
| **run** | an analysis executes | [Part V](part_v_execution.md) |
| **host** | the host asks for an operation: a `set`, a drive, a subscription, a gradient | [Part VIII](part_viii_host.md) |

> **Resolution.** Type checking, name resolution and every static check of this specification
> belong to the elaboration phase. A check that needs param values runs again on every host
> `set` it depends on ([§8.1](part_iii_structure.md#81-ports-and-params)).

### 0.4 A complete specification

**This specification defines the whole language.** A form, a type, a name or a method that it
does not define is not part of the language.

1. The value language is defined here in full: the lexical structure
   ([Appendix A](appendix_a_lexical.md)), the types, expressions, patterns, statements and
   control flow ([§1.1](part_i_values.md#11-scalar-types) to
   [§1.8](part_i_values.md#18-control-flow)), the items, traits, generics and names
   ([§3](part_i_values.md#3-functions) to [§3.9](part_i_values.md#39-constants)), and
   the grammar ([Appendix B.3](appendix_b_grammar.md)). The mixed-signal constructs are defined
   in Parts II to VIII.
2. The grammar of [Appendix B.3](appendix_b_grammar.md) is complete. Source text that no
   production derives is a parse error.
   [Appendix B.3.6](appendix_b_grammar.md#b36-forms-that-are-not-part-of-the-language) names
   the forms a front end reports with a code of their own.
3. The lexer and the grammar are the language's own ([Appendix A](appendix_a_lexical.md)). A
   conforming implementation need not accept a program of any other language.
4. The library is closed too: the names a model may use without declaring them are the catalogue
   of [Appendix H](appendix_h_library.md), the keywords
   ([Appendix A](appendix_a_lexical.md)) and the declarations of the crate `std`
   ([§22](part_vii_stdlib.md#22-standard-library)). `gnd` is the one contextual keyword that names a value; `Nature`, `str`,
   `bool` and the families `uN`, `iN`, `fN` are declarations the prelude names
   ([§3.4.2](part_i_values.md#34-files-and-imports)). A method, trait or type that none of them
   defines does not resolve (`E0161`).
5. No rule of this specification takes its meaning from the definition of another language. A
   mention of Rust is informative: it tells a reader who knows Rust what to expect.

> **Note (informative): relationship to Rust.** MSL is based on Rust. The value language keeps
> Rust's syntax and its design for types, expressions, patterns, items, traits and generics,
> so most value code reads the same in both. It does not keep Rust's references, ownership
> or mutability markers: MSL data are values. The table lists where MSL deliberately differs.
> It is a reading aid; the rules are those of the sections it cites.

| Topic | Rust | MSL | Stated in |
| --- | --- | --- | --- |
| integer types | widths 8, 16, 32, 64, 128 and the pointer width | any width `N >= 1` (`UInt<N>`, `Int<N>`, `u1` … `u128`); `usize` and `isize` are 64 bits everywhere | [§1.1](part_i_values.md#11-scalar-types) |
| integer overflow | a panic in a debug build, a wrap in a release build | wraps modulo `2^N` in every build | [§1](part_i_values.md#1-value-types) rule 6 |
| shift by the width or more | a panic or a masked amount | the mathematical result, truncated to the width | [§1.5](part_i_values.md#15-expressions) |
| unary `-` on an unsigned integer | rejected | accepted, wraps | [§1.5](part_i_values.md#15-expressions) |
| `char`, byte literals, byte strings | part of the language | not in the language; a string is the value type `str`, the text of a literal | [§1.2](part_i_values.md#12-composite-types), [A.8](appendix_a_lexical.md#a8-literals) |
| references | shared and mutable, with lifetimes | none: data are values, and hardware is named by identity through ports and handles | [§1](part_i_values.md#1-value-types) rule 2, [§1.4.7](part_i_values.md#14-typing-inference-and-conversion) |
| ownership | a value is moved unless its type is `Copy`; `Clone` duplicates | every value is copied where it is used; there is no `Copy`, no `Clone` and no move | [§1.4.6](part_i_values.md#14-typing-inference-and-conversion) |
| mutability | `let` and `let mut` | one `let`; every local may be assigned again, no parameter may | [§1.5.12](part_i_values.md#15-expressions) |
| slices | `[T]`, behind a reference | none: an array `[T; N]`, with `N` a const parameter where the length varies | [§1.2.5](part_i_values.md#12-composite-types) |
| heap, `unsafe`, threads, `async`, `dyn` | part of the language | not in the language | [§1](part_i_values.md#1-value-types) rule 2 |
| macros | definitions and invocations | none; output and file text are the functions `emit` and `include_str` | [A.1](appendix_a_lexical.md#a1-source-text-and-tokens) rule 4 |
| attributes | an open set | a closed set of five | [A.1](appendix_a_lexical.md#a1-source-text-and-tokens) |
| calls | positional | positional, plus optional trailing `Option` parameters and named arguments | [§3.2](part_i_values.md#32-parameters-and-calls) |
| implicit conversions | several coercions | one: `T` to `Option<T>` in an argument | [§3.2.3](part_i_values.md#32-parameters-and-calls) |
| `where` | trait bounds | a boolean const expression; bounds are written in the generic list | [§3](part_i_values.md#3-functions) rule 8 |
| receivers | `self`, `&self`, `&mut self` | `self`, a copy; a method returns what it changed | [§3.1.10](part_i_values.md#31-impl) |
| type aliases, associated types, `static`, `union`, `impl Trait`, qualified paths, restricted `pub`, loop labels | part of the language | not in the language | [B.3.6](appendix_b_grammar.md#b36-forms-that-are-not-part-of-the-language) |
| default values | `bool`, the integers and the floats implement `Default` | they do not: a carrier of one is given its first value; `Option<T>` and `Logic<N>` have defaults | [§3.3.4](part_i_values.md#33-uncertainty-and-absence), [H.8](appendix_h_library.md#h8-traits) |
| numeric literals | type suffixes | type suffixes and SI suffixes (`1k`, `2.2u`) | [A.2](appendix_a_lexical.md#a2-si-suffixed-reals) |
| library | `core`, `alloc`, `std` | the closed catalogue of Appendix H and the MSL standard library | [Appendix H](appendix_h_library.md), [§22](part_vii_stdlib.md#22-standard-library) |
| packages | Cargo, registries | `Piperine.toml`, `path` and `git` dependencies only | [§3.6](part_i_values.md#36-packages) |

### 0.5 The eleven concepts

The language has eleven concepts. Each has one rule. The "Covers" column lists what that rule
decides. Nothing with a rule of its own is left out of the table.

| # | Concept | Rule | Covers | § |
| --- | --- | --- | --- | --- |
| 1 | value and `fn` | data with no time, each level `false` or `true`; a function keeps no state, writes no carrier and places no instance | `Repr`, `Logic`, `Option` (an enum of `std`; `T?` is its type syntax), closures, `Event`-returning functions | [1](part_i_values.md#1-value-types), [2](part_i_values.md#2-repr), [3](part_i_values.md#3-functions) |
| 2 | nature | says what a carrier holds and how its drives combine | `Bit` (one drive), resolved natures (`impl Resolve`), continuous natures (KCL) | [4](part_ii_carriers.md#4-natures) |
| 3 | carrier | a signal or port of a nature: it exists over time, and is connected by being passed to a port | discrete carriers, nodes, bundles (a `struct` of carriers) | [5](part_ii_carriers.md#5-discrete-carriers), [6](part_ii_carriers.md#6-continuous-carriers), [7](part_ii_carriers.md#7-bundles) |
| 4 | drive | what one module writes to one carrier; the carrier's value is its nature's combination of the drives | definitions (`=`), commits, initial values, `others()`; on a node, the module's branches | [5.2](part_ii_carriers.md#52-drives), [8.2](part_iii_structure.md#82-the-body) |
| 5 | param | a value fixed during a solve; the model reads it, the host sets it | defaults, `where`, structural params | [8.1](part_iii_structure.md#81-ports-and-params), [9](part_iii_structure.md#9-quantities) |
| 6 | module | ports, params and a netlist of signals and instances, fixed at elaboration; with its params bound it is a value, and calling that value places an instance; with some params bound it may be given a name, an alias | templates, aliases, generation, `extern` modules, `m`, `dtemp`, every operator with state (`ddt`, `cross`, `idt`, …) | [8](part_iii_structure.md#8-modules), [8.6](part_iii_structure.md#86-aliases) |
| 7 | `let` | names an expression; every read in one context gives the same value (P5.4); an instance bound by a `let` has its name | operands and results (a `let` across the instance boundary), instances inside expressions | [8.2](part_iii_structure.md#82-the-body), [8.3](part_iii_structure.md#83-instances-inside-expressions) |
| 8 | `analog for M` | `probe +> x` adds `x` to the flow or to the potential of a branch, a pair of nodes, at every Newton iteration | switch branches, small-signal, noise | [11](part_iv_behavior.md#11-analog) |
| 9 | `digital for M` | a reaction `on ev { q <- x; }` runs once when `ev` fires; its commits apply at the next microstep | `after` | [12](part_iv_behavior.md#12-digital) |
| 10 | event | a value of type `Event`: it fires at instants; `\|\|` and `&&` on events are the functions of `LogicalOr` and `LogicalAnd` | `changed`, `at`, `cross`, `settle()`, `\|\|`, guards | [13](part_iv_behavior.md#13-events) |
| 11 | instant | `(t, n)`: at one time, `analog` is solved **once**, before the first microstep; microsteps then run until nothing is pending, and a change a microstep makes is read by the step that follows, not by a solve inside the instant (a jump has no solve of its own, [§15.2](part_v_execution.md#152-the-jump)); only the operating point solves again, in rounds ([§16](part_v_execution.md#16-the-operating-point) step 4) | the operating point, the jump, time points, what a `settle` commit is | [15](part_v_execution.md#15-time-and-the-instant), [16](part_v_execution.md#16-the-operating-point), [17](part_v_execution.md#17-transient) |

**State is structure, and there are two kinds of callable.** A `fn` keeps no state. What keeps
state is a signal declared in a module. Anything with state is therefore a module: every
operator that keeps state (`ddt`, `delay`, `cross`, `idt`, `slew`, `transition`, …) is a module
with a result, core or stdlib ([§8.3](part_iii_structure.md#83-instances-inside-expressions)).

### 0.6 Who writes what

| Form | Target | Written in | Takes effect |
| --- | --- | --- | --- |
| `y = expr [after d];` | a discrete carrier: this module's drive of it, a definition | module body | in the microstep its inputs change, before reactions run; with `after`, as a commit ([§8.2](part_iii_structure.md#82-the-body)) |
| `branch +> expr;` | a branch: its potential or its flow | `analog` | in the current Newton iteration ([§11](part_iv_behavior.md#11-analog)) |
| `q <- expr [after d];` | a discrete carrier: a commit to this module's drive | a reaction | at the next microstep, or `d` later ([§12.1](part_iv_behavior.md#121-reactions)) |

1. Each of `=`, `+>` and `<-` has one meaning.
2. `let x = expr;` writes nothing: it names an expression.
3. Nets are not joined by a statement. One carrier is passed to both ports.
4. Params have no assignment form. Models read them; the host sets them.

### 0.7 How a model reads

```rust,complete
/// A comparator with hysteresis that drives a flip-flop.
module Front(vin: Electrical, in clk: Bit, out q: Bit = false) {
    vth: f64 = 0.6;
    hyst: f64 = 50m;
    signal above_th: Bit = false;        // state: a signal
    signal d: Bit;
    signal over: Tracked;                // two values followed over time
    signal under: Tracked;
    d = above_th;                        // structure: a combinational definition
}

analog for Front {
    potential(over) +> v(vin) - vth - hyst / 2.0;
    potential(under) +> vth - hyst / 2.0 - v(vin);
}

digital for Front {
    on above(over) { above_th <- true; }              // an analog event
    on above(under) { above_th <- false; }
    on clk.rise() { q <- d; }                                    // a digital event
}
```

The module body is the netlist: ports, params, four signals, one definition. The `analog` block says which two values are
followed over time: a crossing is of a signal, never of an expression, and these two add no unknown to the solve
([§6 rule 19](part_ii_carriers.md#6-continuous-carriers)). The rest of the behavior is in the
`digital` block: three reactions, two on crossings of the input and one on the clock. `above`
is a stdlib module with a result of type `Event` ([§22.2](part_vii_stdlib.md#222-analog-functions-and-modules));
each use is an instance. Nothing in the model keeps state outside its signals. This instant is
traced in [§15.1](part_v_execution.md#151-an-instant-traced).

**Reading guide.**

| Reader | Start with |
| --- | --- |
| model author, digital | §0, [Part II](part_ii_carriers.md) §5, [Part III](part_iii_structure.md), [Part IV](part_iv_behavior.md) §12–13, [Appendix E](appendix_e_gallery_digital.md) |
| model author, analog | §0, [Part II](part_ii_carriers.md) §4 and §6, [Part IV](part_iv_behavior.md) §11, [Part V](part_v_execution.md) §16–18, [Appendix D](appendix_d_gallery_analog.md) |
| mixed-signal author | both of the above, then [§15](part_v_execution.md#15-time-and-the-instant) and [Appendix F](appendix_f_gallery_mixed.md) |
| implementer of a front end | [Appendix A](appendix_a_lexical.md), [Appendix B](appendix_b_grammar.md), then Parts I–IV in order |
| implementer of a simulator | [Part V](part_v_execution.md), [Appendix C](appendix_c_implementation.md), then the per-solve table of [§16.2](part_v_execution.md#162-every-primitive-in-every-solve) |
| host author | [Part VI](part_vi_io.md), [Part VIII](part_viii_host.md) |

### 0.8 File map

| File | Content | Sections | Error codes |
| --- | --- | --- | --- |
| [`index.md`](index.md) | scope, notation, conformance terms, the concept table, who writes what, reading guide, file map, glossary index, the rules formerly inherited | §0 | — |
| [`part_i_values.md`](part_i_values.md) | the value language: types, expressions, patterns, statements, control flow, `Repr`, functions, `impl`, calls, uncertainty and absence, files, crates, packages, traits and generics | §1–3 | `E01xx` |
| [`part_ii_carriers.md`](part_ii_carriers.md) | natures, discrete carriers, drives, history, continuous carriers, bundles | §4–7 | `E02xx` |
| [`part_iii_structure.md`](part_iii_structure.md) | modules, ports, params, the body, instances in expressions, templates, `extern` modules, aliases, quantities | §8–9 | `E03xx` |
| [`part_iv_behavior.md`](part_iv_behavior.md) | behavior blocks, `analog`, `digital`, events, core primitives | §10–14 | `E04xx` |
| [`part_v_execution.md`](part_v_execution.md) | the instant, the jump, the operating point, analyses, transient, limiting | §15–18 | `E05xx` |
| [`part_vi_io.md`](part_vi_io.md) | streams and checks, input data, metadata | §19–21 | `E06xx` |
| [`part_vii_stdlib.md`](part_vii_stdlib.md) | the standard library, with the SPICE model library (§22.13), the microcontroller (§22.15) and the far ends of a bus (§22.16) | §22 | `E07xx` |
| [`part_viii_host.md`](part_viii_host.md) | testbenches, optimization, gradients across events | §23 | `E08xx` |
| [`appendix_a_lexical.md`](appendix_a_lexical.md) | lexical structure: source text, identifiers, keywords, literals, comments, punctuation | App. A | `E09xx` |
| [`appendix_b_grammar.md`](appendix_b_grammar.md) | B.1 the mixed-signal constructs, B.2 where each thing is allowed (B.2.1 the positions table), B.3 the complete grammar | App. B | — |
| [`appendix_c_implementation.md`](appendix_c_implementation.md) | lowering to AIR, the reference implementation | App. C | — |
| [`appendix_d_gallery_analog.md`](appendix_d_gallery_analog.md) | gallery: sources, clocks and continuous time | App. D | — |
| [`appendix_e_gallery_digital.md`](appendix_e_gallery_digital.md) | gallery: digital | App. E | — |
| [`appendix_f_gallery_mixed.md`](appendix_f_gallery_mixed.md) | gallery: mixed-signal systems | App. F | — |
| [`appendix_g_scope.md`](appendix_g_scope.md) | out of scope, and every open item `G.n` | App. G | — |
| [`appendix_h_library.md`](appendix_h_library.md) | the closed catalogue of the value library, each entry with its semantics | App. H | — |
| [`appendix_i_spice.md`](appendix_i_spice.md) | the catalogue of the SPICE model library `std::spice`, generated from its sources: every namespace, constant, function and module with its ports and params | App. I | — |

The binary contract between the solver and the code of a device is not part of this specification: it is the device ABI, specified in [`docs/abi/`](../abi/index.md) (published as one page: [The Piperine device ABI](https://claude.ai/artifact/FHYayVm186xLUcgi1nvjsT)) and cited as `ABI §n.m`.

### 0.9 Glossary index

Each term has one defining occurrence. The table points at it.

| Term | Defined in |
| --- | --- |
| accepted step, rejected step | [§17.2](part_v_execution.md#172-steps) |
| added keywords | [A.1](appendix_a_lexical.md#a1-source-text-and-tokens) |
| alias, target (of an alias) | [§8.6](part_iii_structure.md#86-aliases) |
| active (of a `limit` instance) | [§18](part_v_execution.md#18-limiting) rule 5 |
| `analog` block | [§11](part_iv_behavior.md#11-analog) |
| anonymous instance | [§8.3.3](part_iii_structure.md#83-instances-inside-expressions) (path `<module>#[<k>]`) |
| analysis, `Analysis` | [§11.1](part_iv_behavior.md#111-one-block-every-analysis) |
| behavior block | [§10](part_iv_behavior.md#10-behavior-blocks) |
| bench | [§23](part_viii_host.md#23-testbenches-and-optimization) |
| branch | [§6](part_ii_carriers.md#6-continuous-carriers) |
| branch kind, selector | [§11](part_iv_behavior.md#11-analog) |
| bundle | [§7](part_ii_carriers.md#7-bundles) |
| carrier, signal | [Part II](part_ii_carriers.md) introduction |
| change (of a carrier) | [§5.3.4](part_ii_carriers.md#53-history) |
| check, reduction | [§19](part_vi_io.md#19-streams-and-checks) |
| closure | [§3](part_i_values.md#3-functions) rule 3 |
| commit | [§12.1](part_iv_behavior.md#121-reactions) |
| compatible natures | [§4](part_ii_carriers.md#4-natures) rule 13 |
| conforming implementation, conforming model | [§0.3](#03-conformance) |
| const context | [§8.1](part_iii_structure.md#81-ports-and-params) |
| const expression | [§3.9.2](part_i_values.md#39-constants) |
| continued transient | [§16.4.1](part_v_execution.md#164-from-one-analysis-to-the-next) |
| contribution | [§11](part_iv_behavior.md#11-analog) |
| copy | [§1.4.6](part_i_values.md#14-typing-inference-and-conversion) |
| converged | [§17.1](part_v_execution.md#171-convergence) |
| converter | [§22.4](part_vii_stdlib.md#224-converters) |
| convolution, kernel, second integral (of a kernel) | [§14.14](part_iv_behavior.md#1414-convolve) |
| core primitive | [§14](part_iv_behavior.md#14-core-primitives) |
| crate, crate root | [§3.5](part_i_values.md#35-crates) |
| definition, delayed definition, anonymous definition | [§8.2](part_iii_structure.md#82-the-body) |
| `digital` block | [§12](part_iv_behavior.md#12-digital) |
| dependency | [§3.6](part_i_values.md#36-packages) |
| dependency name | [§3.5](part_i_values.md#35-crates) |
| direct dependence | [§8.3.5](part_iii_structure.md#83-instances-inside-expressions) |
| discrete carrier | [§5](part_ii_carriers.md#5-discrete-carriers) |
| discrete expression, continuous expression | [§8.2](part_iii_structure.md#82-the-body) |
| discrete nature, continuous nature | [§4](part_ii_carriers.md#4-natures) |
| drive | [§5.2](part_ii_carriers.md#52-drives) |
| due, pending | [§15](part_v_execution.md#15-time-and-the-instant) |
| effective multiplicity | [§8.5.3](part_iii_structure.md#85-run-settings-and-extern-modules) |
| equilibrium solve, transient step, jump solve, small-signal sweep | [§15](part_v_execution.md#15-time-and-the-instant), "Solves" |
| guard | [§13](part_iv_behavior.md#13-events) |
| event time | [§15](part_v_execution.md#15-time-and-the-instant) |
| event, `Event` | [§13](part_iv_behavior.md#13-events) |
| extern module, implicit param | [§8.5](part_iii_structure.md#85-run-settings-and-extern-modules) |
| elaboration value, leaf, selector (of an elaboration value), environment | [§1.2.9](part_i_values.md#12-composite-types) |
| required, conditional, specialised, residual (of an evaluation) | [§3](part_i_values.md#3-functions) rule 12 |
| `force`, `release`, suspended transient, wait | [§23.1](part_viii_host.md#231-testbenches) |
| stage, position | [§3](part_i_values.md#3-functions) |
| generation | [§8.2.7](part_iii_structure.md#82-the-body) |
| firmware, `Mcu`, `McuIo` | [§22.15](part_vii_stdlib.md#2215-the-microcontroller) (PARA REVISÃO) |
| `gnd` | [§6](part_ii_carriers.md#6-continuous-carriers) rule 1 |
| gradient param | [§21](part_vi_io.md#21-metadata) rule 7 |
| gradient, sensitivity, saltation correction, grazing crossing | [§23.3](part_viii_host.md#233-gradients-across-events) |
| reference | [§3](part_i_values.md#3-functions) rule 7 |
| held node, hold | [§16](part_v_execution.md#16-the-operating-point) H1 |
| high impedance, strength | [§22.3.1](part_vii_stdlib.md#2231-strength-driven) |
| host action, host drive, `set` | [§23.1](part_viii_host.md#231-testbenches) |
| host, session, testbench | [§23](part_viii_host.md#23-testbenches-and-optimization) |
| identity | [§1.4.7](part_i_values.md#14-typing-inference-and-conversion) |
| inertial delay | [§22.5.8](part_vii_stdlib.md#2258-inertial) |
| instance, placement | [§8.3](part_iii_structure.md#83-instances-inside-expressions) |
| instant, microstep | [§15](part_v_execution.md#15-time-and-the-instant) |
| intrinsic item | [§3](part_i_values.md#3-functions) rule 10 |
| irrefutable pattern, refutable pattern | [§1.6.11](part_i_values.md#16-patterns) |
| jump, right value | [§15.2](part_v_execution.md#152-the-jump) |
| keyword | [Appendix A](appendix_a_lexical.md) |
| left value | [§15.2](part_v_execution.md#152-the-jump) |
| level | [§2](part_i_values.md#2-repr) |
| limiting | [§18](part_v_execution.md#18-limiting) |
| located crossing | [§17.3](part_v_execution.md#173-locating-crossings) |
| lockfile | [§3.6](part_i_values.md#36-packages) |
| loop, relaxation | [§8.2.3](part_iii_structure.md#82-the-body) |
| manifest | [§3.6](part_i_values.md#36-packages) |
| metadata, path | [§21](part_vi_io.md#21-metadata) |
| module | [§8](part_iii_structure.md#8-modules) |
| monitor | [§22.5](part_vii_stdlib.md#225-monitors) |
| named expression | [§8.2](part_iii_structure.md#82-the-body) |
| named value (a result, a body `let`) | [§8.2.12](part_iii_structure.md#82-the-body), [§8.3.2](part_iii_structure.md#83-instances-inside-expressions) |
| namespace module, prelude | [§3.4](part_i_values.md#34-files-and-imports) |
| nature quantity | [§4](part_ii_carriers.md#4-natures) rule 5 |
| nature, `Nature` | [§4](part_ii_carriers.md#4-natures) |
| node | [§6](part_ii_carriers.md#6-continuous-carriers) |
| nodeset | [§18](part_v_execution.md#18-limiting) |
| noise source | [§11.1.8](part_iv_behavior.md#111-one-block-every-analysis) |
| objective, constraint | [§23.2](part_viii_host.md#232-optimization) |
| one-driver carrier, resolved carrier | [§5.2](part_ii_carriers.md#52-drives) |
| operating point, round | [§16](part_v_execution.md#16-the-operating-point) |
| operating-point variable | [§11](part_iv_behavior.md#11-analog) rule 6 |
| optional parameter, `Omittable`, `Lift` | [§3.2](part_i_values.md#32-parameters-and-calls) |
| package | [§3.6](part_i_values.md#36-packages) |
| panic | [§1](part_i_values.md#1-value-types) rule 11 |
| place, local | [§1.5.12](part_i_values.md#15-expressions) |
| param, structural param | [§8.1](part_iii_structure.md#81-ports-and-params) |
| package, parse, elaboration, run, host (phases) | [§0.3](#03-conformance) |
| port, operand | [§8.1](part_iii_structure.md#81-ports-and-params) |
| probe | [§6](part_ii_carriers.md#6-continuous-carriers) |
| quantity | [§9](part_iii_structure.md#9-quantities) |
| reaction | [§12.1](part_iv_behavior.md#121-reactions) |
| record, stream, site, trace, reserved stream | [§19](part_vi_io.md#19-streams-and-checks) |
| `Repr` | [§2](part_i_values.md#2-repr) |
| result (of a module) | [§8](part_iii_structure.md#8-modules) rule 3 |
| scheduled time | [§17.2.2](part_v_execution.md#172-steps) |
| settle phase, settle commit | [§15](part_v_execution.md#15-time-and-the-instant) |
| signal-flow node | [§6](part_ii_carriers.md#6-continuous-carriers) rule 2 |
| small-signal rule | [§11.1.4](part_iv_behavior.md#111-one-block-every-analysis) |
| solve | [§15](part_v_execution.md#15-time-and-the-instant) |
| standard library | [§22](part_vii_stdlib.md#22-standard-library) |
| state (of the jump rule) | [§15.2.1](part_v_execution.md#152-the-jump) |
| sweep point | [§16.1](part_v_execution.md#161-analyses-without-time) |
| switch branch | [§11](part_iv_behavior.md#11-analog) rule 2 |
| template | [§8.4](part_iii_structure.md#84-templates-and-swappable-modules) |
| tick, time resolution | [§15](part_v_execution.md#15-time-and-the-instant) T1 |
| time point | [§15](part_v_execution.md#15-time-and-the-instant) |
| transport delay | [§12.1.4](part_iv_behavior.md#121-reactions) |
| uncertainty, absence, `Logic`, `Option`, initial value | [§3.3](part_i_values.md#33-uncertainty-and-absence) |
| value, value type | [Part I](part_i_values.md) introduction, [§1](part_i_values.md#1-value-types) |
| view (of a bundle) | [§7](part_ii_carriers.md#7-bundles) |

### 0.10 Rules formerly inherited, now stated

This table is informative. Earlier revisions left the value language to Rust's definition
([G.70](appendix_g_scope.md)). The rules below are those where writing the rule down meant
choosing it: the design never decided them, or the examples and the reference implementation
had settled them without a rule. Each row gives the rule now in force and where it stands. A
row marked *same* writes down what Rust does; a row marked *differs* does not, and says why.

| # | Question | Rule written | Stated in | Against Rust |
| --- | --- | --- | --- | --- |
| 1 | Type of a literal without a suffix | the type its position requires; otherwise `i32` for an integer and `f64` for a float | [§1.4.2](part_i_values.md#14-typing-inference-and-conversion) | same |
| 2 | Shift by the width or more, or by a negative amount | the mathematical result truncated to the width (0, or `-1` for a negative `Int`); a negative amount panics | [§1.5.21](part_i_values.md#15-expressions) | differs: no overflow error, following §1 rule 6 |
| 3 | `as` from a float to an integer | truncates toward zero, clamps to the range, NaN gives 0 | [§1.4.5](part_i_values.md#14-typing-inference-and-conversion) | same, extended to every width |
| 4 | Unary `-` on `UInt<N>` | accepted; `0 - x` modulo `2^N` | [§1.5.20](part_i_values.md#15-expressions) | differs: every integer operator wraps |
| 5 | Integer `/` and `%` | truncate toward zero; the remainder has the sign of the dividend; a zero divisor panics; the least value by `-1` wraps | [§1.5.19](part_i_values.md#15-expressions) | same, but the last case wraps where Rust panics |
| 6 | Type of an index | any integer type; out of range, a negative index included, panics | [§1.5.9](part_i_values.md#15-expressions), [§1.5.25](part_i_values.md#15-expressions) | differs: `mem[addr]` indexes with a `u8` ([E.5](appendix_e_gallery_digital.md)) |
| 7 | Order of evaluation | left to right; an assignment evaluates its right operand first | [§1.5.18](part_i_values.md#15-expressions) | same |
| 8 | Using a value twice | every value is copied where it is used; nothing is moved | [§1.4.6](part_i_values.md#14-typing-inference-and-conversion) | differs: Rust moves a value whose type is not `Copy`. Earlier revisions did the same and named this rule as the alternative ([G.71](appendix_g_scope.md)) |
| 9 | Reading through a borrow | there is no borrow: a parameter, an element and a result are values | [§1.2.6](part_i_values.md#12-composite-types) | differs: no references |
| 10 | A run of elements of any length | an array `[T; N]` with a const parameter `N`; there is no slice | [§1.2.5](part_i_values.md#12-composite-types) | differs: no `[T]` |
| 11 | Float arithmetic | IEEE 754, round to nearest even, no traps; the bits of a NaN are implementation-defined | [§1.1.7](part_i_values.md#11-scalar-types), [§1.1.8](part_i_values.md#11-scalar-types), [G.69](appendix_g_scope.md) | same |
| 12 | Accuracy of `exp`, `sin`, `powf` and the other elementary functions | within one unit in the last place, implementation-defined within it, one result per argument in a session | [H.2](appendix_h_library.md) rule 6, [G.69](appendix_g_scope.md) | stricter: Rust gives no bound |
| 13 | Float corner cases of the library | `round` ties away from zero; `min` and `max` ignore one NaN; float `%` is the truncated remainder; `clamp` panics on crossed or NaN bounds | [H.2](appendix_h_library.md), [§1.5.22](part_i_values.md#15-expressions) | same |
| 14 | Comparison | does not chain; floats by IEEE 754; tuples and arrays lexicographic; `None` below `Some` | [§1.5.5](part_i_values.md#15-expressions), [§1.5.23](part_i_values.md#15-expressions) | same |
| 15 | Scalar types have associated constants (`u8::MAX`) | no; a bound is written as a literal | [§1.1.5](part_i_values.md#11-scalar-types) | differs: follows from the closed catalogue |
| 16 | Which pattern forms exist | wildcard, binding (with `@`), literal, range, path, tuple, tuple struct, struct, array, or-pattern| [§1.6](part_i_values.md#16-patterns) | same forms, less `..hi`, `mut`, `ref` and `&p` (B.3.6) |
| 17 | Exhaustiveness of `match` | required; an arm with a guard does not count; an unreachable arm is not an error | [§1.8.6](part_i_values.md#18-control-flow) | same; there are no lints |
| 18 | `let … else`, `if let`, `while let` | kept; a `let` condition is the whole condition, never an operand of `&&` | [§1.7.6](part_i_values.md#17-statements-and-blocks), [§1.8.2](part_i_values.md#18-control-flow) | differs: no `let` chains |
| 19 | `break`, `continue`, `return` | innermost loop, no labels; `break value` in `loop` only; `return` in a function or closure only | [§1.8.10](part_i_values.md#18-control-flow), [§1.8.11](part_i_values.md#18-control-flow) | same, less labels (B.3.6) |
| 20 | The `?` operator | on `Option` only, in a function or closure that returns an `Option` | [§1.5.15](part_i_values.md#15-expressions) | narrower: there is no `Result` |
| 21 | Closures | capture by value where written; there is no `move` keyword; no recursion | [§1.5.14](part_i_values.md#15-expressions) | differs: no capture by reference |
| 22 | Type inference | local to one body; `_` only in a `let`, a closure parameter and the generic arguments of an expression | [§1.4.4](part_i_values.md#14-typing-inference-and-conversion), [§1.2.12](part_i_values.md#12-composite-types) | same |
| 23 | Enum discriminants | on enums without fields only; a missing one is the previous plus one; `as` yields it | [§1.3.7](part_i_values.md#13-structs-and-enums), [§1.4.5](part_i_values.md#14-typing-inference-and-conversion) | same |
| 24 | A type that contains itself | an error: there is no indirection | [§1.3.8](part_i_values.md#13-structs-and-enums) | same, with no `Box` to escape through |
| 25 | `for` over what | an integer range, an array by value, an iterator of H.7 | [§1.8.9](part_i_values.md#18-control-flow) | narrower: there is no `for x in &a`; `for x in a` reads the elements |
| 26 | Strings | `str` is a value type, the text of a literal; compared with `==` and `!=`; no other operation outside intrinsics | [§1.2.9](part_i_values.md#12-composite-types) | narrower, and a value where Rust has a reference |
| 27 | Traits | functions and constants, defaults, supertraits; no associated type; one `impl` per trait and type; an `impl` lives in the crate of the trait or of the type | [§3.7](part_i_values.md#37-traits) | same rules of coherence, stated without the exceptions Rust has |
| 28 | Method lookup on a value | the inherent `impl`s of the type, then the traits implemented for it that the calling crate can see, the first rank with a candidate deciding; two candidates in one rank are `E0164` | [§1.5.10](part_i_values.md#15-expressions), [§3.7.8](part_i_values.md#37-traits) | same; two traits with one method are [G.67](appendix_g_scope.md), closed by `E0164` |
| 29 | When a generic body is checked | at each instantiation; a bound is checked against each argument | [§3.8.7](part_i_values.md#38-generics-and-bounds), [§3.8.9](part_i_values.md#38-generics-and-bounds) | differs: Rust checks the body once, against the bounds; follows §3 rule 9 and §4 rule 11 |
| 30 | What a const expression is | defined; every function is callable in one | [§3.9.2](part_i_values.md#39-constants) to [§3.9.4](part_i_values.md#39-constants) | same, with a wider set of forms (loops, closures, floats) |
| 31 | Visibility | private to the declaring namespace and those nested in it, or `pub`; fields one by one; items visible whatever their order | [§3.4.13](part_i_values.md#34-files-and-imports), [§3.4.14](part_i_values.md#34-files-and-imports) | same, less `pub(…)` |
| 32 | Where `mod name;` finds its file | beside the root or a `mod.msl`; otherwise in the directory named after the declaring file | [§3.6.2](part_i_values.md#36-packages) | same |
| 33 | Identifiers | Unicode `XID_START`/`XID_CONTINUE`; compared by code points, no normalization | [A.7](appendix_a_lexical.md#a7-identifiers) rule 4 | differs: Rust normalizes to NFC |
| 34 | Literal forms | lower-case `0x`, `0o`, `0b`; float suffixes `f32` and `f64` only; the escapes of A.8 rule 11; raw strings | [A.8](appendix_a_lexical.md#a8-literals) | same, less `char` and byte forms |
| 35 | Reserved words | the 23 words of the last row of the keyword table | [A.1](appendix_a_lexical.md#a1-source-text-and-tokens) | same set as Rust's unused and reserved keywords, plus `static`, `type`, `unsafe`, `async`, `await`, `dyn`, `mut`, `ref`, `move` |
| 36 | What the library traits provide | `Default` gives `T::default()`, and no primitive numeric type implements it (§3.3.4); `Eq`, `Ord`, `Debug` and `Hash` give nothing a model calls; there is no `Clone` and no `Copy`; an enum does not derive `Default` | [H.8](appendix_h_library.md) | narrower. `default` has no row of its own in H.1 to H.7: confirm that it is callable |
| 37 | Iterators | adaptors are lazy; `rev` on arrays, integer ranges and `map`/`enumerate`/`zip`/`rev` of them; `sum` wraps for integers | [H.7](appendix_h_library.md) | same |
| 38 | Codes for the conditions that had none | `E0180` type mismatch, `E0181` inference, `E0182` `as`, `E0183` assignment, `E0184` patterns, `E0185` control flow, `E0186` structs and enums, `E0187` traits and generic arguments, `E0188` const expressions; all of phase elaboration | Part I | new codes; the reference implementation reports some of these under provisional codes |
| 39 | Which names may be assigned | every local, with no marker; no parameter, `self` included, and no name a closure captures | [§1.5.12](part_i_values.md#15-expressions), [§3.1.10](part_i_values.md#31-impl) | differs: Rust asks for `mut`, and allows it on a parameter |
| 40 | Variadic calls | one **named variadic** parameter per function, `..name: F`, whose fields are the named arguments no optional parameter takes (`code-clarity` CC-11; removes "no variadic call" from §3.2, and with it the case `emit!` was) | [§3.2.11](part_i_values.md#32-parameters-and-calls) to §3.2.15 | differs: Rust has no variadic function and no named argument |

### 0.11 Revision notes

Each row names a special case of the language that a revision removed: a name or a rule the
compiler held apart, which is now an ordinary item of the standard library or a general form.
The identifiers are those of the code-clarity inventory (S1 to S21).

| Special case | What it was | What it is now | Sections |
| --- | --- | --- | --- |
| S1 | `emit!`, a statement with any number of `name = value` fields, one of two `!` forms | `emit` is the `std` function `emit<F: RecordFields>(stream: str, ..fields: F)`, the fields of its call a named variadic (§3.2.11); `emit!(` is a parse error | [§3.2.11](part_i_values.md#32-parameters-and-calls) to §3.2.15, [§19](part_vi_io.md#19-streams-and-checks), [§22.9.2](part_vii_stdlib.md#2292-emit) |
| S2 | the reserved streams `sim` and `checks`, whose fields the compiler typed and whose texts the backends matched | `finish` and `check` are the writers of the two streams, `std` functions whose parameters are the fields; an `emit` to either stream is `E0603` (§19 rule 14) | [§19](part_vi_io.md#19-streams-and-checks), [§22.6.2](part_vii_stdlib.md#2262-finish-fatal), [§22.6.3](part_vii_stdlib.md#2263-check-require-cover-target) |
| S3 | `include_str!`, the second `!` form | `include_str` is the `extern "intrinsic"` function `include_str(path: str) -> str` of `std/io.msl`; there is no `!` form, and A.1 rules 4 and 5 are one rule | [§20](part_vi_io.md#20-input-data), [§22.6.4](part_vii_stdlib.md#2264-include_str-parse_table-parse_hex) |
| S4 | the 75 methods of Appendix H (the numbers and `bool`, `Option`, arrays, ranges and iterators) were rows of a catalogue in the compiler, with no declaration a model could read; a receiver type was looked up in that table before any `impl`, and a method could not have generic parameters of its own (any was `E0180`) | each is an `extern "intrinsic"` method of an inherent `impl` of `std` (`std/numbers.msl`: `impl<const N: usize> Float<N>`, `UInt<N>`, `Int<N>`, `impl bool`; `std/option.msl`: `impl<T> Option<T>`; `std/sequences.msl`: `impl<T, const N: usize> [T; N]`, `impl<T: PartialEq, const N: usize> [T; N]` for `contains`, `impl<T> Range<T>`, `impl<T> Iterator<T>`), found by the ordinary method lookup (§3.7.8) and lowered through the table from its declaration to its operation; one that takes a closure is generic with an `Fn` bound, a method may have generic parameters of its own (§3.8.1), `Float<N>` may name a const parameter as `UInt<N>` does (§1 rule 5), and `extern "intrinsic"` marks a method as it marks a function (§3 rule 10) | [§1 rule 5](part_i_values.md#1-value-types), [§3 rule 10](part_i_values.md#3-functions), [§3.8.1](part_i_values.md#38-generics-and-bounds), [H.1](appendix_h_library.md#h1-integer-types) to [H.7](appendix_h_library.md#h7-iterator-adaptors), [§22.10](part_vii_stdlib.md#2210-arrays-ranges-and-iterators) to [§22.12](part_vii_stdlib.md#2212-the-methods-of-the-numbers-and-bool) |
| S5 | a range and an iterator had types no model could name (Appendix H.9), so `iter()` and the adaptors of H.7 had signatures MSL could not write | `Range<T>` and `Iterator<T>` are `extern "intrinsic"` structs of `std/sequences.msl`, the types of `a..b` and of `iter()`; `extern "intrinsic"` may mark a struct as it marks a function and a module (§3 rule 10). A model may name them as well (H.9); they have no `Repr`, and no struct expression makes one | [§1.5.11](part_i_values.md#15-expressions), [§3 rule 10](part_i_values.md#3-functions), [H.6](appendix_h_library.md#h6-ranges), [H.7](appendix_h_library.md#h7-iterator-adaptors), [H.9](appendix_h_library.md#h9-types), [§22.10](part_vii_stdlib.md#2210-arrays-ranges-and-iterators) |
| S6 | `Option`, `Some` and `None` were names the compiler provided with no declaration, three rows of its table of built-in names, read by spelling wherever `?`, an optional parameter or a pattern needed them | `Option` is `pub enum Option<T> { None, Some(T) }` of `std/option.msl`, its variants re-exported by the prelude; `?`, a left-out trailing parameter and the implicit `Some` name that declaration, and a model's own `Option` is another enum. The checker and the IR keep their option representation, so no run changes | [§1.2.8](part_i_values.md#12-composite-types), [H.4](appendix_h_library.md#h4-option), [H.9](appendix_h_library.md#h9-types), [§22.11](part_vii_stdlib.md#2211-option) |
| S7 | the kinds of analysis were bare names (`Dc`, `Transient`, `Ac`, `Noise`) and `Static`, five rows of the compiler's table of built-in names, read by spelling | a kind is a variant of the enum `Analysis` of `std/core.msl`, written `Analysis::Dc` like any enum's variant (a model that wants the bare names writes `use std::core::Analysis::*;`); `Static` is no analysis, the equilibrium solve is `is_static()`; a bare `Dc` is the ordinary unresolved name | [§11.1.1](part_iv_behavior.md#111-one-block-every-analysis), [§14](part_iv_behavior.md#14-core-primitives), [§22.8](part_vii_stdlib.md#228-core-primitives) |
| S8 | `Repr`, `PartialEq`, `Eq`, `PartialOrd`, `Ord`, `Default`, `Debug`, `Hash`, `From`, the six operator traits and `Resolve` were names the compiler provided with no declaration, their signatures written in the compiler | each is declared in `std/traits.msl` and re-exported by the prelude: an ordinary trait a model names, implements and may shadow; an `impl` of one is held to the rules of every trait `impl` (§3.7), and a generic parameter of a trait may be left out where it has a default (`impl BitAnd for Logic<N>`, §3.8.7) | [§2](part_i_values.md#2-repr), [§3.7](part_i_values.md#37-traits), [§4](part_ii_carriers.md) rule 8, [H.8](appendix_h_library.md#h8-traits), [H.10](appendix_h_library.md#h10-operator-traits), [§22.7](part_vii_stdlib.md#227-traits) |
| S10 | `Nature` and `Fn` were bounds the compiler provided with no declaration, two rows of its table of built-in names | each is an `extern "intrinsic" trait` of `std::core`, found by the identity of its declaration (`LanguageItem::PATHS`) and shadowed like any prelude name | [§3.4.2](part_i_values.md#34-files-and-imports), [§22 rule 7](part_vii_stdlib.md#22-standard-library) |
| S11 | the core functions of §14 (`potential`, `flow`, `ddx`, `ac_stim`, `temperature`, `simparam`, `analysis`, `now`, `freq`, `gmin`, `source_scale`) and the type `Analysis` were rows of the compiler's table of built-in names, typed by a second table and lowered by matching their spelling | each is an `extern "intrinsic" fn` declared in `std/core.msl` (`Analysis` an ordinary enum, `is_static()` the equilibrium test), re-exported by the prelude; a call binds its arguments to the declared parameters, and where it may stand is the class of the namespace that declares it (`std::core`, `std::core::solve`, `std::core::analog`) | [§14](part_iv_behavior.md#14-core-primitives), [§22.8](part_vii_stdlib.md#228-core-primitives) |
| S11 (modules) | the core modules `ddt`, `delay`, `limit`, `noise`, `cross` and `at` and the event `settle` were rows of the compiler's table of built-in names, with a second table of their signatures (`limit`'s limiter a parameter kind of its own, `cross`'s argument names a list of their own), lowered by matching their spelling | each is declared in `std/core.msl`: the modules as `extern "intrinsic" module` (§8.5.17; `ddt`, `delay`, `limit`, `noise` in `std::core::structure`, `cross` and `at` in `std::core`), `limit`'s function a parameter bounded by `Fn(f64, f64) -> f64`, and `settle` as `extern "intrinsic" fn settle() -> Event;`, the event written `settle()` like any event a function returns (user decision 2026-11-29; the bare name is the function, `E0430` as the head of an `on`); a placement binds its arguments to the declared ports, and where it may stand is the class of the namespace that declares it | [§8.5](part_iii_structure.md#85-run-settings-and-extern-modules), [§14](part_iv_behavior.md#14-core-primitives), [§22.8](part_vii_stdlib.md#228-core-primitives) |
| S12 | `bound_step(dt)` was a statement spelled as a call, recognized by its spelling in the parser, and `E0404` (`E0121` in a `fn`) out of `analog` | `bound_step` is an `extern "intrinsic" fn` of `std::core::analog`, of stage `linearized`: a call in a reaction body is `E0450` (SM-23), and a module body holds no expression statement, a call or any other (`E0404`) | [§10 rule 8](part_iv_behavior.md#10-behavior-blocks), [§14.10](part_iv_behavior.md#1410-bound_step), [§22.8.3](part_vii_stdlib.md#228-core-primitives) |
| S13 | the carrier methods `changed`, `prev`, `others` and `inflow` were four rows of the compiler's table of built-in names, found by their spelling on any carrier | each is a function of a carrier trait of `std::core` (`Changes`, `Shared`, `Conserved`), which the impls of `std` give the natures that have it; the call resolves to that declaration | [§14](part_iv_behavior.md#14-core-primitives), [§22 rule 7](part_vii_stdlib.md#22-standard-library) |
| S14 | `Bit::rise` and `Bit::fall` were declared in `std/values.msl` with bodies the compiler ignored: the checker mapped the two names to its own built-ins and the elaborator lowered them with guards of its own | the bodies of `std/values.msl` are compiled, as those of any method returning `Event`; a model may write its own `rise` on its own nature, and `Bit<u8>.rise()` is refused because the receiver does not fit `impl Bit` (`E0180`) | [§22.1.5](part_vii_stdlib.md#2215-impl-bit) |
| S15 | `parse_table` and `parse_hex` took any element type, the compiler checking by name that it was `f64`, a tuple of `f64` or an integer, the bounds written as comments | `TableRow` and `Integer` are traits of `std/io.msl` and the bounds of the two functions; the core implements them for those types and a type that does not is refused as before (`E0180`) | [§22.6.4](part_vii_stdlib.md#2264-include_str-parse_table-parse_hex) |
| S16 | two shadowing rules for what the language provides: a core name could not be redefined by a model (`E0457`, for every name of §14), while a name of `std` could | one rule: the prelude's names shadow like any import (§3.4.8); `E0457` is kept for `gnd`, a contextual keyword that no item and no binding of a value takes, while `Nature` and `str` are declarations of `std::core` shadowed like any prelude name, and a model may declare its own `ddt` or `potential` | [§14 rule 1](part_iv_behavior.md#14-core-primitives), [§22 rule 3](part_vii_stdlib.md#22-standard-library), [Part II §6](part_ii_carriers.md#6-continuous-carriers) |
| S17 | the primitive types (`bool`, `str`, `Event`, `uN`, `iN`, `fN`, `usize`, `isize`, `UInt`, `Int`, `Float`) and the node `gnd` were rows of the compiler's table of built-in names, the leaves of the type grammar | the primitives are `extern "intrinsic"` structs of `std::core` and `uN`, `iN`, `fN`, `usize` and `isize` the prelude's names of their families with a width; `gnd` is a contextual keyword; their impls of the traits of H.8 are written in `std` (H.8 rule 7), and the table is gone | [§3.4.2](part_i_values.md#34-files-and-imports), [A.1](appendix_a_lexical.md), [§22 rule 7](part_vii_stdlib.md#22-standard-library) |
