#!/usr/bin/env python3
"""The setup of `CoupledTransmissionLines` (std/spice/line/coupled.msl) when the modal R or G is not diagonal, written with
the operations the MSL port uses: Jacobi rotations for the symmetric matrices, Denman-Beavers for the complex matrix square
root, scaling and squaring for the matrix exponential, Gauss-Jordan for the inverses, and, for the residues, constrained
least squares by elimination of the constraints and Householder QR. numpy is only the array container here; the oracle in `exact.py` is independent. Two differences from the MSL remain, both
stated: `eigh` stands in for ngspice's Jacobi rotations (the MSL stops them at an off-diagonal entry of 1e-8 of the
diagonal, so for N >= 3 the MSL's voltage modes and equilibrium terms are exact to about 1e-8 relative where `eigh` is
exact to rounding), and `np.roots` of the Padé denominator stands in for `txlsetup.c`'s cubic (the poles agree to 1e-11
relative or better on the ten modes of measure.py).

The approximation of the line in modal coordinates (vm = Tv^-1 v, im = Tv^T i): at each end
    im1 = Yc(s) [vm1 - sum_m e^(-s T_m) P_m(s) vm2] - sum_m e^(-s T_m) H_m(s) im2
with every entry of Yc, P_m, H_m a constant plus residues at fixed poles:
  - Yc(j, k): the poles of every mode's TXL admittance fit; constant: the value at infinite frequency, sqrt(Cm/Lm) on
    the diagonal and 0 off it.
  - P_m(j, k), H_m(j, k): the poles of mode m's TXL propagation fit; constant: row m of exp(E0), E0 the first-order
    attenuation (the TXL attenuation exp(-a0) for a mode alone).
The residues are fitted by least squares to the exact Yc = Z^-1 sqrt(ZY), P = exp(-sqrt(ZY) l), H = Z^-1 P Z sampled on
a logarithmic band, under exact constraints at s = 0: every family's value (Y0, P0, H0 from R and G), and the slope of H
that makes the DC two-port the line's (the identity Yc (I + P) Zd = I - H, Zd = g(ZY) Z, g(x) = tanh(sqrt(x) l/2)/sqrt(x)).
"""
import math
import numpy as np

LEAST_RESISTANCE = 1.0e-4
SAMPLE_COUNT = 81
BAND_BELOW = 1.0e3      # the band starts this factor below the slowest pole
BAND_ABOVE = 1.0e3      # and ends this factor above the fastest
CLUSTER_TOLERANCE = 1.0e-9
EXTRA_POLE_FACTORS = (0.5, 1.5, 4.0)   # coupled.msl: the extra real poles of a mode, times its fastest pole's modulus
REFERENCE_RESISTANCE = 50.0            # coupled.msl: the terminations of the reference circuit of the self-check
FIT_BOUND = 1.0e-2                     # coupled.msl: the largest end-voltage error of the reference circuit accepted [V]
SINGULAR_PIVOT = 1.0e-300   # coupled.msl: below it a complex matrix is singular
ROOT_STEPS = 100            # coupled.msl: the most Denman-Beavers steps
ROOT_TOLERANCE = 1.0e-14    # coupled.msl: the relative change that ends them
DEFINITE_TOLERANCE = 1.0e-12 # coupled.msl: R singular below it (a leaky line), G indefinite below minus it
SMALL_ATTENUATION = 1.0e-4  # coupled.msl: below this sqrt(mu) l the ratio is read from its series


