# Phase 7 census (T307, COMPAT-01)

Phase 7 (7a to 7d) delivers the rows of "Changes to programs accepted today" whose phase cell in
`crates/piperine-language/tests/support/compat_ledger.tsv` is `7a`, `7b`, `7c`, `7d` (and the phase 7 part of the `4c;6f;7a` row).
The census reads the tasks of 7a to 7d against the tests of the head of phase 6 (`987a57795`). It is made **from the texts, by
reading, not by a run**: the lane that wrote it compiles nothing, and "To confirm by a run" at the end lists what the build lane
checks. The method is the one of the earlier censuses: for each form a row changes, grep the tests of every crate, the root `tests/`
(the Book and the e2e twins), `examples/`, `docs/book` and the `.msl` files of `std` for the form (`$<k>` of a hoisted placement,
`#<k>` of an anonymous child, `hoisted()`, `L95`, `L104`, `L105`, an operator of 7d over an expression), and read each hit against
the row. The ledger has a row for each below; no test changes with no row, so COMPAT-01 AC 3 does not stop the phase.

## Tests whose outcome changes, with their row

### Sub-phases 7a and 7b

| Test (or fixture) | Row | Task | What changes |
| --- | --- | --- | --- |
| `session/value_input_instances.rs` (`a_placement_of_a_module_with_a_result_is_inlined_and_its_param_is_e0801`, `a_plain_module_placed_in_a_placer_with_a_result_is_p0001_by_name`) | behaves-otherwise: an anonymous instance has its own path and params | T310 | The two refusals become reads: `l.r`, `i(x.r1)` |
| `elab_structure/refused_placements.rs` (`a_plain_module_placed_inside_an_analog_block_is_p0001_by_name`) | the same | T310 | The refusal becomes the read of the branch current of the anonymous instance |
| `session/operating_point_lets.rs` (`sm03_ac2_a_body_let_that_places_a_delay_is_p0001_by_name_never_names_nothing` and the `Load` cases at 300 to 330), `session/analog_intrinsics.rs:78` | the same | T310 | `P0001` naming L104 or L105 becomes the value of the `let` |
| `elab_structure/nested_reach.rs` (153 to 245, the L95 messages) | the same | T310 | A read through a module with a result that places a plain module resolves |
| `elab_structure/structure.rs` (412 to 418, 473 to 477, 641 to 659), `elab_structure/generation.rs` (219 to 225), `elab_values/control.rs` (94, 95), `elab_digital/results.rs` (96 to 111), `elab_digital/carrier_arrays.rs` (103), `elab_digital/digital.rs` (915 to 918), `elab_structure/buck_converter.rs` (135 to 162), `tests/fixtures/elab/buck.txt` | behaves-otherwise: `<module>$<k>` becomes `<module>#[<k>]` | T315, T316 | The names alone: `Lag$0.y` is `Lag#[0].y`, a placement in a loop is `Lag#[0][2].y` |
| `elab_structure/instances.rs` (130: `Top.Leaf#0`, `Top.Leaf#2`), `elab_structure/nested_reach.rs` (141 to 148), `elab_analog/natures.rs` (81: names of drives, not of instances, which stay) | the same | T315 | `Top.Leaf#0` is `Top.Leaf#[0]`; `k` counts the anonymous placements of the module alone, so `Leaf#2` is `Leaf#[1]` |
| `session/deferred_where.rs` (79 to 110), `commands/run.rs` (509: `laplace_nd$0.den`), `ir` `text/serialization.rs` and `plan` `shape/check_label.rs` (hand-built labels, which stay) | the same | T315 | The label of a deferred `where` carries the instance's component |
| `source_structure/modules.rs` (112) of `piperine-parity`, `host/carrier_arrays.rs` (147) of `piperine-api`, `tests/book/solver.rs` (51), `tests/e2e/twins/delay_tline.stdout`, `session/buck_converter.rs` where it names a net | the same | T319 | The names alone |
| `model/structure.rs` (687 to 700) of `piperine-ir` | the same | T310 | The record of a hoisted placement gains its params and branches; the hand-built IR gives them |
| `print/text.rs` of `piperine-transpile` (189, the lowercased symbol of `Lag$0.y`) and `print/generics.rs` (309) | the same | T315 | A Rust symbol is printed of `#[0]` as of `$0` (`_v0`), so no generated source moves |
| `run` of the CLI: the tests that print the default table of a design with an anonymous instance | the default table of `run` hides anonymous instances | T318 | Columns under `#[` leave the default table; an explicit `--print` keeps them |

