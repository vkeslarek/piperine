# Findings of the lane `library-2`

One section per finding: the item, the smallest program, what the rule says, what happens. The case stays as the rule says.

## Specification contradiction, 22.6.1/5 against §19 rule 2 (low)

§22.6.1 rule 5, under `log`, says "The simulator's own records go to the same stream (§19 rule 2)", which reads as `log`. §19 rule 2 and static rule 15 say they go to `sim`,
and `records::diag03_ac3_warning_raised_run_write_record_sim` holds that. The row cites that test; the sentence of §22.6.1 is the one to repair.

## No case can place a std monitor: 22.5.5/2, 22.5.6/2, 22.5.7/2 have no proof (runner limit, low)

A run case fails on any `require` whose name is not in `checks:` (`CaseRunner::unheld`), and every check name must start with an item of the header. The monitors of
`std` write fixed names (`setup`, `hold`, `min_pulse`), so a case that places one is always broken. Three sides stay without a proof:

| Item | What no test drives |
| --- | --- |
| 22.5.5/2 | `d` changes in the microstep of a rising edge: `Setup` passes |
| 22.5.6/2 | the same change: `Hold` fails |
| 22.5.7/2 | `d` changes again before `w` has passed since time 0: `MinPulse` fails |

`library_2.tsv` stays `# skeleton` because of these three rows. A schedule added to `source_stdlib/standard_library_generic.rs` (not this lane's file) would prove all three.
