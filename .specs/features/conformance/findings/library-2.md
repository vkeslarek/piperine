# Findings of the lane `library-2`

One section per finding: the item, the smallest program, what the rule says, what happens. The case stays as the rule says.

## Specification contradiction, 22.6.1/5 against §19 rule 2 (low)

§22.6.1 rule 5, under `log`, says "The simulator's own records go to the same stream (§19 rule 2)", which reads as `log`. §19 rule 2 and static rule 15 say they go to `sim`.

**The code follows §19 rule 2 today:** the simulator's records go to `sim` (`records::diag03_ac3_warning_raised_run_write_record_sim`). The row cites that test and says that
the sentence of §22.6.1 has no proof as written. That sentence is the one to repair.

## Specification contradiction, 22.13/14: `E0323` against `E0321` for `now()` in a closure (low)

§22.13 rule 14 says a closure may not read `now()` or `temperature()`, both `E0323`. `now()` is of stage `solve`, so Appendix B.2.1 gives it `E0321`; `E0323` is the code
of an `analysis` read.

**The code follows Appendix B.2.1 today:** `now()` in a closure is `E0321` (`types_analog::closure_params::elab13_ac2_closure_probes_captured_node_e0321_now_e0323`) and
`temperature()` is `E0323` (the case `spice_closure_22_13.msl`).

## No case can place a std monitor (runner limit, low)

A run case fails on any `require` whose name is not in `checks:` (`CaseRunner::unheld`), and every check name must start with an item of the header. The monitors of
`std` write fixed names (`setup`, `hold`, `min_pulse`), so a case that places one is always broken. 22.5.5/2, 22.5.6/2 and 22.5.7/2 are therefore proved by a Rust test,
`standard_library_generic::setup_hold_and_min_pulse_at_the_edges_of_their_rules` over the new fixture `stdlib_generic/monitor_edges.msl`.

## Sides with no proof, or a partial one (low)

Each of these rows says so in its note.

- 22.3.6/2: "never records itself" cannot be observed; the row is a `definition` (the specification classes have no "unobservable").
- 22.6.1/5: the sentence as written (see above).
- 23.2/6: "it has no gradient" waits for H8.

## Sides proved in part (low)

The tests are in `crates/piperine-api/tests/library_rules.rs`.

- 23.1/11, "otherwise it is an initial value of the next analysis": a session of this base runs one analysis (a second one is `P0012`), so the only analysis a drive can be an
  initial value of is the session's first.
- 23.1/W6, the host's value is the last: a param is written by `set` alone, an `in` port of the top by the host alone, and a resolved port has a drive of its own for the host.
  The test uses a `force`, which holds against a reaction whatever the order; it fails only if the reaction's commit displaces the force.
- 23.1/W8, "suspended after the next instant that runs": a request made from a record of an instant may be answered after that instant or after the next one; the test takes either.

## Review of the ledger (T57)

The rows refused or partial are repaired except 22.6.1/5, which waits for the text. 22.5.8/7 is rule 7 (the start at `Default::default()`); the `Dc` sweep the review asks of it is what rule 6 and the table of
§22.5.8 say, so the one test is cited on 22.5.8/6 and 22.5.8/7.
