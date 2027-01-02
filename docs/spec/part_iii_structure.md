# Part III. Structure

Structure is what elaboration turns into a fixed netlist: modules, their ports and params, signals,
instances, named expressions and combinational definitions. A definition `y = expr;` is structure:
it is a wire with a function on it. Behavior with time is Part IV.

**Terms defined here:** module, port, operand, result, param, structural param, const context,
named expression, discrete expression, continuous expression, definition, delayed definition,
anonymous definition, loop, relaxation, generation, instance, placement, direct dependence, template,
implicit param, effective multiplicity, extern module, alias, target (of an alias), quantity.

Error codes of this part: `E03xx`. Rule citations and error tables follow §0.2.

---

## 8. Modules

A **module** is ports, params and a netlist of signals and instances, fixed at elaboration. Its
time-dependent behavior is written in `analog for` and `digital for` blocks (§10).

**Syntax**

```
module_decl    ::= attrs 'pub'? ( 'extern' STRING )? 'module' IDENT generics?
                   '(' ( port ',' )* ')' ( '->' type )? ( 'where' expr )? '{' module_item* expr? '}'
port           ::= attrs dir? IDENT ':' ( sigtype | type ) ( '=' expr )?         // a value type: an operand, in a module with a result (§8.1.4); attrs: doc comments and `#[doc]`; `#[stage(S)]` on a port of an `extern "intrinsic"` module; any other attribute is `E0904`
dir            ::= 'in' | 'out'
sigtype        ::= 'flip'? path generic_args? | '[' sigtype ';' expr ']'
module_item    ::= attrs 'pub'? ( param | signal_decl | 'let' pat '=' expr ';' )
                 | attrs place '=' expr ( 'after' expr )? ';'                    // a definition
                 | gen<module_item>
param          ::= IDENT ':' type ( '=' expr )? ( 'where' expr )? ';'
signal_decl    ::= 'signal' IDENT ':' sigtype ( '=' expr )? ';'
gen<X>         ::= attrs 'for' pat 'in' expr '{' X* '}'
                 | attrs 'if' expr '{' X* '}' ( 'else' ( '{' X* '}' | gen<X> ) )?
place          ::= path ( '[' expr ']' | '.' IDENT )*                           // a carrier, an element or a field of one
instance       ::= callee '(' ( expr ',' )* ( IDENT ':' expr ',' )* ')' ( '{' ( IDENT ( ':' expr )? ',' )* '}' )?
callee         ::= path generic_args? | call | '(' expr ')'
template       ::= path generic_args? '{' ( IDENT ( ':' expr )? ',' )* '}'
alias_decl     ::= attrs 'pub'? 'alias' IDENT generics? '=' path generic_args? ( '{' ( IDENT ( ':' expr )? ',' )* '}' )? ';'
```

| Form | Written | Defined in |
| --- | --- | --- |
| module | `module Name(ports) [-> T] { items [result] }` | §8, §8.1, §8.2 |
| extern module | `#[link(…)] extern "abi" module Name(ports) { params }` | §8.5 |
| template | `Name { params }`: a value of type `Name` | §8.4 |
| instance | `let x = Name(connections) { params };`, or a call inside an expression | §8.2, §8.3 |
| alias | `alias Name = Target { params };`: a module with some params bound, placed `Name(connections) { params }` | §8.6 |

**Static semantics**

- **§8 rule 1** A module declaration is an item at namespace scope, a file or an inline `mod` (§3.4). A behavior block for it may sit in any namespace of the same file (§3.4.3). It **MUST NOT** appear
  inside a module body, a behavior block or a function.
- **§8 rule 2** A module's name is a type (§8.4). It shares the namespace of types of its file.
- **§8 rule 3** A module declared with `-> T` **MUST** end its body with an expression of type `T`, the
  **result** (§8.3). A module declared without `-> T` **MUST NOT** end its body with an expression.
- **§8 rule 4** Generic parameters are types (`T: Repr`), natures (`S: Nature`, with an optional
  default), module bounds (`C: Fn(P)`, §8.4) and const generics. A `where` after the port list
  constrains const generics and **MUST** hold at elaboration.