No test of the head places an instance in an arm a `const` `if` or `match` does not take and then counts its records: T267 made the arm
place nothing in phase 6, and the row of 7b is pinned by the tests of T314. No test of the head asserts the path of a record of an
anonymous instance (T311).

### Sub-phase 7c

| Test (or fixture) | Row | Task | What changes |
| --- | --- | --- | --- |
| `types_modules/modules.rs` (317), `types_generics/templates.rs` (132), `elab_structure/alias.rs` (134), `spec_structure/codes.rs` (`this_features_codes_are_all_raised` lists `E0361`) | legal after: a template value takes a block (§8.4.4) | T321 | `E0361` is retired: the placements are accepted, the row leaves the list |
| `types_generics/traits.rs` (549 to 570) | legal after: `impl Tr for Alias` (§8.6.11) | T322 | `E0382` at the head of an `impl` goes; the other type positions keep it |
| no test | refused-after: `alias D = ddt {};` | T322 | No test, listing or `.msl` file writes an alias of a core primitive (`grep "alias .* = (ddt\|delay\|limit\|noise\|convolve\|cross\|at)"`) |
| `source_behavior/behavioral_sources.rs` (`sm19_ac4_environment_time_temper_hertz_match_ngspice`) | behaves-otherwise: `temper` of a behavioural source is the run's temperature | T481 | New pin against ngspice; no test of the head read `temper` at a run temperature |
| the twins of `piperine-parity` that read a named `let` of a device of `std::spice` at `m` other than 1 | behaves-otherwise: a device that implements `InstanceMultiplicity` reports its `let`s per copy | 7c, after T479 | The expected column is divided by `m`; node potentials and port flows do not move |
| `elab_structure/generation.rs` (the array with gaps) | legal by a rule already in the spec (§8.2.23) | T324 | `P0001` "a generated array with gaps" becomes the array; the read of an absent element is `E0342` |
| `host/carrier_arrays.rs` (new test) | behaves-otherwise: an index past an inner level | T790 | `g[r][c]` with `c` past the row ends the run (`E0105`) |
| `elab_structure/nested_reach.rs` (the L94 and L96 messages, `missing` and `hidden`), `pom/classify.rs`, `commands/info.rs`, `piperine-python` `test_metadata.py` | behaves-otherwise: the code of a diagnostic; the reads of L94 and L96 are legal by §8.2.8 | T325 | `P0001` becomes the value; a missing item is `E0161`, not `E0343`; `info` lists the `pub` items and the sites after the aliases |
| `elab_structure/templates.rs` (the index past an array of templates) | the text of a diagnostic, its code unmoved | T326 | "the index 2 is out of range for an array of 2 elements" |
| `tests/book/welcome.rs`, `tests/book/compiler.rs`, one row of `tests/book/inventory.tsv` | behaves-otherwise: the code of a diagnostic | T326 | The Book's example of `P0001`, a param of type `fn(f64) -> f64`, is `E0180` by §8.1.15: the example is an `extern module` now |
| `elab_structure/structure_forms.rs` (new) | legal after: a generation `for` over an array and a param that holds a `str` or a module in a part | T326 | New pin of the 32 rows of the `Structure` family |
| `spice/multiplicity.rs` (5 cells to 7) | no row: no program moves | T791 | Two cells of the current source at `m = 3`, `ac` and `noise` |

