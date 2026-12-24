# Findings of the lane `carriers`

One section per finding: the item, the smallest program, what the rule says, what happens. The case stays as the rule says. Ordered by severity.

## 3. Medium: `piperine run` of a design with a huge array is killed unless `--print` leaves it out (5.1.8)

```
module Top() { signal huge: [Bit<u8>; 1 << 32] = [7; 1 << 32]; }
digital for Top { on at(1n) { require("h", huge[1000000] == 7); } }
```

Rule: "An implementation MUST NOT require storage proportional to the declared length." Seen: `run --analysis transient
--stop 2e-9` is killed under a 4 GB memory limit; with `--print` of another signal it passes. The engine stays sparse (the
tests the row cites); the table of every signal does not. No case holds it: it would end the process that runs the suite.

## 4. Medium: the run-time `where` of a signal fails under the headline `E0105` (5.1.11)

Case `cases/carriers/where_false_at_a_commit.msl`: `signal code: Bit<u8> = 0 where code <= 168;` and `on at(2n) { code <- 200; }`.
Rule: a commit that makes it false is `E0231`. Seen by `piperine run`: `error: E0105: a model panicked under known control in
`Top` at tick 2000000: E0231: the `where` of the signal `code` is false ...`. The case runner compares the failure's code,
read from the headline, so the case is expected to break with `E0105`; the runner itself was not run (no cargo). The test
`piperine-transpile/digital::signal_where` asserts only that the message holds `E0231`.

## 5. Low: a probe given an expression is `E0180`, not `E0187` (5.3.12)

Case `cases/carriers/carrier_function_of_an_expression.msl`: `i(n) +> v(n) - potential(v(n) * 2.0);`.
Rule: "a function over a carrier given one is an unsatisfied bound (`E0187`), and the help names the signal that replaces
the expression". Seen: `E0180 mismatched types: expected a node, found f64` (`ddt` of an expression does answer `E0187`).

## 6. Low: a second diagnostic on a `where` signal handed to an `out` port (5.1.11, 5.2.6)

Case `cases/carriers/where_connected_to_an_out_port.msl`.
Rule: `E0318`; the instance holds the drive, and its `out` port gives the initial value. Seen: `E0318` and also `E0187`
"`code` has no initial value".

## Observation: the constants of a nature no design uses are not judged (4/5)

`nature Heat; impl Potential<Temperature> for Heat { const ABSTOL: f64 = 0.0; } module Top() { }` is accepted; with one
carrier of `Heat` it is `E0204`. The rule gives the phase "elaboration", so this may be intended.
