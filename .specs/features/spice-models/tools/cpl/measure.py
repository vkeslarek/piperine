#!/usr/bin/env python3
"""The accuracy of the fitted setup of a coupled loss (coupled.msl, ruling (d)) on lines whose modal loss is not diagonal.
For each line: the fit the setup keeps (its extra poles in the wave band or toward the equilibrium), its reference error
(the self-check of `FittedLine` over four far ends, refused above FIT_BOUND), and in the 50 ohm circuit of the tests (1 V
behind 50 ohms into line 1's near end, 50 ohms at every other end, 100 Hz to 3 GHz in quarter decades) the largest
end-voltage error of the fit and of the same setup with every fitted residue set to zero (what a test bound must reject). Run: python3 measure.py [line ...]"""
import copy
import math
import sys
import numpy as np
from fit import FittedLine, FIT_BOUND
from exact import ExactLine, Circuit, ModalTwoPort

PAIR_L = [[3e-7, 6e-8], [6e-8, 2.5e-7]]
PAIR_C = [[1e-10, -1e-11], [-1e-11, 1.2e-10]]
HOMOGENEOUS_L = [[3e-7, 6e-8], [6e-8, 3e-7]]
NO_G = [[0.0, 0.0], [0.0, 0.0]]
TWINS_L = [[3e-7, 6e-8, 3e-8], [6e-8, 3e-7, 3e-8], [3e-8, 3e-8, 2.8e-7]]
TWINS_C = [[1e-10, -1e-11, -5e-12], [-1e-11, 1e-10, -5e-12], [-5e-12, -5e-12, 1.1e-10]]


def bundle(n, scale):
    """`n` lines, 0.3 m, `scale` times 5, 6, .. ohm/m on the diagonal of R and 1 ohm/m between lines."""
    lines = range(n)
    return ([[scale * (5.0 + i if i == j else 1.0) for j in lines] for i in lines],
            [[3e-7 if i == j else 6e-8 / abs(i - j) for j in lines] for i in lines],
            [[0.0] * n for _ in lines],
            [[1.2e-10 if i == j else -1e-11 if abs(i - j) == 1 else -1e-12 for j in lines] for i in lines], 0.3)