### Sub-phase 7d

The rows refuse `ddt`, `delay`, `convolve`, `cross`, `above`, `absdelta`, `last_crossing` and `limit` of an expression, and the
tolerance argument of `ddt`. Files that write each operator, by crate; each is rewritten to the signal form of its row, no expected
value moving but the ones of the "behaves-otherwise" row (the count of unknowns, the `#[k]` paths of these operators):

| Operator | Files |
| --- | --- |
| `ddt` | `piperine-language` 31, `piperine-parity` 46, `piperine-api` 11, `piperine-cli` 7, `piperine-ir` 4, `piperine-transpile` 4, `piperine-plan` 2, `piperine-ir-fixtures` 2, `piperine-analog-solver` 1, `piperine-device-fixtures` 1, `tests/book` 7, `tests/e2e` 4, `examples` 2, the Book |
| `delay` | `piperine-language` 14, `piperine-parity` 12, `piperine-ir` 4, `piperine-api` 2, `piperine-plan` 2, `piperine-ir-fixtures` 1, `piperine-transpile` 1, `tests/book` 2, `tests/e2e` 1, `tests/scenarios.rs`, the Book |
| `convolve` | `piperine-language` 6, `piperine-ir` 3, `piperine-parity` 2, `piperine-api` 1, `piperine-ir-fixtures` 1, `tests/book` 2, the Book |
| `cross`, `above`, `absdelta` | `piperine-language` 16, `piperine-parity` 15, `piperine-cli` 6, `piperine-ir` 5, `piperine-transpile` 4, `piperine-api` 2, `piperine-plan` 2, `piperine-ir-fixtures` 1, `tests/book` 8, `examples/rc`, the Book |
| `last_crossing` | none |
| `limit` | `piperine-language` 17, `piperine-parity` 10, `piperine-ir` 4, `piperine-transpile` 4, `piperine-ir-fixtures` 3, `piperine-plan` 2, `piperine-abi` 2, `piperine-abi-macros` 2, `piperine-analog-solver` 1, `piperine-device-fixtures` 1, `piperine-api` 1, `tests/book` 2, `tests/e2e` 3, the Book |

A file counted here writes the operator's name before a parenthesis; one that applies it to a carrier (`ddt(q)`) already keeps its text.
The lane of 7d reads each.

## Rows that no test of the head moves

- `7a` not-a-change (`idt(x, 0.0)`, `idtmod`, `slew`, `transition`, the filters; an `in` port given a discrete expression; a design with
  no `impl` of `InstanceMultiplicity`): every test that writes them keeps its values.
- `4c;6f;7a` legal-after: the phase 7 part is a model's own `impl` of `InstanceMultiplicity`, a trait T479 declares; no test names it.
- `7d` not-a-change (`a.rise()`, `a.changed()`, `a.prev()`), and `7d` legal-after (an operator over a carrier in a `fn` or a closure).

## To confirm by a run

1. Before any phase 7 code: `cargo test --workspace --no-fail-fast` at `987a57795`, to hold the base this file reads against.
2. After 7a and 7b: the failing set of the same command is contained in the first table above, each test re-pinned. A failing test
   that no row names stops the phase (COMPAT-01 AC 3).
3. The column of the default table of `run` (T318): the CLI tests that print a design with an anonymous instance.
4. After 7c: the same, against the table of 7c. Run on the merged tree (7a, 7b and 7c): the language, `ir`, `plan` and `transpile`
   suites, `api-host`, `api-memory`, `api-records`, `cli-commands`, `cli-book`, `integrated` and `scenarios`. Run, with failures fixed
   since and to be run again: `lang-types-modules`, `api-analyses`, `api-params`, `api-session`, `book`, `guards-suite` and the proof
   ledger. Not run yet: `parity-behavior`, `parity-values`, `parity-twins`, the other targets of `piperine-parity`, the suites of the
   two analog crates and of `piperine-abi` after the last fixes, and `pytest` of the installed `piperine-python`.

