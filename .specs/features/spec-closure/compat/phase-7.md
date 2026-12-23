# Compatibility notes of phase 7

One entry per lane: what changed for a program accepted before, what was re-pinned and why. Rows of `compat_ledger.tsv` name the
pinning test.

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
