#!/usr/bin/env python3
"""The exact transient of a coupled-line deck's circuit by Fourier synthesis: a 1 V pulse (td 1 ns, rise and fall 0.2 ns,
width 10 ns) behind 50 ohms on line 0's near end, 50 ohms at the other ends, the line exact (exact.py). Compares an
ngspice `wrdata` file of the deck (columns: time, v(a1), time, v(b1), time, v(a2), time, v(b2)). Run:
python3 transient.py light_loss <wrdata file of the light_loss deck>"""
import math
import sys
import numpy as np
from exact import ExactLine, Circuit
from measure import CASES


class Synthesis:
    """End voltages of the circuit in time, from the exact admittance at the frequencies of a long window."""

    STEP = 1e-12
    WINDOW = 400e-9

    def __init__(self, name):
        r, l, g, c, length = CASES[name]
        self.n = len(l)
        self.line = ExactLine(r, l, g, c, length)
        self.circuit = Circuit(self.n)

    def pulse(self, t):
        rise, width, delay = 0.2e-9, 10e-9, 1e-9
        return np.clip((t - delay) / rise, 0, 1) - np.clip((t - delay - rise - width) / rise, 0, 1)

    def voltages(self):
        count = int(self.WINDOW / self.STEP)
        t = np.arange(count) * self.STEP
        spectrum = np.fft.rfft(self.pulse(t))
        frequencies = np.fft.rfftfreq(count, self.STEP)
        out = np.zeros((2 * self.n, len(frequencies)), complex)
        for index, f in enumerate(frequencies):
            s = 2j * math.pi * max(f, 1.0)
            out[:, index] = self.circuit.voltages(self.line.admittance(s)) * spectrum[index]
        return t, np.fft.irfft(out, count, axis=1)


if __name__ == "__main__":
    name, path = sys.argv[1], sys.argv[2]
    t, v = Synthesis(name).voltages()
    data = np.loadtxt(path)
    times = data[:, 0]
    names = ["v(a1)", "v(a2)", "v(b1)", "v(b2)"]   # circuit order: near ends, then far ends
    columns = {"v(a1)": 1, "v(b1)": 3, "v(a2)": 5, "v(b2)": 7}
    for index, node in enumerate(names):
        exact = np.interp(times, t, v[index])
        error = np.abs(data[:, columns[node]] - exact)
        print(f"{node}: max |ngspice - exact| = {error.max():.3e} V at {times[error.argmax()]:.3e} s, peak {np.abs(exact).max():.3f} V")