## The refusal rows of the phase

`unswept_count.txt` is 290: 336 at the end of the first round of 7c, one row less by T324, 13 by
T325 and 32 by T326. Of the family `Structure` two
rows stay, neither of phase 7: `AnalogLetThroughTemplate` (GAPS L116) and `PortDefaultValue` (8a and 8b).

## Lane sc-7d (sub-phase 7d, amendment A4.7: a past belongs to a carrier)

**T488, an explicit node has no unknown.** Behaves-otherwise: a signal-flow `signal` whose one potential contribution does not
read it leaves the nodes, the branches and the rows of its body (`explicit_nodes::hist02_ac1_signal_flow_node_explicit_no_unknown`).
No fixture of the repository declared such a node before this task: every `VSignal` signal is driven by an instance compiled
apart, which keeps its unknown, so no pin moves.

- PARA REVISAO: Appendix C.1.2, note 7 lists the nodes that meet rule 19 and still keep an unknown because the lowering cannot
  replace them where they are read (read through a child, named as a value or in the place a `ddx` derives by, given an initial
  value, contributed below the top level of the block or by an expression that places a module, a `limit` or a source, or over a
  `let` of the block and read before the contribution or outside the block). The value is the same; the draft named only the port
  of an instance compiled apart.

**T489, the host reads an explicit node.** `Session` lists an explicit node with the named `let`s of its body
(`ObservableScope::Signal`): `print` names it by its path, in full or relative to the top, and the default table of a run lists the
top's in source order. Its column holds the value at the accepted solution, so in `ac` and `noise` it is the value of the operating
point, as a named `let` is (§21 rule 5). `info` lists no signal and no unknown of the solve, before and after. An explicit node of a
module inlined into its placer has no path (`E0801`), as every item of an inlined placement (GAPS L104). Pinned by
`explicit_nodes::hist02_ac4_host_names_explicit_node_reads_value`.

**T490, `Charge`, `Flux`, `Tracked`.** The prelude exports five more types and two more functions (`Coulomb`, `Weber`, `Charge`, `Flux`,
`Tracked`, `charge`, `flux`); an item of the program of the same name wins, as with every prelude name, so no program changes.
`limexp`, `above`, `absdelta`, `last_crossing`, `idtmod`, `slew` and `zi_nd` hold their operand on a signal of `Tracked`. Each is an
explicit node (§6 rule 19) that reads as a `let` of its module would, so the IR of a design that uses them has the nodes, the
statements and the sites it had: a contribution that defines an explicit node leaves no statement, and a placement whose `analog`
blocks hold nothing else is not listed among the hoisted ones. Pinned by
`library::hist02_ac6_declare_charge_flux_tracked_operators_keep_operands`.

**T496, the rate of a term at an accepted point: finding.** A reaction reads no term (ABI §7.3: `TERM_VALUE` is written by an analog
function and read by none), and it needs none: the producer gives the derivative a private continuous pin whose equation is
`rate - d/dt(x) = 0` (one `DIRECT` and one `TIME_DERIVATIVE` term), and `CONTINUOUS_PIN_VALUE` is an aspect a reaction reads. The pin
is part of the solution, so it is written at acceptance, restored with it at a rejected step and never left by the TR stage, with no
runtime area of its own. The plan already lays a derivative site so (`d<k>.rate`), so the read exists and `docs/abi/` does not change.
Its cost is one unknown per derivative a reaction reads, the cost of the same read on `main`. Pinned by
`contract::a_reaction_reads_the_rate_of_a_term_at_the_accepted_point` and
`term_rates::a_rejected_step_and_a_tr_stage_leave_the_rate_of_the_accepted_point`.

