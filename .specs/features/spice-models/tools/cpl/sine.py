#!/usr/bin/env python3
"""The goldens of the two sine twins, whose transient starts from a nonzero operating point (fix round 4, finding 61):
ngspice's txl and cpl do not start from it (deviations TXL-3, CPL-8), so the twins are held to the line itself. The end
voltages by Fourier synthesis: the source's change from its value at t = 0, tapered to zero between 3/8 and 1/2 of the
window, through the line's two-port, plus the operating point (the exact line at s = 0, the series resistance) of the
value at t = 0. Two resolutions (2 ps over 400 ns, 1 ps over 800 ns) agree to 1e-9 V on both twins.
    python3 sine.py pair_sine > pair_sine_tran.tsv       the exact line of coupled/pair_sine (nearly lossless: the
                                                         per-mode path of the module is lossless)
    python3 sine.py single_lossy_sine > txl_sine_tran.tsv  the Padé two-port of txlsetup.c (single_lossy.msl) for
                                                         single_lossy/sine; it is 21.7 mV from the exact line there
                                                         (`python3 sine.py txl_gap`), the model's error: 18 mV an offset
                                                         (series resistance 235.29 ohm, R length 199.2; TXL-3) and 3.5 mV
                                                         at 50 MHz
Rows: time, node, voltage, at 0.1 ns to the deck's stop every 0.1 ns."""
import math
import sys
import numpy as np
from exact import ExactLine


class TxlModel:
    """The two-port of `txlsetup.c`'s lossy line as single_lossy.msl builds it: Y = sqrt(C/L) Pade_Y(s), H2 = exp(-a0)
    Pade_H(s), H3 = Y H2, each end i = Y v - e^(-sT) (H3 v_far + H2 i_far)."""

    def __init__(self, r, l, g, c, length):
        a, b = g / c, r / l
        tau = math.sqrt(l * c)
        self.root, self.delay = math.sqrt(c / l), tau * length
        self.admittance_form = self.pade(math.sqrt(a / b), self.mac(a, b))
        y1 = 0.5 * (b + a); y2 = b * a - y1 * y1; y3 = -3 * y1 * y2; y4 = -3 * y2 * y2 - 4 * y1 * y3
        y5 = -5 * y1 * y4 - 10 * y2 * y3; y6 = -10 * y3 * y3 - 15 * y2 * y4 - 6 * y1 * y5
        e = [y * tau ** (k + 1) / math.factorial(k + 1) * length for k, y in enumerate([y1, y2, y3, y4, y5, y6])]
        aa = [0.0] + [-x for x in e[1:]]
        bb = [1.0, aa[1], 0.0, 0.0, 0.0, 0.0]
        for i in range(2, 6):
            bb[i] = sum(j * aa[j] * bb[i - j] for j in range(1, i + 1)) / i
        form = self.pade(math.exp(e[0] - length * math.sqrt(r * g)), bb)
        self.propagation_form = tuple(x / tau ** k for x, k in zip(form, (1, 2, 3, 1, 2, 3)))
        self.attenuation = math.exp(-e[0])

    @staticmethod
    def mac(a, b):
        """The series of sqrt((1 + a z) / (1 + b z)), `mac` of txlsetup.c."""
        spread = 3 * b * b - 2 * a * b - a * a
        y1 = 0.5 * (a - b); y2 = 0.5 * spread * y1 / (a - b)
        y3 = ((3 * b * b + a * a) * y1 * y1 + 0.5 * spread * y2) / (a - b)
        y4 = ((3 * b * b - 3 * a * a) * y1 ** 3 + (9 * b * b + 3 * a * a) * y1 * y2 + 0.5 * spread * y3) / (a - b)
        y5 = (12 * a * a * y1 ** 4 + y1 * y1 * y2 * (18 * b * b - 18 * a * a) + (9 * b * b + 3 * a * a) * (y2 * y2 + y1 * y3)
              + (3 * b * b + a * a) * y1 * y3 + 0.5 * spread * y4) / (a - b)
        return [1.0, y1, y2 / 2, y3 / 6, y4 / 24, y5 / 120]

    @staticmethod
    def pade(limit, b):
        """The Padé [3/3] form (p1, p2, p3, q1, q2, q3) of the series b whose value at infinity is limit."""
        m = np.array([[1 - limit, b[1], b[2]], [b[1], b[2], b[3]], [b[2], b[3], b[4]]])
        p3, p2, p1 = np.linalg.solve(m, -np.array([b[3], b[4], b[5]]))
        return (p1, p2, p3, p1 + b[1], b[1] * p1 + p2 + b[2], p3 * limit)

    @staticmethod
    def value(form, s):
        p1, p2, p3, q1, q2, q3 = form
        return (s ** 3 + q1 * s ** 2 + q2 * s + q3) / (s ** 3 + p1 * s ** 2 + p2 * s + p3)

    def admittance(self, s):
        y = self.root * self.value(self.admittance_form, s)
        h2 = self.attenuation * self.value(self.propagation_form, s)
        e = np.exp(-s * self.delay)
        return np.linalg.solve(np.array([[1, h2 * e], [h2 * e, 1]]), np.array([[y, -y * h2 * e], [-y * h2 * e, y]]))


