# Findings of the lane `carriers`

One section per finding: the item, the smallest program, what the rule says, what happens. The case stays as the rule says. Ordered by severity.

## 0. High, silent wrong value: an element handed to an `out` port keeps the declarer's initial value (5.2.6)

Case `cases/carriers/element_handed_to_an_out_port.msl`.

```
module Source(out q: Bit<u8> = 42) { }
module Top() {
    signal split: [Bit<u8>; 2] = [7; 2];
    let taker = Source(split[0]);
}
```

Rule: "the instance holds the drive of the elements handed to it only, so an initial value is the value of the elements no
`out` port holds". `split[0]` is the port's 42. Seen: `split[0] == 7` at 1 ns, and no diagnostic. The port is connected: a
later commit of `Source` does arrive. A scalar signal handed to an `out` port holds the port's initial value.

## 1. High, silent: a bundle literal with a missing field is accepted (7/8, `E0263`)

Case `cases/carriers/literal_with_a_missing_field.msl`.

```
struct Cell { in wl: Bit = false, bl: Electrical }
module Store(c: Cell) { }
analog for Store { i(c.bl) +> v(c.bl); }
module Top() {
    signal wl: Bit = false;
    let s = Store(Cell { wl: wl });
}
```

Rule: "A bundle literal names every field once"; a missing field is `E0263`. Seen: `piperine check` accepts it, with no
warning. A literal that leaves out the discrete field (`Cell { bl: b }`) is accepted too. A repeated and an unknown field
are refused. With fields that have no initial value the program is refused, but by `E0187` of the signal given, not by
`E0263`. No test of the workspace holds a missing field (`a_literal_field_of_another_nature_is_e0263` and
`bundle_literal_field_errors_are_e0263` hold the other three faults).

## 2. Medium: an array of a bundle whose field has an initial value cannot be declared (7/10, 7/11)

Case `cases/carriers/bundle_array_with_field_initial.msl`.

```
struct L { out valid: Bit = false }
module Top() { signal lanes: [L; 2]; }
```

Rule: a field may carry `= value` (7/10) and a bundle may be an array element (7/11). Seen:
`E0210 mismatched types: expected [bool; 2], found bool` at the field's initial value.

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

## 7. Medium: a param read by a signal's initial value is taken as structural (5.1.9, part III §9 rule 4)

Case `cases/carriers/dc_sweep_keeps_an_initial_value.msl`: `p: f64 = 1.0; signal a: Bit<f64> = p + 10.0;`, run as a dc sweep of `p`.
Rule: a `set` of a non-structural param keeps the signals: "an initial value `= expr` that read the param is not committed
again"; an initial value reads params at stage `param`, not `const` (5.1.5), so it does not make `p` structural. Seen:
`E0803: Top.p is a structural param`. Without the read in the initial value the same sweep runs.

## Specification: the Resolution note of §4 rule 11 contradicts the rule (note 4/1)

Rule 11 says a capability no bound of `N` gives is `E0187` at the definition; the note says "misuse surfaces when the generic
is instantiated". The cases follow the rule.
