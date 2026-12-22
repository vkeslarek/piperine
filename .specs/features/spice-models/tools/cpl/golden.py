#!/usr/bin/env python3
"""The golden of `the_coupled_loss_equals_the_exact_line` (crates/piperine-parity/tests/spice/line/analytic/
cpl_mixed_ac.tsv): the end voltages of the twin `cpl_mixed_ac` (the `asymmetric` line of measure.py, a 1 V source behind
50 ohms on line 0's near end, 50 ohms at the other ends) from the exact line, at the 31 frequencies of the twin's sweep
(100 Hz to 3 GHz, logarithmic) as real and imaginary parts, and at equilibrium, where the line is its series resistance
R length. Run: python3 golden.py > <the tsv>.

With `transient`, the golden of `the_coupled_loss_transient_equals_the_exact_line` (analytic/cpl_mixed_tran.tsv): the end
voltages of the twin `coupled/pair_coupled_loss` (the `light_loss` line, the pulse of transient.py) by Fourier synthesis,
every 0.1 ns from 0.1 to 20 ns. Run: python3 golden.py transient > <the tsv>"""
import sys
import math
import numpy as np
from exact import ExactLine, Circuit
from measure import CASES

START, STOP, POINTS = 100.0, 3e9, 31
NODES = ["a1", "a2", "b1", "b2"]


class Golden:
    """The rows of the golden."""

    def __init__(self, name):
        r, l, g, c, length = CASES[name]
        self.r = np.array(r, float)
        self.length = length
        self.line = ExactLine(r, l, g, c, length)
        self.circuit = Circuit(len(l))

    def equilibrium(self):
        """v_a = s - 50 i, v_b = 50 i, v_b = v_a - R length i."""
        n = len(self.r)
        source = np.zeros(n); source[0] = 1.0
        current = np.linalg.solve(100.0 * np.eye(n) + self.r * self.length, source)
        return np.concatenate([source - 50.0 * current, 50.0 * current])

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

    STEP, COUNT = 0.1e-9, 200

    def rows(self):
        from transient import Synthesis
        t, v = Synthesis("light_loss").voltages()
        yield "# time\tnode\tvoltage"
        for k in range(1, self.COUNT + 1):
            time = k * self.STEP
            for index, node in enumerate(NODES):
                yield f"{time:.15e}\t{node}\t{np.interp(time, t, v[index]):.15e}"


if __name__ == "__main__":
    source = TransientGolden() if sys.argv[1:] == ["transient"] else Golden("asymmetric")
    for row in source.rows():
        print(row)