class Complex:
    """Complex matrix operations as the MSL port writes them."""

    @staticmethod
    def inverse(a):
        n = len(a)
        m = np.concatenate([a.astype(complex), np.eye(n, dtype=complex)], axis=1)
        for i in range(n):
            p = i + int(np.argmax(np.abs(m[i:, i])))
            if abs(m[p, i]) < SINGULAR_PIVOT:
                raise ValueError("singular")
            m[[i, p]] = m[[p, i]]
            m[i] = m[i] / m[i, i]
            for j in range(n):
                if j != i:
                    m[j] = m[j] - m[j, i] * m[i]
        return m[:, n:]

    @staticmethod
    def norm(a):
        return max(np.abs(a).sum(axis=1))

    @staticmethod
    def square_root(a):
        """Principal square root by the coupled form of Denman-Beavers (Y <- (Y + Z^-1)/2, Z <- (Z + Y^-1)/2), after
        rotating the spectrum to the right half plane by the angle of the trace; as `complex_square_root` of coupled.msl,
        a relative change under ROOT_TOLERANCE ends it and an iteration that has not settled after ROOT_STEPS fails."""
        n = len(a)
        angle = np.angle(np.trace(a))
        rotation = np.exp(-1j * angle)
        y = a * rotation
        z = np.eye(n, dtype=complex)
        converged = False
        for _ in range(ROOT_STEPS):
            yi = Complex.inverse(y)
            zi = Complex.inverse(z)
            y_next = 0.5 * (y + zi)
            z_next = 0.5 * (z + yi)
            converged = Complex.norm(y_next - y) <= ROOT_TOLERANCE * Complex.norm(y_next)
            y, z = y_next, z_next
            if converged:
                break
        if not converged:
            raise ValueError("cpl: the square root of Z Y does not converge during setup of CPL")
        root = y * np.exp(0.5j * angle)
        if np.trace(root).real < 0.0:
            root = -root
        return root

    @staticmethod
    def exponential(a):
        n = len(a)
        squarings = 0
        norm = Complex.norm(a)
        while norm > 0.5:
            norm *= 0.5
            squarings += 1
        x = a / (2.0 ** squarings)
        result = np.eye(n, dtype=complex)
        term = np.eye(n, dtype=complex)
        for k in range(1, 18):
            term = term @ x / k
            result = result + term
        for _ in range(squarings):
            result = result @ result
        return result


class Modal:
    """The voltage modes and the modal per-length matrices."""

    def __init__(self, r, l, g, c, length):
        r = np.array(r, float).copy()
        for i in range(len(r)):
            r[i, i] = max(r[i, i], LEAST_RESISTANCE)
        self.physical_resistance = r
        w, u = np.linalg.eigh(c)
        root = u @ np.diag(np.sqrt(w)) @ u.T
        inverse_root = u @ np.diag(1 / np.sqrt(w)) @ u.T
        _, v = np.linalg.eigh(root @ l @ root)
        tv = inverse_root @ v
        tv = tv / np.linalg.norm(tv, axis=0)
        ti = np.linalg.inv(tv)
        self.n = len(l)
        self.length = length
        self.modes = tv
        self.inverse_modes = ti
        self.r = ti @ r @ ti.T
        self.l = ti @ np.array(l, float) @ ti.T
        self.g = tv.T @ np.array(g, float) @ tv
        self.c = tv.T @ np.array(c, float) @ tv
        self.inductance = np.diag(np.diag(self.l))
        self.capacitance = np.diag(np.diag(self.c))
        self.speeds = np.diag(self.l) * np.diag(self.c)
        self.delays = np.sqrt(self.speeds) * length

    def diagonal(self, tolerance=1e-6):
        def off(m):
            largest = np.abs(m).max()
            return all(abs(m[i, j]) <= tolerance * largest for i in range(self.n) for j in range(self.n) if i != j)
        return off(self.r) and off(self.g)

    def exact(self, s):
        """Yc, P, H of the line at complex frequency s (modal coordinates)."""
        z = self.r + s * self.inductance
        y = self.g + s * self.capacitance
        gamma = Complex.square_root(z @ y)
        zi = Complex.inverse(z)
        propagation = Complex.exponential(-gamma * self.length)
        return zi @ gamma, propagation, zi @ propagation @ z