CASES = {
    "asymmetric": ([[5.0, 1.0], [1.0, 8.0]], PAIR_L, NO_G, PAIR_C, 0.3),
    "asymmetric_leaky": ([[5.0, 1.0], [1.0, 8.0]], PAIR_L, [[2e-3, -5e-4], [-5e-4, 1e-3]], PAIR_C, 0.3),
    "asymmetric_lossy": ([[50.0, 10.0], [10.0, 80.0]], PAIR_L, NO_G, PAIR_C, 0.3),
    "homogeneous": ([[5.0, 1.0], [1.0, 8.0]], HOMOGENEOUS_L, NO_G,
                    (np.linalg.inv(np.array(HOMOGENEOUS_L)) / (2e8 ** 2)).tolist(), 0.3),
    "three_lines": ([[4.0, 1.0, 0.5], [1.0, 6.0, 1.0], [0.5, 1.0, 9.0]],
                    [[3e-7, 6e-8, 1e-8], [6e-8, 2.5e-7, 5e-8], [1e-8, 5e-8, 2.8e-7]], [[0.0] * 3] * 3,
                    [[1e-10, -1e-11, -2e-12], [-1e-11, 1.2e-10, -1e-11], [-2e-12, -1e-11, 1.1e-10]], 0.4),
    "light_loss": ([[0.5, 0.1], [0.1, 0.8]], PAIR_L, NO_G, PAIR_C, 0.3),
    "shared_return": ([[5.0, 5.0], [5.0, 5.0]], PAIR_L, NO_G, PAIR_C, 0.3),
    "negative_mutual": ([[5.0, -1.0], [-1.0, 8.0]], PAIR_L, NO_G, PAIR_C, 0.3),
    "unequal_series": ([[5.0, 0.0], [0.0, 80.0]], PAIR_L, NO_G, PAIR_C, 0.3),
    "heavy": ([[100.0, 20.0], [20.0, 160.0]], PAIR_L, NO_G, PAIR_C, 0.3),
    "leaky_shared_return": ([[5.0, 5.0], [5.0, 5.0]], PAIR_L, [[1e-3, 0.0], [0.0, 1e-3]], PAIR_C, 0.3),
    # mode 0 distortionless (R = 2e7 L + Tv [[0, 1], [1, 2]] Tv^T, G = 2e7 C): its substitute poles inside a coupled loss
    "distortionless_mode": ([[6.0, 2.195859195463938], [2.195859195463938, 6.8181818181818175]], PAIR_L,
                            [[2e-3, -2e-4], [-2e-4, 2.4e-3]], PAIR_C, 0.3),
    "lossy_1m": ([[50.0, 10.0], [10.0, 80.0]], PAIR_L, NO_G, PAIR_C, 1.0),
    "lossy_3m": ([[50.0, 10.0], [10.0, 80.0]], PAIR_L, NO_G, PAIR_C, 3.0),
    "unequal_heavy": ([[50.0, 0.0], [0.0, 800.0]], PAIR_L, NO_G, PAIR_C, 0.3),
    # fix round 5. Finding 72: the odd mode of the first two lines has no series loss; the same with ten times the loss;
    # and a shared return whose square root of Z Y stops settling above 1e-14 at the lowest samples
    "light_mode": ([[5.0, 5.0, 5.0], [5.0, 5.0, 5.0], [5.0, 5.0, 13.0]], TWINS_L, [[0.0] * 3] * 3, TWINS_C, 0.3),
    "light_mode_heavy": ([[50.0, 50.0, 50.0], [50.0, 50.0, 50.0], [50.0, 50.0, 130.0]], TWINS_L, [[0.0] * 3] * 3, TWINS_C, 0.3),
    "low_samples": ([[1.139] * 3] * 3, [[2.363e-7, 5.936e-8, 8.191e-9], [5.936e-8, 1.663e-7, 2.749e-8], [8.191e-9, 2.749e-8, 2.684e-7]],
                    [[0.0] * 3] * 3, [[1.107e-10, -3.806e-11, -3.713e-12], [-3.806e-11, 1.563e-10, -3.156e-11],
                                      [-3.713e-12, -3.156e-11, 1.013e-10]], 0.4206),
    # finding 69: the Padé propagation of the first mode has a pole at +2.385e8 1/s
    "heavy_leak": ([[10.083, 2.414], [2.414, 3.098]], [[4.83e-7, 1.409e-7], [1.409e-7, 3.915e-7]],
                   [[93.86e-3, -24.8e-3], [-24.8e-3, 208.5e-3]], [[50.71e-12, -14.58e-12], [-14.58e-12, 62.95e-12]], 0.7947),
    # finding 74: eight lines, and the same with ten times the resistance
    "eight_lines": bundle(8, 1.0),
    "eight_lines_heavy": bundle(8, 10.0),
}
FREQUENCIES = [10 ** (2 + k * 0.25) for k in range(int((math.log10(3e9) - 2) / 0.25) + 1)] + [3e9]


class Measurement:
    """The figures of one line."""

    def __init__(self, name, frequencies=FREQUENCIES):
        self.name = name
        self.r, self.l, self.g, self.c, self.length = CASES[name]
        self.frequencies = frequencies
        self.exact = ExactLine(self.r, self.l, self.g, self.c, self.length)
        self.circuit = Circuit(len(self.l))

    def circuit_error(self, fit):
        """The largest end-voltage error of `fit` in the 50 ohm circuit [V]."""
        worst = 0.0
        for f in self.frequencies:
            s = 2j * math.pi * f
            wanted = self.circuit.voltages(self.exact.admittance(s))
            got = self.circuit.voltages(ModalTwoPort.admittance(fit.modal.inverse_modes, *fit.parts(s)))
            worst = max(worst, np.abs(got - wanted).max())
        return worst

    @staticmethod
    def zeroed(fit):
        """`fit` with every fitted residue zero: the constants, the delays and the poles alone."""
        bare = copy.deepcopy(fit)
        terms = [term for row in bare.admittance for term in row]
        for family in (bare.propagation, bare.current_propagation):
            terms += [term for mode in family for row in mode for term in row]
        for term in terms:
            term.residues = np.zeros(len(term.residues))
        return bare

    def report(self):
        try:
            line = FittedLine(self.r, self.l, self.g, self.c, self.length)
        except ValueError as refusal:
            print(f"{self.name:18s} refused: {refusal}")
            return None
        fit = line.fit
        error, bare = self.circuit_error(fit), self.circuit_error(self.zeroed(fit))
        print(f"{self.name:18s} {'equilibrium' if fit.low else 'wave       '} fit  reference {line.reference_error:.2e} V  "
              f"circuit {error:.2e} V  residues zeroed {bare:.2e} V")
        return line, error, bare


if __name__ == "__main__":
    print(f"FIT_BOUND {FIT_BOUND:.0e} V")
    for name in (sys.argv[1:] or CASES):
        Measurement(name).report()