**T492 to T495, census of the operands.** Sites of the nine operators whose first argument is an expression ("expr") or one probe
("probe"), per directory, counted by the scan of the lane over source text, comments and string literals, before this task and after it:

| Directory | expr before | probe before | expr after T492 | what is left and why |
| --- | --- | --- | --- | --- |
| `crates/piperine-language` | 266 | 230 | 139 | the front-end tests whose subject is the old form (its typing, its refusal in a `fn`, its tolerance): T497 and T498 re-pin them; std declarations and prose |
| `crates/piperine-ir`, `piperine-ir-fixtures`, `piperine-plan`, `piperine-transpile` | 57 | 28 | 53 | printed IR and Rust (`ddt x`, `cross(&bits)`) and comments of hand-built bodies: no MSL source is compiled there but `limit_site.rs`, rewritten |

The outcomes that change with T497 and T498 are the six `refused-after` rows of `compat_ledger.tsv` under "amendment A4, decision A4.7",
the `behaves-otherwise` row of the explicit node and the `legal-after` row of the nine in a `fn`; no other outcome of the suite moves.
A test whose expected text named an operand (`ddt(c * v(a))`) keeps the text it had: the signal is an explicit node (§6 rule 19), so the
lowered term is the one of the expression. A loop that placed `ddt` per copy holds one signal per copy (`signal q: [Charge; N]`), each
element an explicit node as a signal is (T800), and its expected texts are the ones it had. Tests that used `ddt` only as an example
of a core module (a placement in a const position, a cycle, the name of a declaration) use `noise` or `at`, which stay core modules.

**T493, the sites of the parity tests, the host, the root tests and the examples.** Expression operands before and after (the ones left
are comments, but for the self-describing `ddt(q, tol)` that T497 moves to a nature): `piperine-parity` 187 to 51, `piperine-api` 35 to 0,
`piperine-cli` 20 to 0, `examples` 5 to 0, `tests/e2e` 7 to 0. No expected number moves. What a reader sees move:

- The structural goldens of the core twins and of the buck (`tests/fixtures/elab/*.txt`) gain one `observable "q" Signal = ..` (or `"phi"`)
  line for each device with a charge or a flux: the body lists its explicit nodes (T489). No node, branch, statement or site moves.
- A `limit` of the difference with a value an arm limited before it (the forward and reverse arms of `vdmos`, `hisim_hv1`, `hisim_hv2` and
  `soi3`) cannot contribute its operand inside the arm (§11 rule 3, `E0414`: the condition reads a probe). It is written with one signal
  contributed at the top of the block, `potential(drop) +> if forward { gate - vgd } else { vgs - gate };`, and the limits stay in the arms:
  `guarded_limits` holds the three forms to the same operating point. The signal is explicit, so it costs no unknown.
- A `limit` in an unrolled loop under a `ddx` reads the branch and scales the result. When it was written so an element of an array of
  signals was an unknown of its own, which a `ddx` against another potential holds constant; since T800 the element is its expression.

**T495, the Book's listings.** 31 blocks in the chapters `welcome`, `modules`, `analog`, `mixed`, `simulation`, `packages`, `core-std`,
`cli`, `cheatsheet`, `pom`, `solver` and `compiler` write their charges, fluxes and crossings as signals. No printed number moves. One printed
line changes its path: `benches/delayed.msl` watches `vout` from a child `mon`, so the record is of `Delayed.mon` (a signal of the top
would be a column of the default table). The prose that names an operator over a value (`ddt(x)`, `cross(e)`) is T485's.

**T491, `std::spice` and the converters.** `Capacitor`, `SemiconductorCapacitor` (`q`), `Inductor`, `GeometricInductor` (`own`, `coupled`),
`LosslessTransmissionLine` (`wave_two`, `wave_one`) and `Bjt` (`base_emitter`, `base_collector`, `substrate_collector`, `substrate_base`)
name what they differentiate, delay or limit; `A2D` and `Bidir` name the two thresholds they watch (`rising`, `falling`), the listing of
§22.4 with them. Each signal is explicit, so the solver's rows, sites and events are those of `main`; the host lists the new names, and the
buck's `A2D` body gains two `observable` lines. The `ABSTOL` of `Charge` and `Flux` is the tolerance a `ddt` had with none given.

