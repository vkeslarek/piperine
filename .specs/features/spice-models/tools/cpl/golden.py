#!/usr/bin/env python3
"""The goldens of the coupled-loss tests (crates/piperine-parity/tests/spice/line/analytic/): the end voltages of a twin
(a 1 V source, DC and AC, behind 50 ohms on line 1's near end, 50 ohms at the other near end and at the far ends) from the exact line, at
the 31 frequencies of the twin's sweep (100 Hz to 3 GHz, logarithmic) as real and imaginary parts, and at equilibrium
(frequency 0): with g = 0 the series resistance R length with its mutual entry, else the exact two-port at s = 0.
    python3 golden.py asymmetric > cpl_mixed_ac.tsv
    python3 golden.py asymmetric_leaky > cpl_leaky_ac.tsv
    python3 golden.py asymmetric_lossy > cpl_lossy_ac.tsv
    python3 golden.py distortionless > cpl_distortionless.tsv
    python3 golden.py leaky_shared_return > cpl_leaky_shared_return.tsv
    python3 golden.py distortionless_mode > cpl_distortionless_mode.tsv
    python3 golden.py asymmetric open > cpl_open_ends.tsv       (the far ends open, the near ends as before)
With `transient`, the golden of `the_coupled_loss_transient_equals_the_exact_line` (analytic/cpl_mixed_tran.tsv): the end
voltages of the twin `coupled/pair_coupled_loss` (the `light_loss` line, the pulse of transient.py) by Fourier synthesis,
at the instants of 0.1 ns to 20 ns every 0.1 ns that lie more than 0.3 ns from every arrival of an edge of the source (an
edge start or end plus a whole number of modal delays): off the edges, where a step error of the solver is not the fit's
(measured on the prototype: fit 1.50e-5 V, residues zeroed 6.68e-4 V):
    python3 golden.py transient > cpl_mixed_tran.tsv"""
import math
import sys
import numpy as np
from exact import ExactLine, Circuit
from measure import CASES, PAIR_C, PAIR_L

# lines with a golden and no fit (the module runs them mode by mode): R = 2e7 L and G = 2e7 C, every mode distortionless
CASES = dict(CASES, distortionless=([[6.0, 1.2], [1.2, 5.0]], PAIR_L, [[2e-3, -2e-4], [-2e-4, 2.4e-3]], PAIR_C, 0.3))

START, STOP, POINTS = 100.0, 3e9, 31
NODES = ["a1", "a2", "b1", "b2"]


class Golden:
    """The rows of the golden of the AC twin of the line `name`."""

    def __init__(self, name, far=50.0):
        r, l, g, c, length = CASES[name]
        self.far = far
        self.r = np.array(r, float)
        self.g = np.array(g, float)
        self.length = length
        self.line = ExactLine(r, l, g, c, length)
        self.circuit = Circuit(len(l), far=far)

    def equilibrium(self):
        """g = 0: v_a = s - 50 i, v_b = 50 i, v_b = v_a - R length i, or no current and v = s with the far ends open; else the
        exact two-port at s = 0."""
        n = len(self.r)
        if np.any(self.g != 0.0):
            return self.chain_voltages()
        source = np.zeros(n); source[0] = 1.0
        if math.isinf(self.far):
            return np.concatenate([source, source])
        current = np.linalg.solve(100.0 * np.eye(n) + self.r * self.length, source)
        return np.concatenate([source - 50.0 * current, 50.0 * current])

    def chain_voltages(self):
        """g != 0, a singular R included: the chain matrix exp(-[[0, R], [G, 0]] length) of dv/dx = -R i, di/dx = -G v, by
        its series, takes (v_a, i_a) to (v_b, i_b); i_a = (s - v_a) / 50, i_b = v_b / 50."""
        n = len(self.r); eye = np.eye(n); zero = np.zeros((n, n))
        step = -self.length * np.block([[zero, self.r], [self.g, zero]])
        chain = term = np.eye(2 * n)
        for k in range(1, 60):
            term = term @ step / k
            chain = chain + term
        source = np.zeros(n); source[0] = 1.0
        near = chain @ np.vstack([eye, -eye / 50.0])        # (v_b, i_b) = near v_a + driven
        driven = chain @ np.concatenate([np.zeros(n), source / 50.0])
        load = np.hstack([eye, -50.0 * eye])                # v_b - 50 i_b = 0
        v_a = np.linalg.solve(load @ near, -load @ driven)
        return np.concatenate([v_a, (near @ v_a + driven)[:n]])

    def rows(self):
        yield "# frequency\tnode\treal\timaginary (frequency 0: the operating point)"
        for node, value in zip(NODES, self.equilibrium()):
            yield f"0\t{node}\t{value:.15e}\t0"
        for k in range(POINTS):
            f = START * (STOP / START) ** (k / (POINTS - 1))
            voltages = self.circuit.voltages(self.line.admittance(2j * math.pi * f))
            for node, value in zip(NODES, voltages):
                yield f"{f:.15e}\t{node}\t{value.real:.15e}\t{value.imag:.15e}"


class TransientGolden:
    """The rows of the transient golden."""

    STEP, COUNT, MARGIN = 0.1e-9, 200, 0.3e-9
    EDGES = (1.0e-9, 1.2e-9, 11.2e-9, 11.4e-9)

    def off_edges(self, time, delays):
        arrivals = [edge + k * delay for edge in self.EDGES for delay in delays for k in range(14)]
        return all(abs(time - arrival) > self.MARGIN for arrival in arrivals)

    def rows(self):
        from transient import Synthesis
        from fit import Modal
        t, v = Synthesis("light_loss").voltages()
        delays = Modal(*CASES["light_loss"]).delays
        yield "# time\tnode\tvoltage (the instants off the arrivals of the edges)"
        for k in range(1, self.COUNT + 1):
            time = k * self.STEP
            if not self.off_edges(time, delays):
                continue
            for index, node in enumerate(NODES):
                yield f"{time:.15e}\t{node}\t{np.interp(time, t, v[index]):.15e}"


if __name__ == "__main__":
    source = TransientGolden() if sys.argv[1:] == ["transient"] else Golden(
        sys.argv[1] if len(sys.argv) > 1 else "asymmetric", math.inf if sys.argv[2:] == ["open"] else 50.0)
    for row in source.rows():
        print(row)
