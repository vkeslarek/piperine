#!/usr/bin/env python3
"""The accuracy of the general CPL setup: the largest end-voltage error, relative to the largest end voltage, against the
exact line in the 50 ohm circuit, over 100 Hz to 3 GHz, on six lines whose modal loss is not diagonal (and the check that
the modal path of a diagonal loss is the TXL one is the MSL tests'). Run: python3 measure.py"""
import math
import sys
import numpy as np
from fit import CoupledFit
from exact import ExactLine, Circuit, ModalTwoPort

PAIR_L = [[3e-7, 6e-8], [6e-8, 2.5e-7]]
PAIR_C = [[1e-10, -1e-11], [-1e-11, 1.2e-10]]
HOMOGENEOUS_L = [[3e-7, 6e-8], [6e-8, 3e-7]]
CASES = {
    "asymmetric": ([[5.0, 1.0], [1.0, 8.0]], PAIR_L, [[0.0, 0.0], [0.0, 0.0]], PAIR_C, 0.3),
    "asymmetric_leaky": ([[5.0, 1.0], [1.0, 8.0]], PAIR_L, [[2e-3, -5e-4], [-5e-4, 1e-3]], PAIR_C, 0.3),
    "asymmetric_lossy": ([[50.0, 10.0], [10.0, 80.0]], PAIR_L, [[0.0, 0.0], [0.0, 0.0]], PAIR_C, 0.3),
    "homogeneous": ([[5.0, 1.0], [1.0, 8.0]], HOMOGENEOUS_L, [[0.0, 0.0], [0.0, 0.0]],
                    (np.linalg.inv(np.array(HOMOGENEOUS_L)) / (2e8 ** 2)).tolist(), 0.3),
    "three_lines": ([[4.0, 1.0, 0.5], [1.0, 6.0, 1.0], [0.5, 1.0, 9.0]],
                    [[3e-7, 6e-8, 1e-8], [6e-8, 2.5e-7, 5e-8], [1e-8, 5e-8, 2.8e-7]], [[0.0] * 3] * 3,
                    [[1e-10, -1e-11, -2e-12], [-1e-11, 1.2e-10, -1e-11], [-2e-12, -1e-11, 1.1e-10]], 0.4),
    "light_loss": ([[0.5, 0.1], [0.1, 0.8]], PAIR_L, [[0.0, 0.0], [0.0, 0.0]], PAIR_C, 0.3),
}
FREQUENCIES = [10 ** (2 + k * 0.25) for k in range(int((math.log10(3e9) - 2) / 0.25) + 1)] + [3e9]


def measure(name, report=True):
    r, l, g, c, length = CASES[name]
    fit = CoupledFit(r, l, g, c, length)
    exact = ExactLine(r, l, g, c, length)
    n = len(l)
    circuit = Circuit(n)
    worst = (0.0, 0.0)
    absolute = 0.0
    for f in FREQUENCIES:
        s = 2j * math.pi * f
        wanted = circuit.voltages(exact.admittance(s))
        got = circuit.voltages(ModalTwoPort.admittance(fit.modal.inverse_modes, *fit.parts(s)))
        error = np.abs(got - wanted).max() / np.abs(wanted).max()
        absolute = max(absolute, np.abs(got - wanted).max())
        worst = max(worst, (error, f))
    if report:
        print(f"{name:18s} worst {worst[0]:.2e} of the largest end voltage at {worst[1]:.3g} Hz, "
              f"{absolute:.2e} V for the 1 V source (band {len(fit.frequencies)} samples)")
    return worst + (absolute,)


if __name__ == "__main__":
    for name in (sys.argv[1:] or CASES):
        measure(name)
