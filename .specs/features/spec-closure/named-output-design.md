# A term's output on a named net: design

Status: design. No product code was written. Base: `sc-elimination` `dc58b0f0d` (steps 0 to 3 of
`unknown-elimination-design.md` landed). It replaces section 5.4 and step 4 of that design, and answers
`/var/tmp/lanes/sc-elimination/HANDOVER-step4.md`. Written for the agent that implements it.

## 1. The rule

> A term that names no pin has an output, and the output is an unknown the solver defines (ABI §6.1.3). The term says
> **where that unknown lives**: nowhere (the solver gives it one, named by the instance and the term, as today), or
> on a continuous pin. On a pin, the pin's net *is* the output: `net = operator(value)`.

That one sentence is the whole answer to "how does the output take the node's name". It does not take it: the node
stays a net of the circuit, with its name, its place in the solution vector and its pins, and the term says that this
net is what it defines. Every reader reads the net as it does today:

| reader | reads | change |
|---|---|---|
| step records, `print`, probes `v(<path>)` | the net by its path | none |
| a nodeset | the first iterate of the net's entry | none |
| a parent that reads `c.q` | its own pin on the net (`CONTINUOUS_PIN_VALUE`), compiled apart or fused | none |
| a port of an instance compiled apart | its pin on the net | none |
| the defining body's own reads | its pin on the net | none (they are not rewritten to `TERM_OUTPUT`) |
| convergence, messages, a singular matrix, gradients, AC | the net's entry, as for every defined unknown since step 2 | none |

What changes is only what the solver does with the net's equation: it is the definition, its diagonal is exactly 1,
and `DefinedUnknowns` eliminates it. An explicit node that keeps a node today is a node, a potential branch and that
branch's flow: two unknowns in the matrix. After this it is one entry of the vector and none in the matrix.

Section 5.4 as written made the node a term without a pin and so lost the net; the handover's second option kept the
pin but had no way to tell the solver that the row is a definition. The field of section 2 is that way, and it is the
existing concept ("the output of a term") with its place made explicit, not a second mark.

## 2. The texts

### 2.1 ABI §6, the `Term` struct (`docs/abi/part_ii_tables.md`)

**Old:** the struct ends with `pub interpolation: u32, // @60 ... size 64`.

**New:** one field appended:

```rust
    pub interpolation: u32,     // @60  delay_interpolation::LINEAR 1 | QUADRATIC 2 | MIXED 3
    pub output: u32,            // @64  a continuous pin, or GROUND     size 72
```

The contract is unreleased and changes in place (11.1): `REVISION` is raised, and every producer (the transpiler's
printer, `piperine-abi-macros`, the fixtures) writes `GROUND` where it wrote nothing.

### 2.2 ABI §6.1.3

**Old**, its first three sentences: "A term whose `positive` and `negative` are both `GROUND` is in no equation of a
pin. It gives the operator's result as `TERM_OUTPUT`; for a `DIRECT` term that is its value. The output is an unknown
of the solve that the solver gives itself: its equation is `output - operator(value) = 0`."

**New:**

> **6.1.3 Terms that name no pin.** A term whose `positive` and `negative` are both `GROUND` is in no flow balance. It
> gives the operator's result as `TERM_OUTPUT`; for a `DIRECT` term that is its value. The output is an unknown whose
> equation is the solver's own, `output - operator(value) = 0`. Where `output` is `GROUND`, the solver gives the term
> an unknown, named by the instance and the term. Where `output` names a continuous pin, the unknown is the pin's
> net: the net has this equation and no other, every instance with a pin on the net reads the output as
> `CONTINUOUS_PIN_VALUE`, and a host reads it by the net's name. The solver eliminates the net like any output unless
> a pin on it has a `hold_potential`: a hold ties the net by an equation of its own during the operating point of a
> transient (4.1), so that net stays a solved unknown, with the definition as its row.

The rest of 6.1.3 is unchanged (who may read an output, the cycle refusal).

### 2.3 ABI §10 (validation) and bind