class Synthesis:
    """End voltages of a line between a source u(t) behind rs on line 0's near end, rn at the other near ends, rf at the
    far ends; the state at t = 0 is the operating point of u(0)."""

    def __init__(self, r, l, g, c, length, step, window, model=None, rs=50.0, rn=50.0, rf=50.0):
        self.exact = ExactLine(r, l, g, c, length)
        self.line = model or self.exact
        self.n = len(l)
        self.rs, self.rn, self.rf, self.step, self.window = rs, rn, rf, step, window

    def response(self, line, s):
        n = self.n
        conductance = np.diag([1 / self.rs] + [1 / self.rn] * (n - 1) + [1 / self.rf] * n)
        injection = np.zeros(2 * n); injection[0] = 1 / self.rs
        return np.linalg.solve(line.admittance(s) + conductance, injection)

    def voltages(self, source):
        count = int(round(self.window / self.step)); t = np.arange(count) * self.step
        taper = np.clip((0.5 * self.window - t) / (0.125 * self.window), 0, 1)
        spectrum = np.fft.rfft((source(t) - source(0.0)) * taper)
        frequencies = np.fft.rfftfreq(count, self.step)
        out = np.array([self.response(self.line, 2j * math.pi * max(f, 1e-3)) * x for f, x in zip(frequencies, spectrum)]).T
        operating = self.response(self.exact, 2j * math.pi * 1e-3).real * source(0.0)
        return t, np.fft.irfft(out, count, axis=1) + operating[:, None]


class SineTwin:
    """One sine twin: its line, source, nodes (near ends, then far ends) and stop time."""

    TWINS = {
        "pair_sine": (([[1e-4, 1e-4], [1e-4, 1e-4]], [[3e-7, 6e-8], [6e-8, 3e-7]], [[0, 0], [0, 0]], [[1e-10, -1e-11], [-1e-11, 1e-10]], 0.3), 200e6, ["a1", "a2", "b1", "b2"], 20e-9, False),
        "single_lossy_sine": (([[12.45]], [[8.972e-9]], [[0.0]], [[0.468e-12]], 16.0), 50e6, ["a", "b"], 60e-9, True),
    }

    def __init__(self, name):
        self.line, self.frequency, self.nodes, self.stop, self.pade_model = self.TWINS[name]

    def model(self):
        r, l, g, c, length = self.line
        return TxlModel(r[0][0], l[0][0], g[0][0], c[0][0], length) if self.pade_model else None

    def waveforms(self, step, window, model):
        source = lambda t: np.cos(2 * math.pi * self.frequency * t)
        t, v = Synthesis(*self.line, step=step, window=window, model=model).voltages(source)
        instants = np.arange(1, int(round(self.stop / 1e-10)) + 1) * 1e-10
        return instants, np.array([np.interp(instants, t, row) for row in v])

    def rows(self):
        instants, v = self.waveforms(1e-12, 800e-9, self.model())
        return [f"{time:.4e}\t{node}\t{v[k][i]:.9e}" for i, time in enumerate(instants) for k, node in enumerate(self.nodes)]


if __name__ == "__main__":
    if sys.argv[1] == "txl_gap":
        twin = SineTwin("single_lossy_sine")
        print(np.abs(twin.waveforms(1e-12, 800e-9, twin.model())[1] - twin.waveforms(1e-12, 800e-9, None)[1]).max())
    else:
        twin = SineTwin(sys.argv[1])
        print(f"# {sys.argv[1]}: time, node, voltage (sine.py)")
        print("\n".join(twin.rows()))