**T497, `ddt`, `delay`, `convolve` and `last_accepted` read a carrier.** What a program sees:

- *Refused after* (`E0187`, the help names the signal): an `f64` in the first place, a probe included, whose help names the branch
  (`ddt(v(a))` is `ddt(a)`). The `abstol` of `ddt` is refused by the argument rule (`E0180`, `E0141`, `E0140`).
- *Legal after*: the four in a `fn`, a closure and a reaction body (`E0350` before). They are no instances: their `#[k]` paths leave the
  instance list.
- *The same*: the rows, the unknowns and the sites. A whole-addend `ddt(q)` lowers to the term `ddt(expression)` gave
  (`explicit_nodes::hist02_ac3_signal_ddt_ir_equals_ddt_expression_main`). Two reads of the past of one branch in one body are one site where
  each call had its own: the same history, once.
- *Behaves otherwise*: the tolerance of a state in the truncation test is the `ABSTOL` of the nature of its carrier (§14.5.2). `Charge` and
  `Flux` declare 1e-14, the default of `chgtol`, so their states are bound as before and the option still sets them. A `ddt` over a node
  of another nature has its own: 1e-6 for `Electrical` and `State` (`idt`, `slew`). Its bound was `reltol * max(|x|, 1e-14)` and is
  `reltol * max(|x|, 1e-6)`: the same wherever the state is above 1e-6, looser below, so a step near a zero of such a state may be longer.
  The cost is one private discrete pin a branch, no unknown.
- `let q = step(last_accepted(q), ..);`, a `let` that reads itself, is a cycle (`E0353`): the feedback is a signal's (§14.15.3).
- `i(a) +> ddt(held);` with `potential(held) +> i(a)` is legal: `held` is an unknown (its expression reads a flow the body solves for),
  where `ddt(i(a))` was `E0353`.

**T498, `cross` and `limit` read a carrier; `above`, `absdelta` and `last_crossing` take one.** What a program sees:

- *Refused after* (`E0187`): an `f64` in the first place of the five, a probe included. `above(v(a))` infers `N = f64`, which is no
  `Continuous` nature: the bound of the declaration refuses it, no rule of its own.
- *Written otherwise*: `ttol` and `etol` of `cross` follow `b`, so a call that gave them by position names them (`cross(over, ttol: 1p)`);
  `limit(v(a, k), f, seed)` is `limit(a, f, seed, b: k)`. `above(a, ttol, etol)` keeps its positions: it has no second node.
- *Legal after*: `limit` in a `fn` and a closure (one site per written call and expansion). A `cross` in a `fn` or a reaction body is judged as an edge is there: the `Event` a function returns to an event head, and otherwise the
  code an edge gets (`E0441`), no longer `E0350`; `let c = cross(p);` in an `analog` block stays legal.
- *The same*: the watch, the site, the seed and the unlimited value of a call whose operand was a branch or an expression now held by an
  explicit node (`hist01_ac6_cross_limit_over_carrier_ir_equals_main`), and so every located time and every Newton iterate. A port of
  a library module that only reads the potential of its node keeps the node explicit, so `above(over)` adds no unknown.
- *Not observable*: a `let` that holds a `limit` and is read many times is one site as before; the IR check admits a site read at the top of the
  block and again under a condition, which needs no `enabled` flag because the block already ran it.
- The instance list loses the `#[k]` paths of `cross` and `limit`.

