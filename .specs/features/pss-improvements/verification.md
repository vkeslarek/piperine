# Verification of `fix/pss-bound` (8e7ca5b6e), 2026-12-29

**FAIL**, on two points: `E0514` refuses right orbits of a very large value, and a repository guard is red. All else asked holds. By a verifier that did not
write the code; period 1 us, `tstab` 0, largest step 10 ns unless said; "main" is a binary of 13fa96c0c.

## The findings

`lost_in_rounding` measures the rounding of the value and not of the distance shooting carried it, so a state that starts
large and moves little is refused, with a text that is false of it ("reached 1.000e9": it started there).

| RC on an offset of 1e9 V | main | 8e7ca5b6e |
|---|---|---|
| swing 1 mV, time constant 100 periods, beside a node of 0.5 mV | right (0.5 mV) | `E0514` |
| swing 1 V, time constant 1e5 periods | exit 0, 1e9 V | `E0514` |

The same at 1e6 V (swings of 30 uV and 0.3 mV, 100 and 5000 steps a period), 1e4 V, and with swings of 1e3 V at 1e9 V, runs.

The guard `no_bare_type_name_is_declared_twice` (`--test naming`) fails: `Reached` of `pss.rs` is also a type of
`piperine-language` (`elaboration/analog/explicit_nodes.rs`). The other guards pass.

## What holds

- Slow leaks: 1 mA into 10 uF with 1k to 10M gives 1 V to 10 kV; 1 uF behind 100 ohm to 10M, 50 V; 1 kH to 1e6 periods; the
  two integrators on a slow loop. Bytes equal to main's in the six compared.
- Refused, silent before: the 5 V diode clamp at ten currents and two capacitors, the limiter, the `tanh` integrator.
- Large orbits that run: 1.5 MV, 1.5 MA, an integrator of 1e9 with a leak, 1 GV beside 0.5 mV.
- Memory: under 300 MB in every case; the wandering phases with events end by the step budget in 29 to 58 s.
- The 17 former good runs: 13 give main's bytes. The four others are right here and not on main: `emaw` and `schmittf` were refused,
  `hold` and `hold2` gave a held value of 0 (`fix/after-closing`).

## `q_chgm5`: a criterion exists

Silent on main too, and not alone: 1 nF charged by 5 nA over 1e15 ohm gives 5.50e6 V for 5.00e6, by 15 nA 1.449e7 for 1.5e7.
The residual is held to 1e-6 whatever it says of the value. What says it is the **Newton step left at the orbit found**,
`(M - I)^-1 r`, with the Jacobian shooting already has and with `r` no less than the rounding: it must be within what an
orbit may move (`shoot_tolerance` + `ORBIT_RELATIVE` x the state), or shooting goes on. One linear solve, no new number.
With it, the rounding of `lost_in_rounding` is taken of the distance from the start.

Tried as a prototype over 51 cases: every right orbit above runs, the two refused ones included; `q_chgm5` is refused; the
5.50e6 becomes 5.006e6 (0.1 %); the 1.449e7 fails loudly; the clamps, limiter and `tanh` stay refused; the 17 good runs give the
same bytes in the same time. The step is judged by the largest unknown of the state, so a small one beside it can still be
off unseen; judged each on its own, the two integrators on a slow loop no longer converged. No test of the suite was run on it.
Until it is in, `GAPS.md` H28 holds both faults.

## Not checked

Records and model prints (these circuits have none), `idtmod`, a floating node that keeps its charge, the test suite but for the guards.

## The repair, by the verifier

The criterion is in, in a sharper form: the Newton step of the residual is held to the size of each unknown, or to the step
that rounding alone makes of it, and only that last one to the size of the whole state. The two integrators run again, and
the small unknown beside a large one is held to its own size but for the rounding. The rounding of `lost_in_rounding` is
of the way from the start state. `Reached` is `PeriodDrift`. What is left is H28, narrowed. The verifier wrote it, so it is the
coordinator who reads it.