- **§8 rule 5** A module and all its behavior blocks **MUST** be in one file (§3.4).
- **§8 rule 6** The behavior blocks of a module are not an `impl`; what they share is a named
  expression of the body (§8.2). A module takes `impl` as [§3.1.4](part_i_values.md#31-impl)
  says, `impl Tr for M { .. }` and an inherent `impl M { .. }`, and so does an alias (§8.6.2).

> **Resolution.** §8 rule 3 makes the correspondence between `-> T` and the trailing expression
> mandatory in both directions. The source design states only that the result is the last expression.

**Dynamic semantics**

- **§8 rule 7** A module does nothing by itself at run time. Its run-time effects are its definitions
  (§8.2), its instances, and its behavior blocks (Part IV).
- **§8 rule 8** Elaboration evaluates const generics, checks params (§8.1), runs generation (§8.2.7)
  and places every instance (§8.3). The result is fixed for the whole session unless the host
  re-elaborates.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0301` | module declared with `-> T` has no result expression, or the result is not of type `T` | elaboration |
| `E0302` | module declared without `-> T` ends its body with an expression | parse |
| `E0303` | module declaration nested in a module body, a block or a function | parse |
| `E0304` | the `where` after the port list is not a `bool` expression over const generics and params; one that is false is `E0317` (§8.1.1) | elaboration |

**Examples**

```rust,complete
/// Ideal resistor.
module Resistor(p: Electrical, n: Electrical) {
    /// Resistance, in ohms.
    r: f64 where r > 0.0;
    tc1: f64 = 0.0;
    tnom: f64 = 300.15 where tnom > 0.0;
}

analog for Resistor {
    i(p, n) +> v(p, n) / (r * (1.0 + tc1 * (temperature().unwrap_or(AMBIENT_TEMPERATURE) - tnom)));
}
```

### 8.1 Ports and params

A **port** is a name in a module's port list. It is a carrier, a bundle of carriers, or, in a
module with a result, an operand. A **param** is a value fixed during a solve: the model reads it, the host sets it.

| Port | Written | Connected to |
| --- | --- | --- |
| carrier of a one-driver discrete nature | `in a: Bit<T>`, `out q: Bit<T> [= initial]` | a carrier; an `in` port also takes a discrete expression, which is an anonymous definition (§8.2.9) |
| carrier of any other nature | `p: Electrical`, `sda: Sda [= initial drive]` (`Sda` a nature that implements `Resolve`) | a carrier (a net) |
| bundle | `tx: Stream<T>`, `rx: flip Stream<T>`, `in s: Stream<T>` | a bundle carrier or a bundle literal (§7) |
| operand, in a module with `-> T` only | `x: f64` | an expression (§8.3) |

An **operand** is a port of a value type in the list of a module with a result. At each instance it
names the expression the caller wrote in that position (§8.3.1). A module with no result has none:
a value type in its list is `E0324` (§8.1.4).

A param is written `name: Type [= default] [where condition];` in the body.

| Part | Example |
| --- | --- |
| no default: required | `r: f64;` |
| `Option`: may be left out (§3.2) | `rs: Option<f64>;` |
| `where`: a boolean over this param and earlier ones | `n: f64 = 1.0 where (0.1..=10.0).contains(n);` `vmax: f64 where vmax > vmin;` |

A **const context** is a position evaluated at elaboration: a `const` item, a const generic
argument, a generation range or condition, an array length, a param default and a `where` condition.

**Static semantics: ports**

- **§8.1.4** The type of a port decides its kind. A nature or an array of natures makes a carrier
  port: a port whose type implements `Nature` is a carrier port (§4). A bundle type makes a bundle port. A value type makes an operand, and only in a module with
  a result; a value type in the port list of a module with no result is `E0324`, and the message
  names what to write instead: a param, or a result. **A module with no result is placed: its list
  is a port list, and names the carriers it is wired to. A module with a result is called: its list
  is an argument list, and after its carrier ports it takes operands, bound and typed as the
  arguments of a function are ([§3.2](part_i_values.md#32-parameters-and-calls)).**
- **§8.1.5** A carrier port of a discrete nature, that is, one whose type implements `Discrete<V>` (§4), and that does not
  implement `Resolve` (rule 8 of §4), **MUST** have a direction, `in` or `out`. A carrier port of any other nature
  **MUST NOT** have one. A bundle port takes no direction, `flip` in its type, or `in` (§7). An operand **MUST NOT** have a
  direction. The half "does not implement `Resolve`" is prose: the language has no negative bound.
- **§8.1.6** `in` is read. `out` is driven by this module and is read inside it like any of its
  carriers. A module **MUST NOT** write an `in` port (§5.2).
- **§8.1.7** `= expr` on a port is the first commit of this module's drive of that port (§5.2, the
  table of §8.2.10). It is allowed on an `out` port and on a port of a resolved nature. It is an
  expression of stage `param` (Appendix B.2.1, row 10) over constants, const generics and the
  module's params wherever the body declares them, as the `where` of a module reads them (§8.1.1):
  `out q: Bit<T> = reset` with `reset: T;` in the body is legal. It is `E0210` when it reads a
  carrier or a probe, `E0323` when it reads an `analysis`-stage function. On an `in` port it is
  the value used when no instance connects it, which is the top; where an instance connects it,
  the connection gives the value and the `= value` is discarded, with the warning `W0301`. On a
  port of a continuous nature and on an operand it is `E0311`; on a bundle port, `E0264`.
- **§8.1.8** Every port **MUST** be connected at every instance, except a trailing operand whose type implements
  `Omittable`, which reads `Omittable::omitted()` when left out (§3.2). A carrier port is never optional.
- **§8.1.9** Connections are positional. After them, optional operands **MAY** be passed by
  name (§3.2).
- **§8.1.10** A carrier port **MUST** be connected to a carrier of the same discrete nature, or
  of a compatible continuous nature (§6.1.3), with the same array shape, visible in the parent.
  `gnd` connects to a port of any continuous nature (§6).
- **§8.1.11** An `out` port **MUST** be connected to a carrier the parent may hand to one driver: a
  signal of the parent, an `out` port of the parent, or an element or bundle field of one. It takes
  no expression. The instance then holds the drive, and §5.2 forbids a second one. A node or `gnd` among the elements of an array
  connected to a port of carriers is `E0250`, as at a single port.
- **§8.1.12** An `in` port takes a carrier or a discrete expression (§8.2.10). An expression there
  is an anonymous definition of the parent (§8.2.9). An expression of a stage later than `discrete`
  there is `E0316` at the call, written there or reached through a `let`, a function or a result
  (Appendix B.2.1, row 13): `transition(v(a), …)` is rejected. The rule is the one of §8.2.5.
- **§8.1.13** An operand takes any expression of its type, discrete or continuous. It **MAY**
  probe: `slew(v(a), …)` is accepted.
- **§8.1.14** The ports of the top module are connected by the host (§23.1). The host drives
  each node port with a host source, a potential source to `gnd` with a DC value, an AC
  stimulus and a piecewise-linear waveform (`E0810` when a run has none). A top module with no result takes no operand
  (`E0324`); `E0811` is said of an **operator** named as the top, that is, a module with a result, whose operands the host
  cannot drive as a source.

> **Amendment.** (question 12, decided 2026-12-24 by delegation) §8.1.1: a `where` that is false is always `E0317`, that of a module as that of a param; `E0304` is only the `where` of a module that is no `bool` expression over const generics and params.

> **Amendment.** (question 39, decided 2026-12-24 by delegation) §8.1.11: a range of an array (§1.5.9) is a value: it connects to an `in` port, is `E0314` at an `out` port and is `E0315` at a port of nodes.

> **Resolution.** §8.1.7 rejects `= expr` on a port of a continuous nature. A node's starting value
> is given where the node is declared (§6) or by the host's nodeset (§18), so that it is given once.

> **Resolution.** §8.1.11 lists what an `out` port accepts. The source design says only that a port
> connects to a carrier and that a one-driver carrier has one drive (§5.2).

**Static semantics: params**

- **§8.1.1** `where` is a `bool` expression over this param and the params declared earlier in the
  body (Appendix B.2.1, row 9, stage `param`): one that reads a later param, a carrier, a probe or
  anything later than `param` is `E0318`. It is checked at elaboration (`E0317`) and on every host
  `set` (`E0802`). The host reads it as the param's bounds (§23.2). The `where` of a module, after
  its port list, is the same position: a `bool` expression over const generics and params, `E0304`
  when it is not, false at elaboration `E0317`, and false after a host `set` `E0802`. The `where`
  of a **signal** is a position of its own: [§5.1.11](part_ii_carriers.md#51-declaring-and-reading).
  When the value of a placed param reads a param of the placer that is not a
  constant (`Scale(x) { k: g }`, `g` a param of the placer), the `where` of the placed param cannot
  be decided where the placement is written. It is then judged twice: at elaboration, for each
  instance of the placer, over the values the params of that instance have (what its placement gives,
  the default for the rest), where a false `where` is `E0317` naming the placed param (`Scale.k`, not
  the placer's); and again when the run starts, over the values the run starts with, which differ from
  those only if a `--param` or a host `set` changed a param the `where` reads (a refused `set` is
  `E0802`).
- **§8.1.2** A param is **structural** when it is read in a position that admits only `const`
  (Appendix B.2.1, the rows marked with a dagger): generation (§8.2.7), a const generic
  argument, an array length, an integer or float width, a discriminant, the default of a later param that is itself fixed at
  elaboration (a structural param, or a param of an elaboration-value type, §8.1.19) or that reads an item of a template
  (`(M { g: gain }).g`: a template has a value at elaboration alone), the template at the head of a placement and
  every condition, index and call that
  chooses structure, the trip count of a loop whose body places or contributes (§8.3.4). The index of a generation `for` may stand
  in each of these positions too, as its value in the iteration (§3.9.2); what the loop declares is an array, whose elements have one
  type (§8.2.23). Whether an
  optional argument of an intrinsic item is given (`Some` or `None`) is a choice of structure decided at elaboration, so a param
  read to decide it is structural, and one that is not settled before the run is `E0452`. A param read to decide it is
  one that a branch toward the argument reads (a condition, a scrutinee, a pattern test or a guard of an arm,
  an operand of `&&` or `||`) on some path, whatever the other params hold, and it is structural even
  when every arm gives the same presence: `if k { Some(w) } else { Some(w * 2.0) }` makes `k` structural
  and not `w`. Nothing
  else makes one structural: the class of the conditional `if` reads this classification and does
  not feed it. A param read through an instance (`g.n`, §8.2.8) in such a position is structural in the
  module of `g`, as one read there is. One reader is not of this kind and is kept as it is: a param that alone selects the
  kind of a branch is structural (§11 rule 3), which is **exception** 11. A structural param is fixed at elaboration; a host
  `set` of it during a run is refused (§8.1.24).

  A param is structural by the part that is read. Of a param whose type is an enum, which variant it holds is one part
  and what the variant carries is another. A position of this rule that reads only which variant it is (a pattern that
  binds nothing of what the variant carries, or a call of a function whose body reads no more of that argument) makes
  the **variant** structural, and what it carries stays a value of the run: a host reads it, sets it, sweeps it and
  differentiates by it as any param. For an optional param the variant is whether it is given: `p.is_some()` in a
  condition that chooses structure fixes that `p` is given, and `p.unwrap()` beside it reads the value the run holds. A
  position that reads what the variant carries makes the param structural whole.
- **§8.1.3** Units, param name aliases, Monte Carlo distributions, nodesets and "exclude from gradients" are
  not model text. `///` documents a param (§21). The rest belongs to the host session (§23).
- **§8.1.15** A param's type is a value type. A module's name is one (§8.4). A param is never a
  carrier and is never written by a model: there is no assignment form for it. The type is a number, a `bool`, an enum, `str`, a module,
  or a struct, a tuple, an array or an `Option` of these, or a function type (§1.2.10); any other (a node, a carrier, an event, a range, an
  iterator, a composite that holds a function type) is `E0180`. A param whose type holds a `str` or a module in any part, and one of a
  function type, is an elaboration value like a `str` param (§8.1.19).
- **§8.1.16** A default is an expression over constants, const generics and earlier params (stage `param`; Appendix B.2.1, row 7); reading the param itself or a later one is `E0321`. A param that nothing binds (§8.1.17) *holds its default*: its value is the default over the values its earlier params hold in that instance, and it is recomputed when a host `set` changes one of them (§8.1.23). The default of a param fixed at elaboration is folded then, and the params it reads are structural (§8.1.2); that holds of a param structural by its variant alone, whose default is folded whole (`w` of `p: f64? = Some(w)`). (PARA REVISÃO, live-param-defaults, 2026-12-24)
- **§8.1.17** A param with no default is **required**, except a param whose type implements
  `Omittable` (§3.2.2), which is `Omittable::omitted()` when nothing binds it: `None` for `T?` and
  for `Option<T>`. Every instance and every template **MUST** bind a required param (`E0319`). For
  the top module the host binds it. A param holds the last value that bound it, in the order:
  default, an alias's block, the placement's block, the host. A param the host gave, before the run or by a `set`, no longer holds its default: it keeps the host's value until the session ends, whatever the params its default reads become. (PARA REVISÃO, live-param-defaults, 2026-12-24)
- **§8.1.18** At an instance whose head is a module or an alias (§8.6.6), params are bound in a block, `Name(ports) { name: value }`,
  under the one argument rule of [§3.2](part_i_values.md#32-parameters-and-calls): a left-out optional param is
  `Omittable::omitted()`, and a value that does not unify with its param's type and has a `Lift` is lifted (`Some` for a `T` given
  for a `T?`). A name **MUST** be a param of the module and **MUST NOT** repeat (`E0320`).
- **§8.1.19** A bound value is an expression over the parent's params, constants and const
  generics (stage `param`; Appendix B.2.1, row 8). A value later than `param` is `E0321`, and `E0323`
  when what it reads is a function of stage `analysis` (§14.4: `temperature()`, `simparam(..)`). It
  **MUST NOT** read a carrier, a probe, the environment (§14.4) or an instance result. A bound value
  of an elaboration-value type is legal when its content stage is at most `param`: a text, a
  template, a closure over params and constants; a closure that probes a node it captured and a reference are no param
  values (`E0321`), a reference being passed by a port, and a closure that probes only its own parameters is one
  ([§3](part_i_values.md#3-functions) rule 7). A bound closure's environment is recomputed at a host `set` of a param it captured
  (§8.1.23); the leaf is fixed. The host cannot `set` a param of such a
  type: the metadata lists it as not settable, and a `set` of it is `E0803` (§23.1 rule 7).
- **§8.1.20** Params **MUST** be declared at the top level of the body, never inside generation.
- **§8.1.21** The environment functions of §14.4 whose stage is `analysis` or later **MUST NOT**
  appear in a position Appendix B.2.1 bounds at `const` or `param`: the code is the position's
  (`E0188`, `E0321`, `E0323`).

> **Amendment.** §8.1.1: a `where` that reads a param of the placer is judged at elaboration over the
> values each instance of the placer has, not over the defaults of its params: a default that breaks
> the `where` refuses no instance whose placement gives a value that meets it, and a value given that
> breaks it is `E0317` at elaboration. Decided under the user's delegation, 2026-12-24;
> pending user review.

> **Amendment.** §8.1.2: an initial value is no position that makes a param structural. A param that only an
> initial value reads may be swept by a `Dc` analysis and `set` during a run; neither commits the initial
> value again (§9 rule 4, §16.1 rule 2). The initial value is the one of the params the analysis starts with
> (§5.1.9), which in a sweep are those of its first point. An implementation computes it at elaboration, so a
> `set` made between the elaboration and the start of the run would not reach it and is refused with `E0803`;
> the value is given before the elaboration. Decided under the user's delegation, 2026-12-24;
> pending user review.

> **Resolution.** §8.1.2 adds array lengths and instance-placing trip counts to the structural
> params. Both change the elaborated netlist, as generation does.

> **Resolution.** §8.1.2 counted every param a later default reads (generics phase D fix round 2, 2026-11-24, option 1), because a default was folded once. Option 2 (`live-param-defaults`) recomputes the default at a host `set` (§8.1.16, §8.1.23), so only the default of a param fixed at elaboration fixes what it reads. **Approved**: 2026-11-24 - user: "ROADMAP `live-param-defaults` is option 2" (PARA REVISÃO, live-param-defaults, 2026-12-24)

> **Resolution.** §8.1.16, §8.1.19 and §8.1.20 are implied by "a value fixed during a solve" and by
> the host listing params from the body (§21). §8.1.21 follows from elaboration preceding analysis.

**Dynamic semantics**

- **§8.1.22** A param is constant during every solve (§16.2). Its value changes only by
  a host `set` (§9 rule 4).
- **§8.1.23** When a host `set` changes a param, every value bound from it (§8.1.19) and every param that holds a default reading it (§8.1.16) is recomputed, an instance before its children and a param before the later ones of its instance, and every dependent `where` is checked again. (PARA REVISÃO, live-param-defaults, 2026-12-24) A `set` that violates a `where` is refused (§23).
  Params given together (those of one run request, or of one point of a batch) are written together:
  each `where` is checked once, on the values they leave (§23.1 rule 6).
  A part of a composite param the host gives (a field, an element, the payload of a variant, at any depth) is that part
  alone: the other parts keep following the default the param holds, and the part stays given when a param the default
  reads changes later. The values of one write are all put in place first and what follows them is recomputed once, after
  them, with the parts given kept, so their order changes nothing. A part of a variant the value does not hold is kept
  aside and stands again when the value holds that variant. A param given whole follows its default no longer. (PARA REVISÃO,
  live-param-defaults, 2027-01-02)
- **§8.1.24** A host `set` of a structural param during a run is refused. The host re-elaborates. Of a param whose variant
  alone is structural (§8.1.2), a `set` that keeps the variant is a `set` of a value and is taken; one that changes it
  (a value for a param that was not given, `None` for one that was) is refused as a `set` of a structural param.
- **§8.1.25** An operand is evaluated as §8.3.1 states. It has no storage and no events.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0310` | wrong direction for the port's kind, or a missing one (§8.1.5) | elaboration |
| `E0311` | `= expr` on a port of a continuous nature or on an operand (§8.1.7) | elaboration |
| `E0312` | a port left unconnected, or too many connections (§8.1.8) | elaboration |
| `E0313` | a carrier port connected to a carrier of another array shape (§8.1.10) | elaboration |
| §6.1 | a carrier port connected to a carrier of another kind (`E0250`) or of a different or incompatible nature (`E0251`) | elaboration |
| `E0314` | an expression, or a carrier the parent cannot hand over, connected to an `out` port (§8.1.11) | elaboration |
| `E0315` | an expression connected to a carrier port that is not an `in` port | elaboration |
| `E0316` | a continuous expression connected to an `in` port (§8.1.12) | elaboration |
| `E0317` | `where`, of a param or of a module, is false at elaboration: for the values the placement gives, or, when a value reads a param of the placer, for the values the params of the placer's instance have; judged again when the run starts, if a `--param` or a host `set` changed one | elaboration |
| `E0318` | `where` is not `bool`, or reads a later param or anything later than `param`; the `where` of a signal is included | elaboration |
| `E0319` | a required param is not bound (§8.1.17) | elaboration |
| `E0320` | a param block names no param of the module, or names one twice | elaboration |
| `E0321` | a bound param value or a default is not an expression over params and constants; the `count` of an `impl InstanceMultiplicity` reads the solution or emits (§8.5.6) | elaboration |
| `E0322` | a param declared inside generation | elaboration |
| `E0323` | a function of stage `analysis` where the position's row of Appendix B.2.1 gives `E0323` (the default of a param, a bound param value, an initial value: rows 7, 8, 10; §8.1.21); rows 1 and 9 give `E0188` and `E0318` | elaboration |
| `E0324` | a parameter of a value type in the port list of a module with no result | elaboration |
| §5.2 | a second drive of a one-driver carrier (`E0220`); a write to an `in` port (`E0222`) | elaboration |
| §23.1 rule 6 | a host `set` that makes a `where` false (`E0802`); a `set` that targets a structural param during a run is `E0803` | host |
| `W0301` | a warning: an `in` port with `= value` that an instance connects; the connection gives the value (§8.1.7) | elaboration |

**Examples**

```rust
module AsyncFifo<T: Repr, const A: u32>(in wclk: Bit, in rclk: Bit, rx: flip Stream<T>, tx: Stream<T>)
    where A >= 1 { }   // the body is elided
```

```rust,fragment
let ramp = transition(vref * (code as f64) / 256.0, 0.0, tedge, tedge);   // in port: a discrete expression
let lim  = slew(v(a), 1M, 1M);                                           // operand: may probe
```

### 8.2 The body

The body is the netlist. Its items appear in any order. Every name is visible in the whole body
and in the module's blocks.

| Item | Example |
| --- | --- |
| param | `c: f64 = 1p where c > 0.0;` |
| signal | `signal mid: Electrical;` `signal q: Bit<u8> = 0;` |
| instance | `let r1 = Resistor(a, b) { r: 1k };` |
| named expression | `let half = r / 2.0;` `let drift = v(p, n) * 1e-3;` `let acc = idt(v(a));` |
| definition | `y = a & b;` `busy = st != Tx::Idle;` `q = !(r \| qn) after tpd;` |
| generation | `for k in 0..N { … }`, `if cond { … }` |

**`let` names an expression.** A **named expression** is a body item `let pat = expr;`. It writes
nothing and has no events. Wherever the name is read, the expression is evaluated there.

**`=` defines a discrete carrier.** A **definition** is a body item `place = expr;`. It makes this
module's drive of the carrier a combinational function of what the expression reads. A **delayed
definition** carries `after d`. An **anonymous definition** is an expression connected to an `in`
port (§8.1.12): the parent drives an unnamed carrier with it.

A definition, an anonymous definition and the delay of an `after` are positions that admit the stage
`discrete` at most (Appendix B.2.1, rows 12 and 13). An expression of a later stage is the code of the
position (`E0336` in a definition, `E0316` at an `in` port), written there or reached through a `let`,
a function or a result; the message names the chain. The words "discrete expression" and "continuous
expression" survive only as a reading of that order: a **discrete expression** is one of stage
`discrete` or earlier, and a **continuous expression** is any one of a later stage.

**Static semantics: names and `let`**

- **§8.2.11** Ports, params, signals and `let` names of one module share one namespace. A name
  **MUST** be unique in it, across generation arms too.
- **§8.2.12** A body `let` names an expression of the module: **a named value**, evaluated once in each context that reads
  it, whose every read in that context is the same value (§8.2.27). It is not a local and not a place (§1.5.12): assigning it
  is `E0183`. A local is declared by a `let` inside a block or a function. Which body and `analog` `let`s the host reads by
  path, and how a shadowing `let` is listed, is [§21](part_vi_io.md#21-metadata) rule 5.
- **§8.2.13** A `let` with a pattern names each component: `let (r, f) = (…);` names two
  expressions.
- **§8.2.14** A `let` whose expression is the placement of a module **names the instance**, whether the module has a result
  or not and whether it takes operands or not (§8.3.3, SM-11): `let v1 = VoltageSource(a, gnd) { dc: Some(1.0) };`
  names the instance `v1`. Its pattern **MUST** be an identifier (`E0180`), so the result of a module is taken apart in a second
  `let`: `let taken = M(x);`, then `let (a, b) = taken;`. For a module with no result, the name is then used only as
  the head of `inst.name` (§8.2.8); for a module with a result, the name reads the result (P5.4) and member access applies to
  that value first (§8.2.8). The name is the instance's path component, which the host reads (§21).
- **§8.2.15** A `let` whose expression contains placements places each of them once, at the `let`,
  not once per read (§8.3.3).
- **§8.2.16** A `let` **MUST NOT** read its own name, directly or through other `let`s. The one
  exception is feedback through an instance, under §8.3.5.
- **§8.2.17** The type of a `let` is the type of its expression. Where it may be read follows from
  what it reads: a continuous expression is read only where §3 allows a probe; an `Event` only in
  event positions (§13); an expression that calls `emit` only where `emit` is allowed (§19).
- **§8.2.18** Inside a block or a function, an immutable `let` is the same rule read in one place.

> **Amendment.** (question 24, decided 2026-12-24 by delegation) §8.2.14: the `E0180` of a pattern that is no identifier is confirmed.

> **Resolution.** §8.2.11 requires unique names even across the arms of one generation `if`. A
> module variant is selected with a template (§8.4), not with two items of one name.

> **Resolution.** §8.2.14: when a module has a result, the `let` name reads the result, and member
> access applies to that value first: a member the type of the result has is that member. Any other name is a `pub` item of the
> module, read as that of any instance (§8.2.8). The host reaches every `pub` item by path (§21; G.48), one a member hides included.

**Static semantics: definitions**

- **§8.2.5** A definition is recomputed only when a carrier or param it reads changes. Its
  expression and its delay admit at most the stage `discrete` (Appendix B.2.1, row 12): no probe, no
  `now()`, `freq()`, `gmin()`, `source_scale()`, `is_static()` or `last_accepted(..)`, directly or
  through a `let`, a function or a result (`E0336`). It **MAY** read `temperature()`, `simparam(..)`
  and `analysis(..)`, whose stage is `analysis`. An analog value is sampled in a reaction (§12.1).
  The four restatements of this rule (the paragraph above §8.2.11, §8.1.12, §8.3.4's table and
  §8.3.9) state the same row of Appendix B.2.1 and add nothing to it.
- **§8.2.6** A definition between carriers of the same width and different types is written with
  the stdlib `cast` (§22.1): `byte = cast::<_, u8>(sh).unwrap();`. The receiver of `unwrap` has no
  expected type, so the target is written (§1.4.4). There is no implicit conversion.
- **§8.2.9** An anonymous definition obeys every rule of a definition without `after`. Its carrier
  belongs to the parent, has no name, and is read only by the port it is connected to.
- **§8.2.10** The target `place` of a definition or a commit **MUST** name a discrete carrier, or an
  element or field of one, that this module may drive. The **ownership table** is the one statement
  of who drives each declared thing and of what `= expr` on its declaration means:

  | Declared thing | Who drives it | `= expr` on its declaration | With no `= expr` |
  | --- | --- | --- | --- |
  | a param | the last of: its default, an alias's block, the placement's block, the host (§8.1.17) | the value when nothing else binds it | required (`E0319`); `Omittable::omitted()` for a type that implements `Omittable` |
  | a signal; an `out` port; a bundle field `M` produces (§7) | the declaring module, by definitions or by commits, never both (`E0221`); a carrier handed to an `out` port is the instance's | the first commit of that drive | the drive starts at the `Default` of the driven type, else `E0187` (§5.2.12); a carrier an undelayed definition drives needs none (§3.3.4) |
  | a carrier or port of a resolved nature, decided per instantiation (§4 rule 8) | one drive from each module that can name it | the first commit of the declarer's drive | each drive starts at the `Default` of its driven type, else `E0187`; a module that holds no drive gives none and needs none (§5.2.3) |
  | an `in` port | the placer | the value when no instance connects it, which is the top; a connection discards it (§8.1.7) | at the top: the host's value, else `Default`, else `E0187` (§23.1 rule 9) |
  | a node declared in a body | contributions of every module that can name it | the initial guess of the solve and the initial condition of the transient; one that a loop of potential sources contradicts is `E0503` (§16) | none |
  | a port of a continuous nature; an operand | the placer's node; an argument | `E0311` | n/a |
  | a bundle port | by its fields (§7 rule 10) | `E0264` | n/a |

  Its second column, per target of a definition or commit written in a module `M`:

  | Target | A definition or commit by module `M` |
  | --- | --- |
  | a discrete signal declared in `M` | allowed: `M` holds the drive unless it hands the carrier to an `out` port, whose instance then holds it |
  | an `out` port of `M`; a bundle field `M` produces (§7) | allowed |
  | a port or signal of a resolved nature that `M` sees, a `pub` one of its instances included | allowed: `M` holds its own drive, one per module that can name it |
  | an `in` port of `M`; a bundle field `M` consumes | `E0222` |
  | a one-driver carrier of an instance of `M`, `pub` or not | `E0222`: a parent never writes a child's drive |
  | a carrier already handed to an instance's `out` port (§8.1.11) | `E0220` (a second drive) |
  | a node, a param, an operand, a `let` name | `E0222` |

  An initial value given by a module that does not hold the drive, or twice, is `E0223`; on levels a
  definition without `after` drives it is `E0338` (§8.2.21). Direction is the statement of who
  drives a one-driver port, so a port of any other kind takes none (`E0310`, §8.1.5). A definition,
  a commit, an initial value and a connection of an array of carriers are those of each element.
- **§8.2.19** The expression's type **MUST** be the value type of the levels the `place` names.
- **§8.2.20** Within one module, a carrier is driven by definitions or by commits of reactions,
  never both (§5.2). Several definitions **MAY** target disjoint levels of one carrier. Two
  definitions that share a level are an error. A level no definition names holds the carrier's initial value (§3.3.4).
- **§8.2.21** A carrier whose drive is a definition without `after` **MUST NOT** have an initial
  value on the levels defined. A delayed definition **MAY** have one: `out q: Bit = false` with
  `q = !(r | qn) after tpd;`.
- **§8.2.22** The delay of a delayed definition is an `f64` discrete expression. It **MAY** read
  the new value: `y = a & b after if a & b { tr } else { tf };`.

> **Resolution.** §8.2.10 lets a parent hold its own drive of a `pub` resolved carrier of a child.
> §5.2 lets any module that sees a resolved carrier drive it, and §8.2.8 lets a parent attach its
> own branches to a public node.

> **Resolution.** §8.2.20 reads "one `=` definition" per level, so two definitions of different
> fields compose, as two reactions that commit different fields do (§12.1.2).

> **Resolution.** §8.2.21: an initial value under an undelayed definition would be replaced in the
> microstep that commits it. Rejecting it keeps `prev()` and `changed()` at `(0, 0)` unambiguous
> (G.51). An array of carriers is judged per element ("on the levels defined"): an initial value
> beside undelayed definitions of some elements is the value of the others, and is `E0338` only
> when the definitions name every element. *(**Approved**: 2026-11-25 - user: "Essas pendencias, pode decidir tu".)*

**Static semantics: generation, visibility**

- **§8.2.7** **Generation** is `for` and `if` at the statement level of a body or a `digital` block. It runs at
  elaboration, and it is the pruning of a `const` condition in a position that requires one (Appendix B.2.1 row 3): a range or
  condition that is not a const expression over params, constants and const generics is `E0340`. A module **MAY** place itself under
  an `if`; elaboration unrolls it. A recursion whose depth is not `const` and whose body makes structure is `E0126`; a nesting of
  instances beyond the limit of Appendix C.2 is `E0341`. **Generated arrays**: an item declared under a generation `for` is an array
  keyed by iteration (`for k in 0..3 { pub signal q: Bit; }` declares `q[0..3]`), and the parent reaches `m.q[1]`; an inner `if` that
  elaborates the item for some iterations only leaves **gaps**: the array holds an element for those iterations alone. An index known
  at elaboration that names a gap or lies outside the array is `E0342`; an index known only in the run is a panic of the run, `E0105`. An array with
  a gap has no value as a whole: read whole, or handed whole to a port or a function, it is `E0342` naming its first absent element.
- **§8.2.23** An item declared in a generation `for` makes an array, one element per iteration in
  iteration order, indexed from 0. Nested `for`s nest the array. Inside the loop body the name
  denotes the current iteration's element. The `for` runs over what a `for` of a function does (§1.8.9): a range, an array or an
  iterator, in order, its pattern binding the parts of each element as constants of the iteration. The elements of an array have
  one type, so the type of a signal declared in the loop **MUST NOT** read the index of the loop, directly or through a `let`
  (`E0188`): `for i in 1..3 { signal s: Bit<UInt<{ i }>> = 0; }`.
- **§8.2.24** An item declared in a generation `if` exists only when its arm is elaborated. A
  reference to an item that does not exist is an elaboration error.
- **§8.2.8** `pub` on an item makes it visible to the parent as `inst.name`. Of an instance whose module has a result, the name reads
  the result (§8.2.14); a member the result's type does not have is a `pub` item of the module. A parent **MAY** read
  a public carrier, a public param or a public named expression, probe a public node, and attach its
  own branches to a public node. A parent never writes a child's drive and never contributes to a
  child's branch. Without `pub`, an item is invisible to other models. The host observes everything
  (§21). Where a constant is needed (Appendix B.2.1, rows 1 and 8), a param or a named expression of a
  placed instance is one: it has the value the placement gives it, in any order of the source; items
  that need one another are `E0332`, and one that reads a value of the run is refused with the code of
  the row, `E0188` for row 1 and `E0321` for row 8. The same read goes through the children of a child, at any depth (`p.mid.c0.sn`,
  `bank.cells[1].c0.q`): each name of the path **MUST** be `pub` in its module, and the item at its
  end reads as it does one level down, a `pub let` in the reader's context. The one item read
  without `pub` is a named `let` at the top level of an `analog` block of the child, at
  `inst.analog.name` (§11 rule 6): the path is the one the host reads (§21
  rule 5), a placement under a generation `if` or in an array reads as any item does, and the
  value is the one the child's block computes, in every analysis and at the iterate of the solve,
  with its derivatives. A parent's own `analog` block reads it too. The reader computes it from
  the part of the child's block the `let` depends on, or the child computes it and the reader takes
  each `f64` of it from a potential the child contributes; the two give one value. The child
  computes it where the reader cannot: the value reads a branch flow or `inflow()`, which is the
  flow of the child's branch, it places a module, a noise source or an `ac_stim`, of which there is
  one, or it needs a local where the reading code binds none. Such a `let` with a part that is no `f64` (a
  `bool`, an integer, an enum, a `str`) has no potential to be read from: `E0460` at the read. A name that is
  no top-level `let` of an `analog` block is `E0343`, or `E0161` where the child was placed through a
  callable param and its module lacks it. A value the reader computes, and a public param or named expression it
  reads, takes a literal or a default param of the
  child at its value at elaboration, so a host write of such a param, or of a param its default reads, (PARA REVISÃO, live-param-defaults, 2026-12-24) after the session opened is
  `E0803` naming the reader, as is one of a param of an instance between the two that the placement of the child
  passes on; a run param of either, or of one leaf of it, reaches every reader, at any depth.

> **Amendment.** (PARA REVISÃO, live-param-defaults L126, rule approved 2027-01-02, not built) §8.2.8, §8.1.2: a read of a `pub` param of an instance the module places by name, written in a bound param value (Appendix B.2.1 row 8) or in a default (row 7) of a param that is not fixed at elaboration, fixes nothing. The value is *derived* from that param (§8.1.23): a host `set` of it recomputes the value, each param after those it reads, whatever the order of the source; params that need one another are `E0332`. Where the value is given to a param fixed at elaboration, and in every other position of rows 1 and 8, the read is a constant as before, and so is a read of an element of an array of instances, of a child of a child, and of a named expression.

> **Amendment.** (question 52, decided 2026-12-24 by delegation) §8.2.8: a bound param value that reads a value of the run is `E0321`, the code of row 8 of Appendix B.2.1; a const argument is `E0188`, the code of row 1.

> **Resolution.** §8.2.23 indexes generated arrays by iteration ordinal, not by the loop value:
> `for k in 2..5` makes elements 0 to 2. F.3 reads `bank.cells[3][5]` this way.

> **Resolution.** §8.2.7: a value of an array type holds every element of the type, and a gap has none to give, so a gapped
> array is used by its elements.

> **Resolution.** §8.2.23 and §8.1.15: a generation `for` is the one `for` of the language run at elaboration, and what a param
> may hold is one list, so neither has a form of its own to refuse.

> **Resolution.** §8.2.24 keeps every name visible in the whole body, as for other items, and moves
> the existence check to elaboration, where the condition's value is known.

**Dynamic semantics: `let`**

- **§8.2.25** A read of a `let` name evaluates its expression in the reader's context, with what
  that context reads (§15, "What each kind of code reads"). In `analog` the expression is
  differentiated (§11 rule 5). Read by another `let`, an operand or a result, it is evaluated
  wherever that one is read.

- **§8.2.26** A `let` over params and constants only is a constant. It is recomputed when a host
  `set` changes a param it reads (§9 rule 4).
- **§8.2.27** A `let` keeps no value between reads. Two reads in one context yield the same value,
  because the context fixes everything the expression can read.
- **§8.2.28** A value read through a `let` is a value of its type. An `analog` block that reads
  a discrete carrier through a `let` reads it like any expression (§3.3.6).

**Dynamic semantics: definitions**

- **§8.2.1** When an input changes, the drive is recomputed in the same microstep, before that
  microstep's reactions run (§15 step 3.2). Definitions and `resolve` functions are evaluated in
  dependency order, so a chain settles within one microstep.
- **§8.2.2** A change of the carrier's value fires its `changed()` in that microstep.
- **§8.2.29** A definition is first evaluated at `(0, 0)`, when initial values are committed and
  the structure settles (§16 step 2). A host `set` of a param it reads recomputes it (§9 rule 4).
- **§8.2.3** **Loops.** *Static:* a drive that depends on itself with no reaction and no `after`
  in between is a **loop**. Dependencies are tracked per drive: `s.others()` depends on the other
  drives of `s`, not on this module's own. Within the value of a one-driver carrier they are tracked per field, and per element
  whose index is known at elaboration: a definition that writes `st.m` and reads `st.n` depends on the definitions of `st.n` alone,
  and a read of the whole of `st`, a connection of `st` to a port among them, depends on all of them. A loop that passes through a one-driver carrier is an
  elaboration error. A loop among drives of resolved carriers only is legal. *Dynamic:* a legal
  loop, one strongly connected component of the drive dependency graph, settles by
  **relaxation**. In each microstep where an input of the loop changed:
  1. every drive of the loop starts each relaxation absent from what `resolve` receives (a
     relaxation is one run of the loop in one microstep); absence is not a value of the type;
  2. all drives of the loop are re-evaluated together, each from the values the previous pass left
     within this relaxation;
  3. passes repeat until no drive changes, at most as many passes as the loop has drives, plus one;
  4. if drives still move after that, the run stops with `E0511`, which names the loop's
     drives. A conflict between drives is a value (a resolved `Logic` reads X); a loop that does
     not settle is an instability, and an instability is an error.

  Starting from nothing at every relaxation, a loop cannot latch. Only the settled value is observable:
  `changed()` compares it with the value before the microstep.
- **§8.2.4** `y = expr after d;` is the commit `y <- expr after d` (§12.1), made each time the
  value of `expr` changes, the first time at `(0, 0)`. The commit is made when the structure
  settles (§15 step 3.2) in the microstep in which `expr` changed. Everything else is the commit's rule: delays are transport per
  statement (§12.1.4); `after 0` is the next microstep; where time does not advance, a positive
  delay never comes due (§16.1.3).
- **§8.2.30** The delay is evaluated when the commit is made. A later change of what the delay
  reads does not move a pending commit. A delay is an `f64`: it is always a value.
- **§8.2.31** Definitions run at instants only. Per analysis they follow the second table of
  §16.2: at the microsteps of `(0, ·)` and of each sweep point, at every instant of a transient, and
  never in a small-signal sweep.
- **§8.2.32** A carrier driven by a definition is constant during every solve, like any discrete
  carrier (§5.1). Its change, when `analog` reads it, is a jump (§15.2).

> **Resolution.** Relaxation step 1 defines "not driving" as absent from the array passed to
> `resolve`, which is nature-independent. Step 2 defines "together" as evaluation from the previous
> pass's values, so the outcome does not depend on an evaluation order.

> **Resolution.** §8.2.30 fixes when the delay is read. The source design says only that the delay
> may depend on the new value.

> **Amendment.** (question 4, decided 2026-12-24 by delegation) §8.2.3: the dependencies of drives through a struct are per field, and per element known at elaboration, so `st.m = st.n + 1; st.n = x;` is no loop and `st.m = st.n; st.n = st.m;` is `E0339`.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0330` | a name declared twice in one module (§8.2.11) | elaboration |
| §1.5 | an assignment to a body `let` (`E0183`, §8.2.12) | elaboration |
| `E0332` | a `let` reads itself outside §8.3.5 (§8.2.16) | elaboration |
| `E0333` | the name of an instance without a result used as a value (§8.2.14) | elaboration |
| §1.2 | the type of a signal declared in a generation `for` that reads the index of the loop (`E0188`, §8.2.23) | elaboration |
| §1.5 | a `let` of a placement whose pattern is not an identifier (`E0180`, §8.2.14) | elaboration |
| `E0335` | two definitions share a level (§8.2.20) | elaboration |
| `E0336` | a definition, its delay or an anonymous definition reads a stage later than `discrete` (§8.2.5), written there or reached through a function, a `let` or a result | elaboration |
| `E0337` | a definition's type differs from its target's (§8.2.19, §8.2.6) | elaboration |
| `E0338` | an initial value on levels driven by an undelayed definition: every element of an array, or the carrier (§8.2.21) | elaboration |
| `E0339` | a loop through a one-driver carrier (§8.2.3) | elaboration |
| `E0340` | a generation range or condition is not `const` (§8.2.7) | elaboration |
| `E0341` | a nesting of instances beyond the instance-depth limit of Appendix C.2 (§8.2.7) | elaboration |
| `E0342` | a reference to an item whose generation arm was not elaborated (§8.2.24), a gap of a generated array, a use of one with a gap as a whole, or an index outside one known at elaboration (§8.2.7) | elaboration |
| `E0343` | `inst.name` or a path `a.b[i].c` names an item that is not `pub` (§8.2.8); a path that names no item is `E0161` (§3.4) | elaboration |
| `E0460` | a read of `inst.analog.name` whose value the instance alone computes and which has a part that is no `f64` (§8.2.8) | elaboration |
| §3 rule 12 | a recursion whose body makes structure (places, contributes, declares) and whose depth is not `const` (`E0126`, §8.2.7) | elaboration |
| §5.2 | a definition target this module may not drive (§8.2.10): a second drive of a one-driver carrier (`E0220`), any other target (`E0222`); a carrier with both a definition and commits in one module (`E0221`) | elaboration |
| `E0511` | a loop of resolved drives that still moves after its bounded passes; the diagnostic names the loop's drives (§8.2.3) | run |

> **Resolution.** `E0331` is retired. It reported `let mut` in a module body, when `mut` marked the
> locals that could be assigned. `mut` is now a reserved word in every position (`E0903`, A.1), and
> an assignment to a body `let` is `E0183`.

**Examples**

```rust,complete
/// Clock buffer and two flip-flops: the buffer settles before either reaction runs.
module Shift2(in clk: Bit, in d: Bit, out q2: Bit = false) {
    signal clk2: Bit;
    signal q1: Bit = false;
    clk2 = clk;
}
digital for Shift2 {
    on clk.rise()  { q1 <- d; }
    on clk2.rise() { q2 <- q1; }      // reads the old q1: two stages, as in hardware
}

/// Shift register, LSB first: the register is the array, the byte a cast of it.
module UartShift(in clk: Bit, in rx: Bit, out byte: Bit<u8>) {
    signal sh: [Bit; 8] = [false; 8];
    byte = cast::<_, u8>(sh).unwrap();
}
digital for UartShift { on clk.rise() { sh[7] <- rx; for k in 0..7 { sh[k] <- sh[k + 1]; } } }

/// Bidirectional pass gate: a legal loop when two gates join the same nets (§22.3).
module Tran<W: Nature + Resolve<Driven>>(a: W, b: W, in en: Bit) {
    a = if en { b.others() } else { Driven::Z };
    b = if en { a.others() } else { Driven::Z };
}
```

`SrLatch` (E.2) shows the other side of §8.2.3: without `after`, `q = !(r | qn);` and
`qn = !(s | q);` form a loop through one-driver carriers, `E0339`.

### 8.3 Instances inside expressions

A module with a result can be placed inside an expression: such a module is an **operator**. It takes **operands**, parameters
of a value type, after its carrier ports (§8.1.4). Every operator that keeps a state of its own is written this way: integrators,
filters, a slew limiter, a transition.

An **instance** is one elaborated copy of a module, with its own signals, state and params. A
**placement** is a syntactic occurrence of the `instance` production: a module name, or a template
value (§8.4), called with connections.

**A placement is an instance**: `M(conns) { block }` creates one instance of `M` wherever it is written and elaborated (a body, an
`analog` block, a statement, the value of a `let`, a part of an expression), with its own path, signals, state and params, whether `M`
has a result or not and whether its placer has one or not. Only its connections and its param block enter it (§8.1.15), and
whatever an implementation fuses (Appendix C), the path and the branch currents of the instance are kept in the metadata, and the host is never answered `E0801` for them.
So `let l = Load(a);`, with `Load(p: Electrical) -> f64`, is read as `l` (its result), `l.r` (a param) and `i(l)`, and the resistor of
`module Placer(p: Electrical) -> f64 { let r1 = Resistor { r: 1k }(p, gnd); v(p) }`, placed as `let x = Placer(a);`, as `i(x.r1)` and
`x.r1.r`.

**An instance of an operator is named like any other**: bound by a `let` it has the `let`'s name, and the host reads its path, its
params and its branch currents, as it reads and sweeps `i(v1)` and `v1.dc` of an instance of a module with no result.
A **terminal** of an instance is a port element of a conservative nature: each element of a vector port and each such field
of a bundle port is one; a discrete port and a port of a signal-flow node are none. `i(v1)` of an instance of **two** terminals is
the current that enters its first terminal, in declaration order, from outside: the sum of the flows that leave that terminal
into every branch inside the instance, those of the instances it places included, charge currents and the currents of the
nodes a connection or a potential contribution of constant zero makes one with the terminal inside. What the placer connects
to the terminal does not change it: with a terminal tied to `gnd` it is still the current of the instance, and what the
instance leaks to `gnd` inside is counted only at the terminal it entered by. It is `E0801` when no branch says it: the
two terminals, or the first one and `gnd`, are one node inside the instance, or no branch reaches the first terminal.
Of an instance of any other number of terminals, `i(v1)` is the flow of the instance's one source branch, a potential,
switch or flow branch; a body with none, or with more than one, is `E0801`, naming each by its ends. The input of a transfer
analysis named `v1` is that one source branch whatever the number of terminals. For a module with a result, an instance whose
first terminal the placer connects to `gnd` or to the node of the second, and that has more than one branch there, is
`E0801`: its branches join the placer's body, where they are not told apart. `i(x.p, x.n)` is the flow
of the branch of `x` written from `p` to `n`, one of whose ends may be `gnd`; it is read wherever `i(x)` is, and is the input of
a transfer analysis written `x.p, x.n`, a branch between internal nodes among them. The ends are written in the direction the
branch is written; the other direction is `E0801`. The branches (the one-branch rule) are those the `analog` blocks of the instance's own module write: a branch of an instance they place (the state of an `idt` or of a waveform) is that instance's, read by its own path, and the branch that measures a `p.inflow()` ([§6](part_ii_carriers.md) rule 5) is none the source writes. When a branch the module writes has an end on a port of the module, only the branches that do are taken; a node a potential contribution of constant zero makes one with a port ([§11](part_iv_behavior.md) rule 3) is that port here, and `gnd` is no port. One rule gives the branch to both readers. A transfer analysis excites its input with a unit: a unit potential on a potential or switch branch, and for the one plain flow contribution (a current source, or a load, with no private flow unknown) a unit current leaving the branch's `plus` node and entering its `minus` node, the orientation of the contribution `i(plus, minus) +> x`. The gain of a transfer from a current input is in volts per ampere and its input resistance is the voltage the unit current develops across the branch, `V(minus) - V(plus)`, as SPICE `.tf` reports for a current source. The unit is applied at the two nodes and not through the instance, so the multiplicity of the input (§8.5.6) scales neither: the gain is per ampere that enters the circuit.

The params of an instance of a module with a result are fixed when the design is elaborated: a `set` or a sweep of one is `E0803`, and the
host gives it a new value through the param of the placer its block reads.

**Static semantics**

- **§8.3.1** An operand is a connection. **The instance reads the placer's expression**, elaborated in the placer: a name in it is
  the placer's name, read as a closure over the body would read it (P2.2), and its stage is its content stage (P2.6), the stage
  the position gives it (Appendix B.2.1, row 20). The expression is read where the instance reads it and differentiated as
  written. A flow probe is a legal operand (`idt(l * i(p, n))`), and `ac` linearizes the operator in the sensed flow. A param an
  operand reads stays settable, and a placement inside an operand is an instance of the placer.
- **§8.3.2** **The result is a `let` read by the caller**, a named value: the placer may read
  it any number of times and every read is the same value. It is the last expression of the body.
  It **MAY** have any value type, `Event` included. It sees every name of the body.
- **§8.3.3** **Every placement is one instance**, per elaborated copy of the enclosing module and
  per unrolled iteration. A body **MAY** name one, `let acc = idt(v(a));`; then `acc` reads its
  result in every block, and every read is the same instance. A placement not bound by a `let` is **anonymous**: its path component
  is `<module>#[<k>]`, spelled and numbered as [§21](part_vi_io.md#21-metadata) rule 3 says. The host reads it under that path; a
  model that wants to name it binds it by a `let`. Two placements with equal arguments are two instances.
- **§8.3.4** **Where.** A placement is a call of a module and is checked where it is written, by
  Appendix B.2.1: the row of a position says whether it places and the code when it does not.

  | Position (Appendix B.2.1 row) | Placement | Notes |
  | --- | --- | --- |
  | a body `let` (20) | yes | placed once, by the `let` |
  | a definition, an anonymous definition (12) | yes | the result admits at most `discrete` (`E0336`; §8.2.5) |
  | a connection or operand of another placement (13, 20) | yes | an `in` port argument is an anonymous definition |
  | an `analog` block (23) | yes |  |
  | an arm of a conditional `if` or `match`, in a body `let`, an operand or an `analog` block (20, 23) | yes | placed once whatever the condition, which chooses only the value read and is not structural (§8.1.2): `if fitted { idt(x) } else { laplace_nd(x, n, d) }` places both, each runs in every solve and its state moves at every step, whether `fitted` reads a param or a probe. One arm alone is placed by a generation `if` over a structural param at the statement level of the body (row 3, §8.2.7, §8.2.24) |
  | the event of an `on` (20) | yes | one instance per reaction |
  | a `fn`, a method, a closure (24); a reaction body (22) | no | `E0350`, the code of every placement there, an event source (`at`) included; a function places no instance (§3 rule 4) |
  | a loop whose trip count is not `const` and whose body places (18) | no | loops over params and constants are unrolled, one instance each; any other loop is `E0416` (§11 rule 12; `E0351` stays retired) |
  | a const context (1); a bound param value (8) | no | `E0352`; a result is not fixed during a solve |

  A param block applies to a placement as to any instance:
  `zi_nd(v(inp), 1u) { num: [0.5, 0.5], den: [] }`. An `at` in an `analog` block is a
  placement like any other; a `cross` there is a call of a function over a carrier and places nothing. A condition that selects which template is placed is `const`.
- **§8.3.5** **Feedback.** A result has a **direct dependence** on an operand when its
  expression reads that input other than through a carrier of the module. A result that reads only
  the module's own carriers goes through unknowns of the module, so an instance **MAY** read its own
  result in its arguments: `let y = idt(f(y));` is the differential equation `y' = f(y)`. A `let` whose value holds the instance and
  more, `let y = 2.0 * idt(f(y));`, reads itself as an `f64`, and a value of another type is `E0180`. A cycle of
  named expressions, operands and results in which every result has a direct dependence on the
  input it is entered by closes a loop with no unknown in it (`E0353`). The result of
  `last_accepted(q)` has the stage `solve` and has **no direct dependence on `q`**, so
  `charge(q) +> step(last_accepted(q), ..);` is legal feedback.
- **§8.3.6** **The core is modules and functions.** `noise` and `at` are intrinsic modules of `std::core` (§14), found by the
  identity of their declaration (P1.7); they follow §8.3.1 to §8.3.5 and no others, and the result of each has a direct dependence
  on its operands. The functions over a carrier (§14
  rule 3a) place nothing, and the result of each but `last_accepted` has a direct dependence on the potential of its carrier,
  as a probe's has. `last_accepted`'s has the stage `solve` and none (§14.15).
- **§8.3.7** Arguments follow the one rule of §3.2: connections and operands are positional, in port-list
  order, and trailing optional operands (those whose type implements `Omittable`) **MAY** be left out or passed by name; a
  value that does not unify and has a `Lift` is lifted.
- **§8.3.8** A name in an argument expression resolves in the caller's scope. The environment it
  reads (§14.4) is the caller's: `temperature()` in an argument is the caller's temperature.
- **§8.3.9** An operand **MAY** be read in the callee's body `let`s, result, `analog` blocks,
  event expressions and reaction bodies. Each read is checked as if the caller's expression were
  written there: an argument of a stage later than `discrete` read by a definition of the callee is
  `E0336` at the call (§8.2.5).
- **§8.3.10** A result is read where its expression could be written: a continuous result where
  probes are allowed (§3), an `Event` result in event positions (§13). A continuous result read where a row of Appendix B.2.1
  refuses a probe (a const initializer, a param default, a `where`) is that row's one fault, said at
  the position by its code (`E0188`, `E0321`, `E0318`, `E0304`), not `E0354` again; `E0354` is the `Event` result outside an
  event position.
- **§8.3.11** A `{` after the head of `on`, `if`, `match`, `while` or `for` opens the
  block. A placement with a param block is parenthesized there.

> **Resolution.** §8.3.5 states the feedback rule over cycles of any length, with "direct
> dependence" as the test. The source design states it for one instance reading its own result.

> **Resolution.** §8.3.6 classifies every core module's result as directly dependent on its inputs.
> `let y = noise(f(y));` is therefore an error, and a derivative that reads itself is an equation written
> on a node, as `idt` does (G.56).

> **Resolution.** §8.3.8 separates where a name resolves (the caller) from when the expression is
> evaluated (where the instance reads it, §8.3.12).

**Dynamic semantics**

- **§8.3.12** **Evaluation of a result.** The result of an instance is a named value: a read of a placement, or of a name
  bound to one, gives the value of the callee's result expression, with each operand it reads evaluated where the instance reads
  it, in the caller's scope. Every read in one context is the same value (§8.2.25), and no microstep or iteration separates the two
  sides. Whether an implementation evaluates the result in the placer, copies it or fuses the two is a choice of its plan
  (Appendix C), not a fact of the language.
- **§8.3.13** **Evaluation of an operand elsewhere.** A read of an operand in the callee's
  `analog` block evaluates the caller's expression at the current iterate and differentiates it
  (§11 rule 5). A read in a reaction of the callee evaluates it at the reaction's instant. A read in a
  located event is evaluated by the solver. An operator that keeps the past of an operand, by an `idt` of it or by a signal of its
  own that carries it, keeps that history in its instance, under its path, one per instance.
- **§8.3.14** **An instance exists whatever run-time control flow surrounds its placement.** Its blocks run and its state
  advances as for any instance; the surrounding control flow decides only whether the result is used at that evaluation. A
  placement in an arm that P3.7 prunes (an `if` or a `match` whose condition is `const` and whose other arm is taken) makes
  no instance and its items do not exist; an `if` over a run-time value does not prune, and every arm exists. The names the
  pattern of the taken arm binds hold the parts of the constant they matched, in the values and the placements of the arm.
- **§8.3.15** Instance state advances only on accepted steps (§17.2). A rejected step leaves it
  unchanged.
- **§8.3.16** In `analog`, a result that reads the callee's nodes is a probe of the callee's
  unknowns. The caller's contribution gets Jacobian entries for those unknowns. The callee's rows
  get entries for whatever the operands probe in the caller.
- **§8.3.17** Per analysis, an instance in an expression is its module: its `analog` blocks follow
  the first table of §16.2, its definitions and reactions the second. The core modules are specified
  one by one in §14.
- **§8.3.18** An operand or result is a value of its type (§3.3.1). An `analog` read
  through either is an ordinary read (§3.3.6).

`idt`, the stdlib integrator, is the worked case: its text and its behavior in every solve are
§22.2.8.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0350` | a placement in a `fn`, a method, a closure or a reaction body, an event source (`at`) included (§8.3.4) | elaboration |
| `E0352` | a placement in a const context or a bound param value (§8.3.4) | elaboration |
| §1.4.7 | a condition that selects which template is placed, or which node a placement connects, chosen by a value later than `const` (`E0133`, §8.3.4, P2.4) | elaboration |
| `E0353` | a feedback cycle with no unknown in it (§8.3.5), or a contribution that reads the flow of the branch it contributes to when the branch has no potential contribution (§11 rule 1), or a `ddx` through a signal whose value is made from a flow the statement of the `ddx` contributes to (§14.2.3) | elaboration |
| `E0354` | an `Event` result read outside an event position (§8.3.10); a continuous result read where probes are refused is the code of that position's row | elaboration |
| §3.2 | a missing non-optional argument (`E0141`); a named argument that is not a trailing `Option` (`E0140`) | elaboration |
| §15.2 | an equilibrium solve that leaves an `idt` without `ic` undetermined (`E0503`) | run |
| §11 | a placement in a loop whose trip count is not a constant (§8.3.4, §11 rule 12: `E0416`) | elaboration |

> **Resolution.** `E0351` is retired. It reported a placement in a loop whose trip count is not a
> constant. §11 rule 12 states one rule for a loop that holds a contribution, a placement or a site, and
> a site is a placement (§8.3.6), so the rule has one code: `E0416`.

**Examples**

```rust
analog for Pi { v(outp) +> k1 * v(inp) + k2 * idt(v(inp), 0.0); }     // one instance of idt
```

In `Pi`, the placement makes one `idt` instance with `x` naming `v(inp)` of `Pi`. At each iterate
the instance's row reads `v(inp)` and gets its derivative. The result is the instance's unknown
`potential(y)`, so the contribution to `v(outp)` has the entry `k2` in that column.

```rust,complete
fn windup(u: f64, lo: f64, hi: f64) -> f64 { u.clamp(lo, hi) - u }

/// PI with output limits and back-calculation anti-windup: the integral reads its own result.
module PiAw(e: VSignal, y: VSignal) {
    kp: f64 = 0.5; ki: f64 = 2k; kt: f64 = 10k;
    lo: f64 = 0.0; hi: f64 = 1.0 where hi > lo;
    let xi = idt(ki * v(e) + kt * windup(kp * v(e) + xi, lo, hi));
}
analog for PiAw { v(y) +> (kp * v(e) + xi).clamp(lo, hi); }
```

`xi` reads itself through `idt`, whose result reads only its own node: legal by §8.3.5.

### 8.4 Templates and swappable modules

**A template is a module with some params bound.** `X { p: v, .. }` binds params of `X`, where `X` is a module, an alias or a
template value, and it may be applied again. Its type is the module's name. Calling it with connections places an instance, and
`X(conns) { block }` means `X { block }(conns)`: this is the definition of the form, and a tool that reads the source keeps each as
written.

**Static semantics**

- **§8.4.1** A template is an elaboration value (P2.1) whose leaves are the template expressions of the source; it goes
  wherever a value of its type goes (P2.7) and has no `Repr`, so it is never carried (§1). A module's bare name used as a
  value is the template `Cell {}`.
- **§8.4.2** A template binds params under §8.1.18. Every required param **MUST** be bound in it.
  Params it leaves out take their defaults.
- **§8.4.3** A template of a generic module names its arguments, `Name::<G> { … }`, or lets them be
  inferred. Its type is `Name<G>`.
- **§8.4.4** A placement whose head is a template value, an alias or a module takes connections and a param block:
  `cell(connections) { params }` is `cell { params }(connections)`. A template value is not closed to further binding: applying it
  again binds more params, a later binding replacing an earlier one.
- **§8.4.5** The bound `C: Fn(P)` holds for every module whose port list has the types `P`, in
  order; the bound writes no direction, and each placement is judged against the directions of the module bound
  (§8.1.11) *(question 71, decided 2026-12-24 by delegation)*. Port names do not matter. A value of type `C` is a template of such a
  module. A bound may combine a trait and `Fn(P)`, `N: Mosfet + Fn(Electrical, Electrical)`:
  only a module that declares `impl Mosfet for` it fits (`E0187` otherwise). An input that is a
  bundle carries its view (§7 rules 3 to 5): `Fn(Pipe)` asks for a module that has the bundle as a
  producer, `Fn(flip Pipe)` as a consumer, and the body that places the template drives and reads
  the fields by that view. A module whose port takes the bundle in another view (`flip`, `in`) is
  `E0360` naming the port.
- **§8.4.6** A template-valued expression is evaluated at elaboration. The template at the head of a placement is `const` (T1
  row 4, `E0362`): its selector **MUST** be `const`, which leaves one leaf. A template that is a bound param value has
  content stage at most `param` (T1 row 8): every param it reads is structural (§8.1.2) where it chooses the head, and a
  param of template type is.
- **§8.4.7** Binning is a function returning a template. The function is ordinary: it places
  nothing (§3). The caller places the result.
- **§8.4.8** `inst.name` on an instance placed through a template-typed param is resolved at
  elaboration against the concrete module.

> **Amendment.** §8.4.1: a module's bare name used as a value, `let t = Cell;`, the head `(Cell)(x)`,
> a param value `cell: Cell = Cell` or a function's result, is the template `Cell {}`: every param
> at its default, as a function's name used as a value is the function (§1.2.10). A required param
> it leaves unbound is `E0319`, as for `Cell {}` (§8.4.2). `let t = Cell; t(x)` and `(Cell)(x)`
> place the instance `Cell(x)` places (generics phase D, finding 35).
> **Approved**: 2026-11-24 - user: "ACeito os dois"

> **Resolution.** §8.4.2 and §8.4.4: every required param is bound where a template is written, so a template can always be placed;
> what a later block binds replaces a value and never supplies a missing one. `E0361` is retired: it refused that block (G.53).

> **Resolution.** §8.4.5 is read literally: a module with a result also satisfies `Fn(P)`. The bound
> says nothing about a result, so a placement through `C` is not read as a value.

> **Resolution.** §8.4.8: elaboration is fully concrete, so `bank.cells[3][5].sn` (F.3) is checked
> against the module actually bound. An item that is not `pub` is `E0343`, one the module lacks `E0161`.

> **Resolution.** §8.4.8 in a body checked once (§3 rule 9): an item read through a template param
> that is not a node takes the type its context wants, as an open literal does (§1.4.4), and
> elaboration checks the concrete item has it (`E0180`, an error of the instantiation). A read no
> context gives a type is `E0181`: a method's receiver, the operand of `as` (which types its result,
> never its operand, §1.4.5), a `let` with no type that nothing reads (generics phase D fix rounds 2
> and 3, 2026-11-24). **Approved**: 2026-11-24 - user: "Nó escolhido na elaboração é permitido senão perdemos a liberdade de mudar o hardware na elaboração o que deveria ser fácil. Restante ok"

**Dynamic semantics**

- **§8.4.9** A template has no run-time existence. An instance placed from one is identical to an
  instance placed with `Name(connections) { params }`.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0360` | a module that does not satisfy the bound `Fn(P)` (§8.4.5) | elaboration |
| `E0362` | a template-valued expression that is not a const expression (§8.4.6) | elaboration |
| §8.1 | a template that leaves a required param unbound (§8.4.2; `E0319`) | elaboration |

**Examples**

```rust
/// One-transistor one-capacitor DRAM cell; Cell is the bundle of §7.
module Dram1T1C(c: Cell) {
    cs: f64 = 30f;
    ron: f64 = 5k;
    rleak: f64 = 1T;
    pub signal sn: Electrical = 0.0;     // storage node
}

module MemoryBank<C: Fn(Cell), const ROWS: u32, const COLS: u32>(in wl: [Bit; ROWS], bl: [Electrical; COLS]) {
    cell: C;
    for r in 0..ROWS { for c in 0..COLS { pub let cells = cell(Cell { wl: wl[r], bl: bl[c] }); } }
}
```

The analog behavior of `Dram1T1C` is the block of [Appendix F](appendix_f_gallery_mixed.md) F.3.

```rust,fragment
let bank = MemoryBank::<_, 64, 32>(wl, bl) { cell: Dram1T1C { cs: 30f } };   // in a parent's body
```

```rust
/// Binning: the function picks the params, the caller places the result.
pub fn nch(l: f64, w: f64) -> Bsim4 {
    let vth0 = if l < 0.18u { 0.42 } else if l < 1u { 0.45 } else { 0.47 };
    Bsim4 { l: l, w: w, vth0: vth0 }
}
```

```rust,fragment
let m1 = nch(0.13u, 2u)(d, g, s, b);                                       // likewise
```

```rust,complete
/// A device takes an expression as a closure param, and calls it with the probes of its own ports.
pub module Scaled<F: Fn(Electrical, Electrical) -> f64>(p: Electrical, n: Electrical, control: Electrical) {
    law: F;
}
analog<F> for Scaled<F> { i(p, n) +> law(control, gnd); }
```

```rust,fragment
let s = Scaled(a, b, c) { law: |x, y| 2.0 * v(x, y) };   // in a parent's body
```

A port list names carriers only (§8.1.4), so an expression enters a device as a param of closure type. The device calls
it in its `analog` block with its own ports. The closure's parameters are carriers, and a probe of a parameter is not
content ([§3](part_i_values.md#3-functions) rule 7), so the closure is a legal param value whose content stage is
`param`; the call is `continuous`. A closure that probes a node it captured or reads `now()` is `E0321`, and one that reads
`temperature()` is `E0323`; the device passes such values as arguments. A closure body places nothing (`E0350`).

```rust
/// A module with a result is a template that satisfies `Fn` by its port list (§8.4.5): the device's call places it.
pub module integral(nets: [Electrical; 1], _environment: BehavioralEnvironment) -> f64 {
    gain: f64 = 1k;
    gain * idt(v(nets[0]))
}
```

```rust,fragment
let b3 = BehavioralVoltageSource(y, gnd, [a]) { value: integral { gain: 2k } };   // in a parent's body
```

A closure places nothing (`E0350`). What keeps a state of its own (an `idt`, a signal, an event) is a module, and a module
with a result implements `Fn` by its port list (§8.4.5). A param of type `F: Fn(..) -> R` accepts either, and the device's
call of it is a placement, so an `idt` in the placed module integrates as it does placed by hand. A thing with state and
events, such as a waveform, is a template param likewise (§22.13 rule 15).

### 8.5 Run settings and extern modules

An instance has no implicit params: `m` and `dtemp` are ordinary names. The run sets a temperature and a
multiplicity, and a model reads them. A module that implements `InstanceMultiplicity` is scaled by the simulator. An
**extern module** is implemented outside the language.

**Static semantics: run settings**

- **§8.5.1** An instance has no implicit params. A model **MAY** declare a param, a port, a signal or a `let` named
  `m` or `dtemp` like any other name, and a placement that binds a param the module does not declare is `E0320`.
- **§8.5.2** `temperature() -> Option<f64>` is `Some(t)`, in kelvin, when the run sets its temperature (`temp`) and
  `None` otherwise. `multiplicity() -> Option<f64>` is a function of the standard library (§22.2.2),
  `simparam("multiplicity")`: `Some(m)` when the run sets the session parameter `multiplicity` and `None`
  otherwise. Neither is per instance: one value serves every instance of the run.
- **§8.5.3** A module that implements `InstanceMultiplicity` ([§22.8](part_vii_stdlib.md#228-core-primitives)) stands
  for `count` copies of itself side by side, with matching nodes joined; the simulator applies it (§8.5.6), and the model
  does not. A module that does not implement it is not scaled: nothing scales or offsets it, and the model decides
  whether to use `temperature()` as its temperature all along, as an initial temperature, or to ignore it. The
  recommended fallbacks are `temperature().unwrap_or(AMBIENT_TEMPERATURE)` and
  `multiplicity().unwrap_or(DEFAULT_MULTIPLICITY)` (the constants of `std::constants`, §22). The temperature has no
  trait: `temperature()` is the run's in every instance (§8.5.2).
- **§8.5.4** The run sets the temperature and the `multiplicity` session parameter before it starts, and they hold
  for the whole run. Neither has a placement or a `set` spelling. The multiplicity is a `simparam` entry
  (`simparam = { multiplicity = 4.0 }`, `--simparam multiplicity=4.0`, §23), not a key of its own.
- **§8.5.5** A model that wants its own multiplicity declares an ordinary param, `m: Option<f64>`, and combines it
  in a body `let`: `let count = m.or(multiplicity()).unwrap_or(DEFAULT_MULTIPLICITY);`. A model that implements the
  trait says so beside the `let`: `impl InstanceMultiplicity for Bjt { fn count(self) -> f64 { parallel_count(self.m) } }`
  (§22.13 rule 11). A param default is a const
  context (§8.1.16): `multiplicity()` there is `E0323`, an `analysis`-stage read where the position admits `const`
  (Appendix B.2.1, row 7).
- **§8.5.6** **Applied by the simulator.** The effective multiplicity `M` of an instance is the product of `count`
  over itself and every ancestor that implements the trait. It is an `analysis`-stage value, and a param it reads stays
  settable. The instance then behaves as `M` copies with matching nodes joined:

  | On | The simulator |
  | --- | --- |
  | a flow contribution `i(a, b) +> x` of the instance or of anything under it | contributes `M · x` |
  | a charge | does nothing of its own: `ddt(q)` in a flow contribution is scaled with the contribution |
  | a `noise(psd, …)` | takes the density `psd / M` where it is read. A flow contribution, scaled by `M`, then has the density `M · psd` (uncorrelated copies add in power), and a potential contribution, which is not scaled, has `psd / M` (the mean of `M` uncorrelated copies) |
  | a potential contribution `v(a, b) +> x` | leaves it: the branch's flow unknown is the total |
  | a flow probe of the instance's own potential branch | reads the flow of one copy, the unknown over `M` |
  | `p.inflow()` at a port of the instance | reads the flow into one copy, the total over `M` |
  | a named `let` | is per copy, as written |
  | what the host reads at a port (`i(d1)`) | is the total |

  `count` that is not finite or not positive in a run fails the analysis with `E0105`, naming the instance. A `count` that
  reads the solution or emits is `E0321`: the number of copies is constant during an analysis.

> **Resolution.** User decision of 2026-11-23 (generics phase D): `m` and `dtemp` as implicit params, their
> effective products and sums and the automatic scaling are withdrawn (G.54 is superseded). The run's
> settings are read by the model, and the model alone decides what they mean. A4 (2026-12-11) brings the scaling back
> as a trait a module implements; the implicit params stay withdrawn.

**Static semantics: extern modules**

- **§8.5.7** An extern module is written `#[link(…)] extern "abi" module Name(ports) { params }`.
  Its body lists params only: no signal, `let`, definition, generation or result. It has no operands: a value
  type in its port list is `E0324` (§8.1.4). It has no behavior blocks.
- **§8.5.8** The ABI string is `"osdi"`, `"cosim"` or, in the crate `std` only, `"intrinsic"`
  (§8.5.17). The set is closed. `"osdi"` is OSDI
  version 0.4: that document is normative for the descriptor and the calls of the ABI. The C
  interface of an extern module is the **device ABI**, whose exported symbol is
  `piperine_abi_1`. `"cosim"` is a module whose reaction is irreversible (it is never rolled
  back, §8.5 contract table). `"osdi"` names an adapter over the same ABI.
- **§8.5.9** `#[link("file", model = "name")]` is required. It names the foreign artifact and, when
  the artifact holds several, the model in it. `model` is the only key. A relative path is relative
  to the source file. With no `model`, the artifact **MUST** hold one model; one that holds several is
  `E0372`, naming them, and so is a `model` the artifact does not hold. A module carries one `#[link]`: a second one is `E0372`, naming both files, and so is a file
  written as the empty string.
- **§8.5.10** Ports and params are checked against the foreign descriptor at elaboration: every
  listed param **MUST** exist there with a compatible type, and the ports **MUST** match its
  terminals in number and order. A descriptor param the body does not list keeps its foreign
  default and is no param of the design: §21 lists the params of the body, so a host path to it
  names no param (`E0801`) and the host reaches it only by listing it in the body. A host `set` that would change the structure
  of an extern module is refused like a structural param (`E0803`, §23.1 rule 7); in a `Dc`
  sweep that point re-elaborates the instance. For `"cosim"`, the ports match by position: the descriptor's
  port has the port's layout (field names aside), element count and initial value, where both give one; an
  `out` port is the target of a commit of some reaction of the descriptor, and an `in` port of none; a listed
  param has a descriptor param of its name and layout. A listed param's default is passed to the descriptor
  as its value. The first difference is `E0373`.
- **§8.5.11** Port kinds follow the ABI:

  | ABI | Ports |
  | --- | --- |
  | `"osdi"` | nodes only |
  | `"cosim"` | carriers of one-driver discrete natures only, each `in` or `out`, arrays of them, and bundles of them |

  A `"cosim"` port may be a bundle (§7) whose every leaf is a carrier of a one-driver discrete nature, or an array of
  them, with a direction. The bundle stands for its leaves in field order, the leaves of a nested bundle in its place
  (§7 rule 14), and each leaf has the direction the port's view gives it (§7 rules 3 to 5): the module's view is the
  producer's unless the port is written `in` or `flip`. A port outside this rule (a node, a carrier of a resolved or
  signal-flow nature, an array of arrays, or a bundle with one such leaf) is `E0374` at the port. A carrier with no
  direction is refused as in every module: an undirected port is `E0310` (§8.1.5) and an undirected bundle field
  `E0261` (§7 rule 2).

- **§8.5.12** An extern module is a module in every other respect: it is placed, templated
  (§8.4), bound by `Fn(P)`, and, when the run sets a temperature or a multiplicity, given those values as the descriptor's `temperature` and `m`; the descriptor keeps its own defaults otherwise.

> **Resolution.** §8.5.9 resolves a relative path against the source file, as `include_str` does
> (§20). §8.5.10 lets the body list a subset of the descriptor's params.

**Dynamic semantics: extern modules**

| ABI | Contract |
| --- | --- |
| `"osdi"` | The model is an analog block the language did not write, reached through an adapter over the device ABI (§8.5.8). It is loaded at every Newton iteration. Its limiting vetoes convergence (§18). Its state advances on accepted steps. Its params, operating-point variables, noise sources and internal nodes appear in the metadata (§21) under the descriptor's names. The run's temperature and multiplicity are passed as the descriptor's temperature and multiplicity when the run sets them; the descriptor keeps its own defaults otherwise. |
| `"cosim"` | Every reaction of the descriptor carries `IRREVERSIBLE` (ABI §8.5); one that does not is `E0373`. The foreign simulator is one module in the microstep loop (§15). At a microstep where an input changed, or at a time it asked for, it is given the inputs and returns commits and the next time it wants to run. The commits apply at the next microstep. The requested time is a scheduled time (§17.2). It never probes. It is never advanced into a step that can be rejected, so it needs no rollback. It is reached through the device ABI (§8.5.8). |

- **§8.5.13** An `"osdi"` instance follows the first table of §16.2 as an `analog` block does: it
  is evaluated in every kind of solve and linearized in a small-signal sweep.
- **§8.5.14** A `"cosim"` instance follows the second table of §16.2 as reactions do. Where time
  does not advance, a time it asks for never comes due (§16.1.3).
- **§8.5.15** A foreign model with analog pins sits behind `A2D` and `D2A` (§22.4).
- **§8.5.16** A `"cosim"` step receives the bytes of the types its input ports declare and
  commits the bytes of the types its `out` ports declare, as an `extern` function does (§3
  rule 15). A port that may be absent is an `Option`; one that may be X or Z is a `Logic`.

- **§8.5.17** An `extern "intrinsic"` module is a **core module** (§14): its body is the
  simulator's. It is declared in the crate `std` only (`E0125`, §3 rule 10), written
  `extern "intrinsic" module name(operands) -> T {}`: its ports are operands, its
  `-> T` the type of its result, and its body is empty (`E0370`). It has no `#[link]`, and
  §8.5.7 and §8.5.9 to §8.5.11 do not apply to it. A port whose type is a type parameter bounded
  by `Fn(P) -> R` takes a function or a closure (§3.8.6). A placement of one
  follows §14 rule 3: where it may stand is the class of the namespace that declares it (§22.8).

> **Resolution.** §8.5.16 is stated here. The C interface of `"cosim"` (the step function, its
> descriptor, how it returns the next time it wants to run) is the device ABI of §8.5.8 (G.65).

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0370` | an extern module with a body item that is not a param, or with a result (§8.5.7); an `extern "intrinsic"` module whose body is not empty (§8.5.17) | elaboration |
| `E0371` | an ABI string other than `"osdi"` or `"cosim"` | elaboration |
| `E0372` | `#[link]` missing or repeated, or its file or model cannot be loaded | elaboration; a file or model that cannot be loaded, when the host opens the design, at the extern module |
| `E0373` | ports or params that do not match the foreign descriptor (§8.5.10), or a reaction that is not `IRREVERSIBLE` | elaboration (when the host opens the design, at the extern module) |
| `E0374` | a port kind the ABI does not allow (§8.5.11) | elaboration |
| §10 | a behavior block for an extern module (`E0402`) | elaboration |

**Examples**

```rust
#[link("bsim4.osdi", model = "bsim4")]
extern "osdi" module Bsim4(d: Electrical, g: Electrical, s: Electrical, b: Electrical) {
    l: f64 = 1u;
    w: f64 = 1u;
    vth0: f64 = 0.4;
}
```

```rust,complete
/// Each `out` port has its initial value, as any carrier has (§3.3.4).
#[link("libuart_rx.so")]
extern "cosim" module UartRxRtl(in clk: Bit, in rx: Bit, out byte: Bit<u8> = 0, out dv: Bit = false) {}
```

### 8.6 Aliases

An **alias** is a **named template that is an item of its own**: it has its own generic list, takes `impl` and attributes as a module
does, and stands wherever a module name may. Its **target** is the path on its right: a module or another alias. It stores only its
own bindings, as written; the chain to its module is derived and never stored. The params that every placement of a model would write
again are written once, in the alias; a placement through it binds what is left and may replace what the alias bound.

**Syntax**

```
alias_decl     ::= attrs 'pub'? 'alias' IDENT generics? '=' path generic_args? ( '{' ( IDENT ( ':' expr )? ',' )* '}' )? ';'
```

`alias` is a contextual keyword (A.1). The block is the one of a template (§8.4): `name: value`,
or `name` alone for `name: name`. Without a block, `alias N = M;` binds nothing.

**Static semantics**

- **§8.6.1** An alias is an item at namespace scope, a file or an inline `mod` (§3.4), beside
  `module`. Like a module's name (§3.4.5), its name is in both tables of its namespace, and it
  **MUST** be unique there (§3.4.7). An alias is checked where it is declared, under its own generics, whether or not a placement
  uses it. It **MUST NOT** appear in a module body, a block or a
  function (`E0383`).
- **§8.6.2** The target **MUST** be a module with a body (declared with `module`), an `extern` module that is not
  `extern "intrinsic"`, or another alias. A core primitive or another intrinsic module (`alias A = ddt {};`), a function, a type or a
  nature is not a target (`E0380`). An `impl` or an attribute written on an alias is accepted as on a module (§3.1.4).
- **§8.6.3** Each name of the block **MUST** be a param of the target module and **MUST NOT**
  repeat in the block (`E0320`, as in a placement). A name of the block written alone stands for `name: name`.
- **§8.6.4** Each value is a bound param value (Appendix B.2.1 row 8) over constants (§3.9) and the alias's own const
  generics (§3.8), of the param's type under the one argument rule (§3.2): a `T` given for a `T?` is lifted and `None` binds an
  optional param to absent. A namespace has no params, so a bound value never reads one (`E0321`).
- **§8.6.5** The **bindings of an alias** are the ones it wrote, as written: its own block. The **bindings it contributes to a
  placement** are those of its target when the target is an alias, with each name of its own block added or replaced, a derived walk.
  The **module of an alias** is its target, or the module of its target when the target is an alias. Generic arguments written on an
  alias or a module with no generic list, or that do not match its list, are `E0187`. An alias **MUST NOT** depend on itself,
  directly or through other aliases (`E0381`).
- **§8.6.6** A placement whose head is an alias takes connections and a param block, as a
  placement whose head is a module does: `Alias(ports) { params }` is `Alias { params }(ports)`. The instance's params are
  bound in this order, a later binding replacing an earlier one: the module's defaults, the
  bindings the alias contributes, the placement's block. The block's names and values follow §8.1.18 and §8.1.19: the values may
  read the parent's params.
- **§8.6.7** A param with no default and a type other than `Option` that is still unbound after
  §8.6.6 is `E0319`, naming the param, the module and the alias.
- **§8.6.8** Every `where` of the module is checked for each instance with its final values
  (§8.1.1, `E0317`). An implementation **MAY** also report, at the alias, a `where` that the
  alias's own bindings make false whatever a placement adds.
- **§8.6.9** `Alias { params }` is a template expression (§8.4): a value of the type of the
  alias's module, bound by §8.6.5 and §8.6.6, which **MUST** be complete (§8.4.2). The bare name
  `Alias` is `Alias {}`. An alias goes wherever a module name may go: a template-typed
  param, a function's result, an argument for a bound `C: Fn(P)`, and the head of an `impl` (§8.6.11).
- **§8.6.10** A placement whose head is a template value takes a param block too (§8.4.4): the block binds params further, and the
  result is the placement `X { block }(conns)`. The difference that remains is this: an alias is a name that is known where it is
  written, and a value may have come from anywhere.
- **§8.6.11** An alias is an item, not a type. In a type position other than the head of an `impl` the module's name is written; an
  alias there is `E0382`. `impl Tr for Alias { .. }` and `impl Alias { .. }` are accepted and are an `impl` for the type the alias
  names: its module, with the generic arguments the alias fixes. After `alias F8 = Fifo::<u8>;`, `impl Tr for F8 { .. }` is
  `impl Tr for Fifo<u8> { .. }`: it holds for every instance of `Fifo<u8>`, placed through `F8` or not, and overlaps an `impl` written
  on that type (`E0187`).
- **§8.6.12** An alias **MAY** have generic parameters, which it passes to its target:
  `alias Fifo8<T: Repr> = AsyncFifo::<T, 3> { almost_full: 6 };`, placed as `Fifo8::<u8>(…)`.
  Their bounds are checked as a module's are (§3.8).
- **§8.6.13** `pub`, `use`, `pub use` and paths treat an alias as any item (§3.4, §3.5). `///` on
  an alias is metadata (§21).
- **§8.6.14** An instance placed through an alias is an instance of the alias's module in every
  respect: `inst.name` (§8.2), traits, `Fn(P)` (§8.4.5) and structural params (§8.1.2: a param is
  structural by what reads it, never by who bound it). Its metadata lists where each param's
  value comes from (§21 rule 11).

> **Resolution.** §8.6.1 puts an alias in both tables, as a module is: it is a callable and a
> template (§8.6.6, §8.6.9) and is reached through the type table by `use` and paths, so a module
> and an alias of one name collide. §8.6.11 keeps it out of type positions all the same.

> **Resolution.** §8.6.10 follows §8.4.4: one rule says what a block after the connections means, whatever the head (G.53, G.73).

**Dynamic semantics**

- **§8.6.15** An alias has no run-time existence. An instance placed through one is identical to
  the instance `Module(ports) { every final binding }` places.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| `E0380` | the target of an alias is not a module with a body, an `extern` module that is not intrinsic, or an alias (§8.6.2) | elaboration |
| `E0381` | an alias that depends on itself, directly or through other aliases (§8.6.5) | elaboration |
| `E0382` | an alias in a type position other than the head of an `impl` (§8.6.11) | elaboration |
| `E0383` | an alias declared in a module body, a block or a function (§8.6.1) | parse |
| §8.1 | a block that names no param of the module, or names one twice (`E0320`); a bound value that is not a const expression over constants and const generics (`E0321`); a required param unbound at a placement or in a template expression (`E0319`); a `where` false for an instance (`E0317`) | elaboration |
| §3.4 | a second item of the same name in one table of the namespace (`E0162`) | elaboration |

**Examples**

```rust
/// The metal-insulator-metal capacitor of the process.
pub alias CMim = SemiconductorCapacitor { cj: 2m, cjsw: 0.1n };

module Filter(a: Electrical, b: Electrical) {
    let c1 = CMim(a, b) { l: 10u, w: 10u };             // binds what the alias left
    let c2 = CMim(a, b) { l: 10u, w: 10u, cj: 2.2m };   // and replaces what it bound
}
```

```rust
/// The process's n-channel card, and a long-channel card built on it.
pub alias Nch = Mos1 { vto: 0.7, kp: 110u, gamma: 0.4 };
pub alias NchLong = Nch { l: 10u, lambda: 0.01 };   // adds `l`, `lambda` to the bindings of `Nch`

/// A FIFO with its threshold set; the word type is left to the placement.
pub alias Fifo8<T: Repr> = AsyncFifo::<T, 3> { almost_full: 6 };
```

```rust
/// Binning through the card: the function picks a bin, the alias holds the rest.
pub fn nch(l: f64, w: f64) -> Mos1 {
    let vto = if l < 1u { 0.65 } else { 0.7 };
    Nch { l: l, w: w, vto: vto }
}

module Mirror(d1: Electrical, d2: Electrical, s: Electrical) {
    let m1 = NchLong(d1, d1, s, s) { w: 4u };   // `l: 10u` from `NchLong`, `vto: 0.7` from `Nch`
    let m2 = nch(2u, 4u)(d2, d1, s, s);         // a template value: `nch` bound every param
}
```

---

## 9. Quantities

Every **quantity** a model uses is one of three: a param, a discrete carrier or a node.

| Quantity | Declared | Changes | In the matrix | Derivative |
| --- | --- | --- | --- | --- |
| param | `r: f64 = 1k;` | only by the host's `set` | no | `∂/∂p` when it reaches a contribution (§21) |
| discrete carrier | `signal r: Bit<f64> = 1k;` | at events | no: constant in every solve | none |
| node | `signal n: Electrical;` | continuously | yes | `ddt` |

A named expression and an operand are not quantities: they are expressions over these three.

**Static semantics**

- **§9 rule 1** An expression in `analog` is in the matrix exactly when it depends on a node, through a
  probe or a result.
- **§9 rule 2** Models never write params. A param is the target of no definition, commit or
  contribution (§8.2.10, §12.1.7).
- **§9 rule 5** Only an `f64` param that reaches a contribution, a probe-reading expression or an event
  time has a gradient. The dependency analysis is §21.

**Dynamic semantics**

- **§9 rule 3** A change of a discrete carrier that `analog` reads is a jump (§15.2). The carrier is
  constant during every solve on both sides of it.
- **§9 rule 4** A host **MAY** `set` a non-structural param during a run. The `set` is a host commit due at
  `(t, 0)` of a scheduled instant, collected at step 2 of §15, and applies after the step to that instant is accepted. When
  `analog` reads the param, that instant is a jump (§15.2, "Host `set`").
  At it:
  1. every value computed from params is recomputed: bound params, constant `let`s, definitions
     that read the param, armed `at` times (§13 rule 4);
  2. signals and instance state are kept: an initial value `= expr` that read the param is not
     committed again;
  3. `p.changed()` fires, so a reaction can follow the change: `on vref.changed() { … }`.
- **§9 rule 6** Per kind of solve, a param and a discrete carrier are constant: their row of
  §16.2. A node is an unknown of every solve. In a jump solve its states under `ddt` are kept
  where the equations allow (§15.2.1); in a small-signal sweep it is the complex response.

**Errors**

| Code | Condition | Phase |
| --- | --- | --- |
| §5.2 | a definition or commit whose target is a param (`E0222`) | elaboration |
| §23.1 | a host `set` of a structural param, or one that changes the structure of an extern module, during a run (`E0803`) | host |

**Examples**

Four ways to vary a resistance, one per row of the table and one for time:

```rust,complete
// A. Set from outside: a Bit input given by the parent or the host (no `= ..` on an `in` port,
// §8.1.7); each change is a jump.
module DigiPot(p: Electrical, n: Electrical, in r: Bit<f64>) { }
analog for DigiPot { i(p, n) +> v(p, n) / r; }

// B. A function of a node: in the matrix, Newton sees the dependence.
module VcResistor(p: Electrical, n: Electrical, ctl: Electrical) { r0: f64 = 1k; k: f64 = 0.1; }
analog for VcResistor { i(p, n) +> v(p, n) / (r0 * (1.0 + k * v(ctl))); }

// C. Updated after each time point: an explicit lag of one step. No time point of its own, no restart (§15 S3).
module LaggedResistor(p: Electrical, n: Electrical, ctl: Electrical) {
    r0: f64 = 1k; k: f64 = 0.1;
    signal r: Bit<f64> = r0;
}
digital for LaggedResistor { on settle() { r <- r0 * (1.0 + k * v(ctl)); } }
analog for LaggedResistor { i(p, n) +> v(p, n) / r; }

// D. A function of time: no Jacobian entry; the corner is a carrier change, so the solver lands on it.
module SweptResistor(p: Electrical, n: Electrical) {
    r0: f64 = 1k; r1: f64 = 10k; tsweep: f64 = 1u;
    signal done: Bit = false;
}
analog for SweptResistor {
    let x = if done { 1.0 } else { now() / tsweep };
    i(p, n) +> v(p, n) / (r0 + (r1 - r0) * x);
    bound_step(tsweep / 50.0);
}
digital for SweptResistor { on at(tsweep) { done <- true; } }
```

| Case | Quantity varied | Time point at the change | Jump | Jacobian entry |
| --- | --- | --- | --- | --- |
| A | discrete carrier | yes | yes | none |
| B | node | — (continuous) | no | yes |
| C | discrete carrier, committed from `settle` | no: due at the next one | no | none |
| D | `now()`, with a carrier change at the corner | at the corner | at the corner | none |

In case C, the commit costs no restart while `r` changes at every time point by about as much as at the one before (§15 S3);
a flag that toggles at every time point is followed too, at the cost of short steps and within the truncation tolerance of
the run (0.7 mV of 1 V, in 2 813 steps, on an RC of 1 µs over 5 µs). A host `set` of `r0` during the run does not re-commit `r`'s initial value (§9 rule 4 step 2);
the next `settle` commit reads the new `r0`.
