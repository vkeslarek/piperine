#!/usr/bin/env python3
"""The oracle: the exact admittance matrix of N coupled lossy lines (numpy eigen-decomposition of Z(s) Y(s)), and the
two-port of the modal approximation, each in a circuit of a source behind `near` ohms on line 0's near end, `near` ohms at
the other near ends and `far` ohms at the far ones."""
import numpy as np


class ExactLine:
    """Y = [[Yc coth, -Yc csch], [-Yc csch, Yc coth]] in physical coordinates, Yc = Z^-1 Gamma."""

    def __init__(self, r, l, g, c, length):
        self.r, self.l, self.g, self.c = (np.array(x, float) for x in (r, l, g, c))
        self.length = length

    def admittance(self, s):
        z = self.r + s * self.l
        y = self.g + s * self.c
        w, v = np.linalg.eig(z @ y)
        gamma = np.sqrt(w.astype(complex))
        gamma = np.where(gamma.real < 0, -gamma, gamma)
        vi = np.linalg.inv(v)
        yc = np.linalg.inv(z) @ v @ np.diag(gamma) @ vi
        coth = v @ np.diag(1 / np.tanh(gamma * self.length)) @ vi
        csch = v @ np.diag(1 / np.sinh(gamma * self.length)) @ vi
        return np.block([[yc @ coth, -yc @ csch], [-yc @ csch, yc @ coth]])


class Circuit:
    """The end voltages of a line admittance between a 1 V source behind `near` ohms on line 0's near end, `near` ohms on
    every other near end and `far` ohms on every far end (`math.inf`: open)."""

    def __init__(self, n, near=50.0, far=50.0):
        self.n = n
        self.conductance = np.diag([1 / near] * n + [1 / far] * n)
        self.injection = np.concatenate([[1 / near], np.zeros(2 * n - 1)])

    def voltages(self, admittance):
        return np.linalg.solve(admittance + self.conductance, self.injection)


class ModalTwoPort:
    """The physical admittance of the modal equations im1 + H im2 = Yc vm1 - Yc P vm2 (and the same from the far end)."""

    @staticmethod
    def admittance(inverse_modes, yc, p, h):
        n = len(yc); eye = np.eye(n); zero = np.zeros((n, n))
        modal = np.linalg.solve(np.block([[eye, h], [h, eye]]), np.block([[yc, -yc @ p], [-yc @ p, yc]]))
        t = np.block([[inverse_modes, zero], [zero, inverse_modes]])
        return t.T @ modal @ t