class ScalarLine:
    """The TXL Padé fits of one mode alone (txlsetup.c), as the poles they give: what `admittance_term` and
    `propagation_term` of single_lossy.msl compute."""

    ORDER = 8

    def __init__(self, r, l, g, c, length):
        self.admittance_poles = self.poles(self.pade(self.admittance_series(r, l, g, c), math.sqrt(g / r)))
        self.propagation_poles = self.poles(self.pade(self.propagation_series(r, l, g, c, length),
                                                      math.exp(-length * math.sqrt(r * g))))

    def series_sqrt(self, a):
        s = [math.sqrt(a[0])] + [0.0] * (self.ORDER - 1)
        for k in range(1, self.ORDER):
            s[k] = (a[k] - sum(s[i] * s[k - i] for i in range(1, k))) / (2 * s[0])
        return s

    def series_product(self, a, b):
        return [sum(a[i] * b[k - i] for i in range(k + 1)) for k in range(self.ORDER)]

    def series_inverse(self, a):
        b = [1 / a[0]] + [0.0] * (self.ORDER - 1)
        for k in range(1, self.ORDER):
            b[k] = -sum(a[i] * b[k - i] for i in range(1, k + 1)) / a[0]
        return b

    def admittance_series(self, r, l, g, c):
        pad = [0.0] * (self.ORDER - 2)
        return self.series_sqrt(self.series_product([c, g] + pad, self.series_inverse([l, r] + pad)))

    def propagation_series(self, r, l, g, c, length):
        pad = [0.0] * (self.ORDER - 2)
        root = self.series_sqrt(self.series_product([c, g] + pad, [l, r] + pad))
        exponent = [-length * root[k + 1] for k in range(self.ORDER - 1)] + [0.0]
        b = [math.exp(exponent[0])] + [0.0] * (self.ORDER - 1)
        for k in range(1, self.ORDER):
            b[k] = sum(i * exponent[i] * b[k - i] for i in range(1, k + 1)) / k
        return b

    def pade(self, h, limit):
        b = [x / h[0] for x in h]
        a = np.array([[1 - limit / h[0], b[1], b[2]], [b[1], b[2], b[3]], [b[2], b[3], b[4]]])
        p3, p2, p1 = np.linalg.solve(a, -np.array([b[3], b[4], b[5]]))
        return p1, p2, p3

    def poles(self, coefficients):
        p1, p2, p3 = coefficients
        return np.roots([1.0, p1, p2, p3])


class Basis:
    """The real basis of the residues at a set of poles: a real pole x gives 1/(s - x); a pair a +- jb gives
    2(s - a)/((s - a)^2 + b^2) and -2b/((s - a)^2 + b^2) (`pair_section` of pade.msl reads the residue c2 + j c3)."""

    def __init__(self, poles):
        self.terms = []
        taken = set()
        for i, x in enumerate(poles):
            if i in taken:
                continue
            if abs(x.imag) <= 1e-9 * abs(x):
                self.terms.append(("real", x.real, 0.0))
            else:
                j = min((k for k in range(len(poles)) if k != i and k not in taken),
                        key=lambda k: abs(poles[k] - np.conj(x)))
                taken.add(j)
                self.terms.append(("pair", x.real, abs(x.imag)))

    def size(self):
        return sum(1 if t[0] == "real" else 2 for t in self.terms)

    def values(self, s):
        out = []
        for kind, a, b in self.terms:
            if kind == "real":
                out.append(1 / (s - a))
            else:
                d = (s - a) ** 2 + b * b
                out.append(2 * (s - a) / d)
                out.append(-2 * b / d)
        return out

    def derivatives_at_zero(self):
        out = []
        for kind, a, b in self.terms:
            if kind == "real":
                out.append(-1 / (a * a))
            else:
                d = a * a + b * b
                # d/ds of 2(s-a)/((s-a)^2+b^2) at 0, and of -2b/((s-a)^2+b^2)
                out.append(2 / d - 2 * (-a) * 2 * (-a) / (d * d))
                out.append(-2 * b * (-2 * (-a)) / (d * d))
        return out