**T499, a reaction reads `ddt` of a carrier.** Nothing that ran changes. `ddt(q)` written in a reaction body, a guard or the value of a commit,
legal since T497, is the derivative site of its branch that a body `let` read there already (`an_event_reads_the_derivative_of_the_step`):
one private continuous pin for the branch, whatever the number of reads, holding the rate of the accepted point (ABI §6.1, T496). Pinned from source by
`reactions::hist02_ac5_reaction_reads_ddt_q_instant_event` and in the IR by `a_reaction_reads_the_derivative_site_of_the_carrier`.

**T500, the Meyer charge and a `B` source over `ddt`.** Tests only. The Meyer cell took its final form with T497; its six signals are
explicit, so the body holds the four nodes of its ports (`the_six_signals_of_the_meyer_charges_are_no_unknown`) and its numbers do not move. A
law that calls `ddt` of its control net follows ngspice-47's `ddt(v(a))` on a pulse whose sides are straight: every difference formula is
exact there, so the reference is 25 mV, 0 and -50 mV and holds the operator, not the formula of either integrator. The closure form needs a
closure as the value of a param (T476 to T478, T481); the module form (`behavioral_rate_module.msl`) needs nothing of theirs.

**T501, sub-phase 7d closed.** Each row of `compat_ledger.tsv` marked `7d` names a test, but the row of an edge of a discrete carrier, which
holds what does not change. No refusal row names `E0350` for one of the nine; the only row whose words moved is `SiteFunctionUsedAsValue`
(`L113`), which then named a function over a carrier too (T923 emptied it). The number of `Unswept` rows stays 338: no form came or went. Of the nine,
`LanguageItem::PATHS` holds the six that are core items (`ddt`, `delay`, `convolve`, `last_accepted`, `cross`, `limit`) as functions;
`above`, `absdelta` and `last_crossing` are modules of `std::analog` written in MSL, which no language item names. `at` and `noise` are the
core modules left (`library::hist01_ac6_declare_cross_limit_functions_and_above_absdelta_last_crossing_modules`).

**T800, the elements of an array of signals.** An element whose index folds, a variable of an unrolled `for` included, is judged by §6
rule 19 as a signal is, each apart. A body with `signal q: [Charge; N]` contributed in a loop has no node, no row and no unknown for `q`
(`explicit_nodes::an_array_of_charges_contributed_in_a_loop_adds_no_unknown`), the host reads `q[k]` and `q` as before
(`explicit_nodes::an_array_with_explicit_elements_is_read_whole_and_by_element`), and `ddx` goes through the element as through a signal:
`ddx(v(q[0]) * v(q[0]), v(x))` over `v(q[0]) +> 2.0 * v(x)` is `8 x`, 12 at 1.5 V, where the element held constant gave 0
(`bound_locals::a_ddx_through_an_element_of_an_array_of_signals_is_the_one_through_a_signal`). That is the one value that changes, and only
between sub-phase 7d's own commits: `main` has no array of signals under these functions. An element that reads itself, or an array another
instance reads, keeps its unknowns.

**T801, a flow read at a loop variable.** `for k in 0..N { s += i(near[k], end[k]); }` outside a contribution was `E0188` (the branches a
module reads were gathered before the loop was unrolled); it is legal after, one branch for each iteration
(`bound_locals::a_flow_read_at_a_loop_variable_is_that_of_each_iteration`). A program refused before is accepted; no accepted program moves.

**T923, a function value whose body belongs to its caller.** *Legal after*: a closure or a function that holds `ac_stim`, `bound_step`,
`limit`, a function over a carrier, a record written in `analog` or a `ddx` of what it captured, stored, chosen by the run, assigned,
returned or handed on: `P0001` before (L113, L117). *Changed value*: `let f = if c { |x| ddx(x * x, v(a)) } else { |x| x };` with
`f(v(a))` gave the derivative with `x` held constant, 0, and gives `2 v`, as the call written inline. *Refused after*: `E0416` and `E0126`
of §14.2.1 (PARA REVISÃO). The IR holds such a value as a `u32`, the number of the function it is; a host reads no function value.
