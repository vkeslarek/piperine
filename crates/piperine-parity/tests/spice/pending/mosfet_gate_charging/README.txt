The twin of the gate charging of the MOS transistors' Meyer capacitances, kept for when need SC21 of
.specs/features/spice-models/tasks.md is met (the value of an analog expression at the previous accepted time point). No test
runs this directory: it holds no matrix.toml. It fails today (T68, spike.md R4): ngspice-47's level 1 integrates the average
of the capacitance at two accepted points, and `c * ddt(v)` does not; the comparison starts at 4 ns, after the RC start (the
~4 ns time constant of 100 Ohm against the gate charge) and no later, so that nothing is fitted.
