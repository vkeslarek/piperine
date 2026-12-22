#!/usr/bin/env python3
"""The stability check of coupled.msl and what it does not cover (fix round 4b, finding 59, deviation CPL-9), on the lines
of measure.py. For each line the setup accepts: the turn of the check in each reference circuit (50 ohm, open, shorted,
5 pF far ends), and where the fitted line is not passive, the least eigenvalue of the Hermitian part of its even
admittance Ye = (I + H)^-1 Yc (I - P) [S] and of its odd impedance Zo = (I + P)^-1 Yc^-1 (I - H) [ohm], in the
coordinates of the lines: a passive two-port has neither negative.
    python3 stability.py [line ...]
    python3 stability.py --run 2e-3 asymmetric asymmetric:0.9 asymmetric:1.1
`--run <seconds>` then solves each reference circuit in time (line_transient.c, compiled into a scratch directory): line 1
driven by 1 V for the first twentieth of the run, the largest end voltage of each twentieth printed. `line:x` moves the
admittance of the fit at s = 0 down by x times its least eigenvalue there, through the residue of the slowest pole:
a constructed fit, stable below 1 and with a natural frequency of positive real part above, where the check must fail."""
import copy
import os
import subprocess
import sys
import tempfile
import numpy as np
import fit as setup
from measure import CASES


class Passivity:
    """The least eigenvalues of the Hermitian parts of Ye and Zo over the band of the fit and three decades below it."""

    POINTS = 1200

    def __init__(self, fit):
        self.fit = fit
        self.frequencies = np.logspace(np.log10(fit.frequencies[0] / 1e3), np.log10(fit.frequencies[-1]), self.POINTS)

    def parts(self, w):
        yc, p, h = self.fit.parts(1j * w)
        eye = np.eye(len(yc)); modes, inverse = self.fit.modal.modes, self.fit.modal.inverse_modes
        yield inverse.T @ np.linalg.solve(eye + h, yc @ (eye - p)) @ inverse
        yield modes @ np.linalg.solve(eye + p, np.linalg.solve(yc, eye - h)) @ modes.T

    def report(self):
        rows = [[], []]
        for w in self.frequencies:
            for row, matrix in zip(rows, self.parts(w)):
                least = np.linalg.eigvalsh((matrix + matrix.conj().T) / 2).min()
                row.append((least / np.abs(matrix).max(), least, w / (2 * np.pi)))
        for name, unit, row in zip(("Ye", "Zo"), ("S", "ohm"), rows):
            negative = [entry for entry in row if entry[0] < -1e-10]
            if not negative:
                print(f"   {name} passive")
                continue
            relative, absolute = min(negative), min(negative, key=lambda entry: entry[1])
            print(f"   {name} least eigenvalue: relative {relative[0]:+.1e} ({relative[1]:+.1e} {unit} at {relative[2]:.1e} Hz), "
                  f"absolute {absolute[1]:+.1e} {unit} at {absolute[2]:.1e} Hz, negative up to {negative[-1][2]:.1e} Hz")


class TimeRun:
    """The reference circuits of a fit in time."""

    STEPS_PER_DELAY = 10

    def __init__(self, fit, duration, program):
        self.fit, self.duration, self.program = fit, duration, program

    @staticmethod
    def function(entries):
        poles = entries[0][0].basis.terms
        out = [len(poles)] + [x for kind, a, b in poles for x in (a, b if kind == "pair" else 0.0)]
        for term in (term for row in entries for term in row):
            out.append(term.constant); at = 0
            for kind, _, _ in poles:
                out += [term.residues[at], term.residues[at + 1] if kind == "pair" else 0.0]
                at += 2 if kind == "pair" else 1
        return out

    def input(self, load):
        modal = self.fit.modal; step = min(modal.delays) / self.STEPS_PER_DELAY; steps = int(self.duration / step)
        out = [modal.n, step, steps, load, steps // 20]
        out += list((modal.modes.T @ modal.modes).ravel()) + list(modal.modes.ravel()) + [round(t / step) for t in modal.delays]
        for family in [self.fit.admittance] + list(self.fit.propagation) + list(self.fit.current_propagation):
            out += self.function(family)
        return " ".join(repr(float(x)) for x in out)

    def report(self):
        for index, load in enumerate(setup.ReferenceCircuit.LOADS):
            done = subprocess.run([self.program], input=self.input(index), capture_output=True, text=True, check=True)
            print(f"   {load:10s} {done.stdout.strip()}", flush=True)


class Moved:
    """A fit whose admittance at s = 0 is moved down by `scale` times its least eigenvalue."""

    @staticmethod
    def of(fit, scale):
        moved = copy.deepcopy(fit)
        amount = scale * np.linalg.eigvals(np.array([[t.at_zero() for t in row] for row in fit.admittance])).real.min()
        for j in range(fit.modal.n):
            term = moved.admittance[j][j]; at = 0; places = []
            for kind, a, _ in term.basis.terms:
                if kind == "real":
                    places.append((abs(a), at, a))
                at += 2 if kind == "pair" else 1
            _, at, pole = min(places)
            term.residues = np.array(term.residues, float)
            term.residues[at] += amount * pole
        return moved


if __name__ == "__main__":
    arguments, duration = sys.argv[1:], None
    if arguments[:1] == ["--run"]:
        duration, arguments = float(arguments[1]), arguments[2:]
    with tempfile.TemporaryDirectory() as scratch:
        program = os.path.join(scratch, "line_transient")
        if duration:
            source = os.path.join(os.path.dirname(os.path.abspath(__file__)), "line_transient.c")
            subprocess.run(["cc", "-O2", "-o", program, source, "-lm"], check=True)
        for name in arguments or CASES:
            label, _, scale = name.partition(":")
            try:
                kept = setup.FittedLine(*CASES[label]).fit
            except ValueError as refusal:
                print(f"{name}: refused: {refusal}")
                continue
            kept = Moved.of(kept, float(scale)) if scale else kept
            check = setup.Stability(kept); failed = check.unstable_load(); details = check.details
            print(f"{name}: {'NOT SHOWN STABLE: ' + failed if failed else 'stable'}; {details['points']} points, r(0) "
                  f"{' '.join(f'{x:.1e}' for x in details['at_zero'])}, turns {np.round(details['turned'] / (2 * np.pi), 4)}, "
                  f"largest step {details['largest_step'].max():.2f} rad, settled within {details['unsettled'].max():.2f}", flush=True)
            Passivity(kept).report()
            if duration:
                TimeRun(kept, duration, program).report()