- Shape (V rule, with the term rules): a term whose `output` is not `GROUND` MUST have `positive` and `negative`
  `GROUND`; `output` MUST index `continuous_pins`; no two terms of a shape name one pin.
- Bind, each refused by name with the instances and the net: two terms, of one instance or of two, whose outputs are
  on one net (the language's one-driver rule, `E0242`, for a hand-written device); a term of any instance that names
  a pin on that net as `positive` or `negative` (a defined net has no balance for a flow to enter); a definition that
  reads its own net, directly or through other outputs (the existing cycle refusal, now over nets too).

### 2.4 ABI §4.1

**Old:** "Its net is one unknown of the circuit: a node potential or a branch flow. It has one equation, to which
terms contribute (section 6.1)." **New:** the same, followed by "or which one term gives whole, as its output
(6.1.3)."

### 2.5 MSL

No rule changes. §6 rule 19 already says an explicit node is its expression and is read by the host as any named
node. Appendix C.1.2 note 7 (informative) is rewritten:

**Old** (in short): an explicit node that a port of an instance compiled apart reads, that is read through a child,
named as a value, given an initial value, or contributed where the lowering cannot substitute it, "gets an unknown
from the plan".

**New:** "An explicit node the lowering does not replace where it is read (read through a child, by a port of an
instance compiled apart, named as a value, contributed below the top level of its block or over a `let`) stays a net
of the circuit and is the output of the term of its contribution (ABI §6.1.3): it has a name and a value and no
equation the solver must solve. One given an initial value is the same net, kept as a solved unknown while its hold
needs it." The sentences on arrays and on `ddt(q)` stay.

## 3. The design

**Front end.** `elaboration/analog/explicit_nodes.rs`, `explicit_elements.rs`: where the lowering today gives such a
node a potential branch to ground, it records the node in a side table of the body, `Body::defined_nodes` (node to
the root expression of its contribution), and emits no branch. `Ir::check`, the IR printer and parser hold the table
(as 5.4 said). The node itself, its port wiring and every read of it are untouched: that is the difference from 5.4,
and it removes the question the handover raised.

**Plan** (`piperine-plan`). For each defined node: one `DIRECT` term that names no pin, whose value is the
contribution and whose `output` is the node's pin. The partials of the value are declared as for any term.

**Bind** (`piperine-analog-solver/src/device/plan.rs`). `TermPlan::defined` is today a branch variable made for the
term; for a term with `output` it is the reference of the pin's net. The net is numbered with the defined unknowns
(after the solved ones) unless a pin on it has a hold, in which case it is numbered with the solved ones and its row
is stamped in full. The refusals of 2.3.