class LeastSquares:
    """min |A x - b| subject to C x = d (at most two constraints), factored once for many right-hand sides, as
    `ConstrainedLeastSquares` of coupled.msl does: the constraints reduced by Gauss-Jordan with the largest free entry
    as pivot (the row operations kept to replay on d), their pivots eliminated from A, the rest by Householder QR on
    columns scaled to a largest entry of 1; a column whose reflected diagonal is below RANK_TOLERANCE is left at zero."""

    RANK_TOLERANCE = 1e-10

    def __init__(self, a, c):
        a = np.array(a, float); c = np.array(c, float)
        self.equations = a
        m, n = a.shape
        p = len(c)
        transform = np.eye(p)
        free = list(range(n)); pivots = []
        for row in range(p):
            col = max(free, key=lambda k: abs(c[row, k]))
            factor = c[row, col]
            c[row] /= factor; transform[row] /= factor
            for other in range(p):
                if other != row:
                    f = c[other, col]
                    c[other] -= f * c[row]; transform[other] -= f * transform[row]
            free.remove(col); pivots.append(col)
        self.constraints, self.transform, self.free, self.pivots = c, transform, free, pivots
        reduced = np.zeros((m, len(free)))
        for i, k in enumerate(free):
            reduced[:, i] = a[:, k] - sum(a[:, col] * c[row, k] for row, col in enumerate(pivots))
        largest = [np.abs(reduced[:, i]).max() for i in range(len(free))]
        self.scales = np.array([x if x > 0.0 else 1.0 for x in largest])   # coupled.msl: a zero column is not scaled
        reduced = reduced / self.scales
        self.vectors = []
        self.kept = []
        for j in range(len(free)):
            x = reduced[j:, j].copy()
            norm = np.linalg.norm(x)
            if norm <= self.RANK_TOLERANCE:
                self.vectors.append(None); self.kept.append(False); continue
            alpha = -norm if x[0] >= 0 else norm
            v = x; v[0] -= alpha
            vn = v @ v
            reduced[j:, j:] -= np.outer(v, 2 * (v @ reduced[j:, j:]) / vn)
            self.vectors.append((v, vn)); self.kept.append(abs(reduced[j, j]) > self.RANK_TOLERANCE)
        self.reduced = reduced

    def solve(self, b, d):
        b = np.array(b, float); d = self.transform @ np.array(d, float)
        rhs = b - sum(self.equations[:, col] * d[row] for row, col in enumerate(self.pivots))
        for j, entry in enumerate(self.vectors):
            if entry is not None:
                v, vn = entry
                rhs[j:] -= v * 2 * (v @ rhs[j:]) / vn
        count = len(self.free)
        y = np.zeros(count)
        for i in range(count - 1, -1, -1):
            if self.kept[i]:
                y[i] = (rhs[i] - self.reduced[i, i + 1:count] @ y[i + 1:]) / self.reduced[i, i]
        y = y / self.scales
        x = np.zeros(self.equations.shape[1])
        for i, k in enumerate(self.free):
            x[k] = y[i]
        for row, col in enumerate(self.pivots):
            x[col] = d[row] - sum(self.constraints[row, k] * x[k] for k in self.free)
        return x


class Term:
    """One entry: constant + residues at the basis of its poles."""

    def __init__(self, constant, basis, residues):
        self.constant = constant
        self.basis = basis
        self.residues = residues

    def value(self, s):
        return self.constant + sum(r * v for r, v in zip(self.residues, self.basis.values(s)))

    def at_zero(self):
        return self.value(0.0).real

    def slope_at_zero(self):
        return sum(r * v for r, v in zip(self.residues, self.basis.derivatives_at_zero()))


