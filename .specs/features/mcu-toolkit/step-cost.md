# What a step of a 64-pad chip costs, and what would take it down

The bench supply of the Book (`tests/book/mcu_targets.rs`, `GenericPackage`: 64 pads, 16 ADC inputs, 4 DACs, of which the
circuit wires 8 pins): 1 ms of circuit time takes 16.4 s in release, about 0.7 ms a step. Profile of 280 stack samples
over 5 ms (gdb sampling: `perf` is closed on this machine).

| Part of a step | Share |
| --- | --- |
| Assembly: gathering the reads, the stamp, the finite checks | 42 % |
| Device code (most of it `McuPadCell`) | 14 % |
| State of the step, history, truncation error | 11 % |
| Factorization and solve | 10 % |
| Newton's bookkeeping | 8 % |
| The firmware and the lockstep | 5 % |
| Digital events | 5 % |
| Protocol, output, the rest | 5 % |

## (1) The MSL of a pad

Measured on a user's copy of `Mcu` and its pad, 1 ms, one core. No change that keeps the behaviour saved anything.

| Variant | Time | Output |
| --- | --- | --- |
| As shipped | 10.2 s | 4.993 V |
| Without the node `excess` (the overcurrent watch gone) | 7.6 s | the same |
| The two thresholds of the input on one node | not faster | changed (5.003 V): refused |
| Leak and driver as one term | the same | the same |
| The ADC without its node `q` | not possible | `ddt` needs a carrier (`E0187`) |

A threshold costs a node and a branch because `cross` and `above` read a carrier or a node (§13 rule 12).

## (2) Pads the circuit does not wire

The language has no question "is this port connected", and `E0312` refuses an unconnected one, so elaboration cannot leave
a pad out. What is clean today: a user places `std::mcu::Mcu<F, N, A, D>` with the counts of the chip it has, instead of
`GenericPackage`. 24 pads in the place of 64 about halves the time.

## (3) The general rules of the solver: a proposal, not made

1. A node with one potential contribution whose value only a crossing reads (every `Tracked` signal, in any design) is
   solved after the step from its own expression and is not an unknown of the system. Each one takes two unknowns (the
   node and its branch) out of the matrix and out of assembly, factorization, history and truncation error. The rule is
   about the shape of the equations, not about the toolkit. It changes neither the step control nor a tolerance, if the
   crossing is still located on the same value; that must be shown by the twins and the parity targets.
2. Not a solver rule, and a choice of behaviour: a param of the pad that leaves out the overcurrent watch (25 % above),
   off by default.