**Solver.** Nothing new. `DefinedUnknowns` takes (unknown, its own row, unit pivot): the net has no flow balance, so
the definition is its own row, and the "(row, unknown) pair" the handover thought might be needed is not. Assembly
stamps the row as for any defined term (`out.matrix(unknown, unknown, 1.0)` and the value's `FlowStamp`).

**Small signal.** As for every defined unknown in the first landing: the net keeps its row in the full complex
matrix.

## 4. Is it worth doing

Counts (from `unknown-elimination-design.md` and the handover): 2 of the 13 unknowns of the inverter (the result of
the pulse source), about 354 of the 658 of the coupled pair (176 results of `laplace_nd` and the source's, a node and
a flow each).

Against: the size of the system is not what costs today (finding 2 of that design: factor and solve are 3 to 25 % of
an iteration), and if the pole sections of the lines are rewritten as exact steps (its question Q-E) 352 of the pair's
354 go away by themselves. In seconds the gain is small and was not measured.

For: it is not about those two decks. **Every module with a result that its placer reads costs two unknowns an
instance** today: each source, each filter, each block of a signal-flow design (a PLL, a control loop), which is the
mixed-signal product. With the rule the count grows as ngspice's does, which is the user's requirement on growth.
And the rule costs no reader anything, which was the cost that stopped step 4.

**Recommendation: do it, after the parallel lane and after Q-E is answered, as the five small steps below.** If the
user prefers to stop here, nothing else depends on it: steps 0 to 3 stand, and 5.4 is then struck from the
elimination design rather than left open.

## 5. Steps, each with its tests

**Step 1. The field and the texts.** `Term.output` in `piperine-abi` (`raw`, shapes, the caller, `REVISION`), the
texts of section 2, the V rule; every producer writes `GROUND`. Tests: the layout test (size 72, offset 64); the
conformance suite refuses a term with `output` and a `positive` pin, an index out of range, two terms on one pin,
each by name (3 cases); every existing suite green with 0 moved records.

**Step 2. Bind and the solver, with a hand-written device.** `TermPlan::defined` from the pin's net; the three
refusals of 2.3; the hold case. Tests in `piperine-device-fixtures` and the analog solver: (a) a device that defines
a net `q = 2 * v(a)` by an output on a pin gives the records of the same device written as a potential source, bit
for bit where the unknowns keep their order, else listed with the largest relative change; (b) the matrix has 2
unknowns fewer and the record of `q` has the same name; (c) a second instance with a pin on `q` reads it; (d) a net
with a hold stays solved during the operating point and the run's records equal the potential-source form; (e) the
three refusals, by name; (f) a nodeset on `q` is the first iterate (the iteration count with a nodeset at the
solution is lower than without).

**Step 3. The IR table.** `Body::defined_nodes`, `Ir::check` (the node exists, has one entry, its expression does not
read it), printer and parser. Tests: the IR text round trip; `Ir::check` refuses each of the three by name.

**Step 4. The elaborator and the plan.** Tests by counts in `piperine-language` and `piperine-plan`: for each case of
note 7 (read through a child, a port compiled apart, named as a value, contributed in a `for`, over a `let`), a
source whose body has the node and **no** branch for it, and a shape with one term whose `output` is the node's pin;
the node given `= v` has the term and the hold; a node whose contribution reads itself keeps its branch (the
exception of §6 rule 19).

**Step 5. The decks.** `iteration_bench`: the inverter solves 2 unknowns fewer, the pair 354 fewer (or the count
after Q-E, stated); the twins of the lines and the sources inside their `ToleranceContract`, moved records listed; a
host test that `print v(x1.q)`, a probe at a scheduled time and a nodeset by path on a defined node work as before
(equal records to the base for the first two).

## 6. Risks

- **The ABI changes shape.** One field in a table entry; unreleased contract; the cache key covers it. Every
  hand-written fixture is touched once (a mechanical `output: GROUND`).
- **A flow into a defined net.** The language cannot write it (a signal-flow node takes one potential contribution);
  a hand-written device can, and bind refuses it. If a std model is found that probes the flow of such a branch
  (`i(q)`), that node is not explicit by §6 rule 19 and keeps its unknown: step 4 owes the test.
- **Order of the vector.** Defined nets move after the solved unknowns, so records keep their names but some suites
  that pin an order of unknowns move; each is listed, none re-pinned without the reason.
- **Not read here:** how a fused unit wires an internal node shared by two members; expected to be the same net, to
  be confirmed in step 4.

## 7. Questions for the user

**N1. Do we take this step?** Example: a design with 1 000 behavioural blocks, each a module with a result that its
parent reads, has 2 000 unknowns today for values that are plain formulas; with the step, none of them is in the
matrix. On the two measured decks the gain is 2 of 13 and 354 of 658 unknowns, and little time. *Recommendation:*
yes, after the parallel lane; it is the growth requirement, not a speed-up of today's benches.

**N2. A new field in the ABI's `Term`, or a reserved value?** Example: the field `output` beside `positive` and
`negative` (every device source gains one line), against writing `positive = the pin, negative = a reserved number
meaning "defines"` (no layout change, but `positive` then means two things). *Recommendation:* the field. A reserved
value in a field that means "one end of a flow" is the kind of trick the contract avoids.

**N3. Should the line models be rewritten first (Q-E of the elimination design)?** Example: the coupled pair has 176
pole filters; as exact steps they need no node at all, and this step then matters to it by 2 unknowns.
*Recommendation:* answer Q-E first; it decides which count step 5 pins, not whether the rule is right.