class CoupledFit:
    """The general setup: the fitted Yc, P_m, H_m."""

    def __init__(self, r, l, g, c, length, extra=False):
        self.modal = m = Modal(r, l, g, c, length)
        n = m.n
        self.extra = extra
        self.refuse_indefinite_conductance(np.array(g, float))
        self.scalars = [ScalarLine(m.r[k, k], m.inductance[k, k], m.g[k, k], m.capacitance[k, k], length) for k in range(n)]
        admittance_poles = [sc.admittance_poles for sc in self.scalars]
        propagation_poles = [sc.propagation_poles for sc in self.scalars]
        if extra:
            # three more real poles per mode in both families, at EXTRA_POLE_FACTORS times the mode's fastest pole
            admittance_poles += [self.extra_poles(sc.admittance_poles) for sc in self.scalars]
            propagation_poles = [np.concatenate([poles, self.extra_poles(poles)]) for poles in propagation_poles]
        self.admittance_basis = Basis(np.concatenate(admittance_poles))
        self.propagation_bases = [Basis(poles) for poles in propagation_poles]
        self.frequencies = self.band()
        self.samples = [m.exact(1j * w) for w in self.frequencies]
        self.limits()
        self.constants()
        self.fit_admittance()
        self.fit_propagation()
        self.fit_current_propagation()

    def refuse_indefinite_conductance(self, g):
        """coupled.msl `refuse_indefinite_conductance`, at the same place: where the modal G couples the modes, before any
        mode is set up, the eigenvalues of the physical G below -DEFINITE_TOLERANCE of the largest refuse the line."""
        m = self.modal
        largest = np.abs(m.g).max()
        coupled = any(abs(m.g[i, j]) > 1e-6 * largest for i in range(m.n) for j in range(m.n) if i != j)
        values = np.linalg.eigvalsh(g)
        if coupled and min(values) < -DEFINITE_TOLERANCE * max(abs(values)):
            raise ValueError("cpl: the conductance matrix of the multiconductor system is not positive semidefinite")

    @staticmethod
    def extra_poles(poles):
        fastest = max(abs(p) for p in poles)
        return np.array([-factor * fastest + 0j for factor in EXTRA_POLE_FACTORS])

    def band(self):
        poles = np.concatenate([sc.admittance_poles for sc in self.scalars] + [sc.propagation_poles for sc in self.scalars])
        low = min(abs(p) for p in poles) / BAND_BELOW
        high = max(abs(p) for p in poles) * BAND_ABOVE
        return [low * (high / low) ** (k / (SAMPLE_COUNT - 1)) for k in range(SAMPLE_COUNT)]

    def limits(self):
        m = self.modal; n = m.n; le = m.length
        if np.all(m.g == 0.0):
            # coupled.msl `shunt_free_equilibrium`: no root of R, so a singular R (a shared return) runs
            self.admittance_zero = np.zeros((n, n))
            self.propagation_zero = np.eye(n)
            self.current_zero = np.eye(n)
            self.difference_impedance = le / 2 * m.r
            self.difference_impedance_slope = le / 2 * m.inductance - le ** 3 / 24 * (m.r @ m.capacitance) @ m.r
            return
        w, u = np.linalg.eigh(m.r)
        if not min(w) > DEFINITE_TOLERANCE * max(abs(w)):
            raise ValueError("cpl: a leaky line needs a positive definite resistance matrix, and R is singular or indefinite")
        rh = u @ np.diag(np.sqrt(w)) @ u.T; rhi = u @ np.diag(1 / np.sqrt(w)) @ u.T
        product = rh @ m.g @ rh
        if np.all(product == 0.0):   # coupled.msl skips the rotations of a zero matrix (`all_zero`)
            mu, us = np.zeros(n), np.eye(n)
        else:
            mu, us = np.linalg.eigh(product)   # G was refused before when indefinite (refuse_indefinite_conductance)
        mu = np.maximum(mu, 0.0)
        sq = us @ np.diag(np.sqrt(mu)) @ us.T
        ex = us @ np.diag(np.exp(-le * np.sqrt(mu))) @ us.T
        self.admittance_zero = rhi @ sq @ rhi
        self.propagation_zero = rh @ ex @ rhi
        self.current_zero = rhi @ ex @ rh
        gv = np.array([self.tanh_ratio(x) for x in mu])
        v = rh @ us; vi = us.T @ rhi
        g0 = v @ np.diag(gv) @ vi
        et = vi @ (m.r @ m.capacitance + m.inductance @ m.g) @ v
        dd = np.array([[(gv[i] - gv[j]) / (mu[i] - mu[j]) if abs(mu[i] - mu[j]) > 1e-12 * max(1.0, abs(mu[i]))
                        else self.tanh_ratio_derivative(mu[i]) for j in range(n)] for i in range(n)])
        self.difference_impedance = g0 @ m.r
        self.difference_impedance_slope = g0 @ m.inductance + (v @ (dd * et) @ vi) @ m.r

    def tanh_ratio(self, x):
        le = self.modal.length; s = math.sqrt(x)
        return le / 2 - le ** 3 * x / 24 if s * le < SMALL_ATTENUATION else math.tanh(s * le / 2) / s

    def tanh_ratio_derivative(self, x):
        le = self.modal.length; s = math.sqrt(x)
        if s * le < SMALL_ATTENUATION:
            return -le ** 3 / 24 + le ** 5 * x / 120
        t = math.tanh(s * le / 2)
        return (le / 2 * (1 - t * t) / s - t / (s * s)) / (2 * s)

    def constants(self):
        """The values at infinite frequency: sqrt(Cm/Lm) for Yc; row m of exp(E0) for P_m and H_m, E0 the
        attenuation, block by block over the modes of one speed."""
        m = self.modal; n = m.n; le = m.length
        self.admittance_infinity = np.diag(np.sqrt(np.diag(m.capacitance) / np.diag(m.inductance)))
        w1 = m.inductance @ m.g + m.r @ m.capacitance
        e0 = np.zeros((n, n))
        for a in range(n):
            for b in range(n):
                if abs(m.speeds[a] - m.speeds[b]) <= CLUSTER_TOLERANCE * m.speeds[a]:
                    e0[a, b] = -le * w1[a, b] / (math.sqrt(m.speeds[a]) + math.sqrt(m.speeds[b]))
        attenuation = Complex.exponential(e0).real
        li = np.linalg.inv(m.inductance)
        self.propagation_infinity = []
        self.current_infinity = []
        for k in range(n):
            row = np.zeros((n, n)); row[k] = attenuation[k]
            self.propagation_infinity.append(row)
            self.current_infinity.append(li @ row @ m.inductance)

    def fit_admittance(self):
        n = self.modal.n; basis = self.admittance_basis
        weights = [1.0] * len(self.samples)   # every sample weighs the same (unit weights)
        self.admittance = [[None] * n for _ in range(n)]
        rows = []
        for w, weight in zip(self.frequencies, weights):
            values = np.array(basis.values(1j * w))
            rows += [values.real * weight, values.imag * weight]
        system = LeastSquares(rows, [np.array(basis.values(0.0)).real])
        for j in range(n):
            for k in range(n):
                constant = self.admittance_infinity[j, k]
                rhs = []
                for sample, weight in zip(self.samples, weights):
                    target = sample[0][j, k] - constant
                    rhs += [target.real * weight, target.imag * weight]
                residues = system.solve(rhs, [self.admittance_zero[j, k] - constant])
                self.admittance[j][k] = Term(constant, basis, residues)

    def delayed_family(self, index, infinity, zero, slope=None):
        m = self.modal; n = m.n
        weights = [1.0] * len(self.samples)
        family = [[[None] * n for _ in range(n)] for _ in range(n)]
        sizes = [b.size() for b in self.propagation_bases]
        offsets = np.concatenate([[0], np.cumsum(sizes)])
        rows = []
        for w, weight in zip(self.frequencies, weights):
            s = 1j * w
            row = []
            for mode in range(n):
                delay = np.exp(-s * m.delays[mode])
                row += [delay * v for v in self.propagation_bases[mode].values(s)]
            row = np.array(row)
            rows += [row.real * weight, row.imag * weight]
        c = [np.concatenate([np.array(b.values(0.0)).real for b in self.propagation_bases])]
        if slope is not None:
            # sum_m (M_m'(0) - T_m M_m(0)) = slope
            c.append(np.concatenate([np.array(b.derivatives_at_zero()) - m.delays[mode] * np.array(b.values(0.0)).real
                                     for mode, b in enumerate(self.propagation_bases)]))
        system = LeastSquares(rows, c)
        for j in range(n):
            for k in range(n):
                rhs = []
                for w, sample, weight in zip(self.frequencies, self.samples, weights):
                    s = 1j * w
                    constant = sum(np.exp(-s * m.delays[mode]) * infinity[mode][j, k] for mode in range(n))
                    target = sample[index][j, k] - constant
                    rhs += [target.real * weight, target.imag * weight]
                d = [zero[j, k] - sum(infinity[mode][j, k] for mode in range(n))]
                if slope is not None:
                    d.append(slope[j, k] + sum(m.delays[mode] * infinity[mode][j, k] for mode in range(n)))
                residues = system.solve(rhs, d)
                for mode in range(n):
                    family[mode][j][k] = Term(infinity[mode][j, k], self.propagation_bases[mode],
                                              residues[offsets[mode]:offsets[mode + 1]])
        return family

    def fit_propagation(self):
        self.propagation = self.delayed_family(1, self.propagation_infinity, self.propagation_zero)

    def fit_current_propagation(self):
        m = self.modal; n = m.n; eye = np.eye(n)
        y1 = np.array([[self.admittance[j][k].slope_at_zero() for k in range(n)] for j in range(n)])
        p1 = np.array([[sum(self.propagation[mode][j][k].slope_at_zero()
                            - m.delays[mode] * self.propagation[mode][j][k].at_zero() for mode in range(n))
                        for k in range(n)] for j in range(n)])
        y0 = self.admittance_zero; p0 = self.propagation_zero
        slope = -(y1 @ (eye + p0) @ self.difference_impedance + y0 @ p1 @ self.difference_impedance
                  + y0 @ (eye + p0) @ self.difference_impedance_slope)
        self.current_propagation = self.delayed_family(2, self.current_infinity, self.current_zero, slope)

    def parts(self, s):
        m = self.modal; n = m.n
        yc = np.array([[self.admittance[j][k].value(s) for k in range(n)] for j in range(n)])
        p = np.zeros((n, n), complex); h = np.zeros((n, n), complex)
        for mode in range(n):
            delay = np.exp(-s * m.delays[mode])
            p += delay * np.array([[self.propagation[mode][j][k].value(s) for k in range(n)] for j in range(n)])
            h += delay * np.array([[self.current_propagation[mode][j][k].value(s) for k in range(n)] for j in range(n)])
        return yc, p, h


class ReferenceCircuit:
    """The self-check of the setup, as `reference_error` of coupled.msl: the line between REFERENCE_RESISTANCE at every end,
    each line driven in turn by 1 V behind its near end's resistance; the largest difference of any end voltage between the
    fitted and the exact modal two-port, at the samples of the fit and the geometric midpoints between them. In modal
    coordinates, with K = Tv^T Tv and b1 = Tv^T e / R0: (Yc + K/R0) vm1 + (H K/R0 - Yc P) vm2 = b1 and the same with the
    ends swapped and H b1 on the right, solved as the sum and the difference of the two ends."""

    def __init__(self, fit):
        self.fit = fit
        frequencies = fit.frequencies
        self.frequencies = list(frequencies) + [math.sqrt(a * b) for a, b in zip(frequencies, frequencies[1:])]

    def voltages(self, yc, p, h):
        m = self.fit.modal; n = m.n; tv = m.modes; k = tv.T @ tv
        a = yc + k / REFERENCE_RESISTANCE
        b = h @ k / REFERENCE_RESISTANCE - yc @ p
        sum_inverse = Complex.inverse(a + b); difference_inverse = Complex.inverse(a - b)
        out = []
        for line in range(n):
            drive = np.zeros(n); drive[line] = 1.0
            near = tv.T @ drive / REFERENCE_RESISTANCE
            far = h @ near
            total = sum_inverse @ (near + far); difference = difference_inverse @ (near - far)
            out.append(np.concatenate([tv @ ((total + difference) / 2), tv @ ((total - difference) / 2)]))
        return np.array(out)

    def error(self):
        worst = 0.0
        for w in self.frequencies:
            s = 1j * w
            fitted = self.voltages(*self.fit.parts(s))
            exact = self.voltages(*self.fit.modal.exact(s))
            worst = max(worst, np.abs(fitted - exact).max())
        return worst


class FittedLine:
    """What coupled.msl keeps: the fit with and the fit without the extra poles, the one of the smaller reference error,
    refused by name when even that error is above FIT_BOUND."""

    def __init__(self, r, l, g, c, length):
        plain = CoupledFit(r, l, g, c, length, extra=False)
        extended = CoupledFit(r, l, g, c, length, extra=True)
        errors = [ReferenceCircuit(plain).error(), ReferenceCircuit(extended).error()]
        # coupled.msl: the plain fit is kept on a tie and wherever the extended fit's error is not a number
        plain_kept = errors[0] <= errors[1] or not errors[1] == errors[1]
        self.fit, self.reference_error = (plain, errors[0]) if plain_kept else (extended, errors[1])
        if not self.reference_error <= FIT_BOUND:
            raise ValueError(f"cpl: the fitted line misses the exact line by {self.reference_error:.3e} V in the reference "
                             f"circuit, above the stated accuracy {FIT_BOUND:.0e} V, during setup of CPL")
