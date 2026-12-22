#!/usr/bin/env python3
"""The setup of `CoupledTransmissionLines` (std/spice/line/coupled.msl) when the modal R or G is not diagonal, written with
the operations the MSL port uses: Jacobi rotations for the symmetric matrices, Denman-Beavers for the complex matrix square
root, scaling and squaring for the matrix exponential, Gauss-Jordan for the inverses, and, for the residues, constrained
least squares by elimination of the constraints and Householder QR. numpy is only the array container here; the oracle in
`exact.py` is independent. Three differences from the MSL remain, all stated: the determinants are numpy's; `eigh` stands
in for ngspice's Jacobi rotations (the MSL stops them at an off-diagonal entry of 1e-8 of the diagonal, so for N >= 3 the MSL's voltage modes and equilibrium terms are exact to about 1e-8 relative where `eigh` is
exact to rounding), and `np.roots` of the Padé denominator stands in for `txlsetup.c`'s cubic (the poles agree to 1e-11
relative or better on the ten modes of measure.py).

The approximation of the line in modal coordinates (vm = Tv^-1 v, im = Tv^T i): at each end
    im1 = Yc(s) [vm1 - sum_m e^(-s T_m) P_m(s) vm2] - sum_m e^(-s T_m) H_m(s) im2
with every entry of Yc, P_m, H_m a constant plus residues at fixed poles:
  - Yc(j, k): the poles of every mode's TXL admittance fit and three extra real poles per mode; constant: the value at
    infinite frequency, sqrt(Cm/Lm) on the diagonal and 0 off it.
  - P_m(j, k), H_m(j, k): the poles of mode m's TXL propagation fit and three extra real ones; constant: row m of exp(E0),
    E0 the first-order attenuation (the TXL attenuation exp(-a0) for a mode alone).
The residues are fitted by least squares to the exact Yc = Z^-1 sqrt(ZY), P = exp(-sqrt(ZY) l), H = Z^-1 P Z sampled on
a logarithmic band (fix round 4b, finding 59): Yc free; P and H under their value and slope at s = 0, chosen so that the
even admittance Ye = (I + H)^-1 Yc (I - P) and the odd impedance Zo = (I + P)^-1 Yc^-1 (I - H) of the fitted two-port
equal the line's, Ye = Y g(ZY) and Zo = g(ZY) Z with g(x) = tanh(sqrt(x) l/2)/sqrt(x), to first order in s. The extra
poles are chosen in two ways, in the wave band (WAVE_POLE_FACTORS) or toward the equilibrium (EQUILIBRIUM_POLE_FACTORS),
and the fit of the smaller reference error is kept; a fit is not passive at low frequency when G = 0 (`stability.py`). The kept fit
is checked in four reference circuits (50 ohm near ends; 50 ohm, open, shorted and 5 pF far ends) for its accuracy and
for its stability (`Stability`).
"""
import math
import numpy as np

LEAST_RESISTANCE = 1.0e-4
SAMPLE_COUNT = 81
BAND_BELOW = 1.0e3      # the band starts this factor below the slowest pole
BAND_ABOVE = 1.0e3      # and ends this factor above the fastest
CLUSTER_TOLERANCE = 1.0e-9
WAVE_POLE_FACTORS = (0.5, 1.5, 4.0)    # coupled.msl: the extra real poles of the wave fit, times a mode's fastest pole
EQUILIBRIUM_POLE_FACTORS = (1.5, 0.1, 0.01)   # coupled.msl: of the equilibrium fit: the first times the fastest, two times the slowest
CAPACITIVE_LOAD = 5.0e-12              # coupled.msl: the capacitive far ends of the fourth reference circuit [F]
STABILITY_TOP = 10.0                   # coupled.msl: the stability check runs to this multiple per line of the fastest pole
STABILITY_START = 1.0e-3               # coupled.msl: and from this multiple of the slowest
STABILITY_GROWTH = 0.5                 # coupled.msl: its step is at most this fraction of the frequency over the lines
STABILITY_TURN = 0.5                   # coupled.msl: and at most this many radians of the longest round trip
STABILITY_STEP_TURN = 0.7853981633974483   # coupled.msl: a larger turn of the ratio in one step proves nothing [rad]
STABILITY_SETTLED = 0.25               # coupled.msl: the ratio must be within this of 1 over the last third of the sweep
REFERENCE_RESISTANCE = 50.0            # coupled.msl: the terminations of the reference circuit of the self-check
FIT_BOUND = 1.0e-2                     # coupled.msl: the largest end-voltage error of the reference circuits accepted [V]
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
        self.r = self.rounding_cleared(ti @ r @ ti.T)
        self.l = ti @ np.array(l, float) @ ti.T
        self.g = self.rounding_cleared(tv.T @ np.array(g, float) @ tv)
        self.c = tv.T @ np.array(c, float) @ tv
        self.inductance = np.diag(np.diag(self.l))
        self.capacitance = np.diag(np.diag(self.c))
        self.speeds = np.diag(self.l) * np.diag(self.c)
        self.delays = np.sqrt(self.speeds) * length

    @staticmethod
    def rounding_cleared(matrix):
        """coupled.msl `rounding_cleared`: a diagonal entry negative by the rounding of the transform is zero."""
        for i in range(len(matrix)):
            if -DEFINITE_TOLERANCE * np.abs(matrix).max() <= matrix[i, i] < 0.0:
                matrix[i, i] = 0.0
        return matrix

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
        rate, leak = r / l, g / c
        if max(rate, leak) > 0 and abs(leak - rate) <= 1e-6 * max(rate, leak):
            # single_lossy.msl `lossy_line_poles`: a distortionless mode has no Padé form and lends real poles at
            # DISTORTIONLESS_POLE_FACTORS times its loss rate
            mean = 0.5 * (rate + leak)
            self.admittance_poles = self.propagation_poles = np.array([-0.6 * mean, -1.0 * mean, -1.6 * mean], complex)
            return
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

    def __init__(self, r, l, g, c, length, low=True):
        self.modal = m = Modal(r, l, g, c, length)
        n = m.n
        self.low = low
        self.refuse_indefinite(np.array(g, float), "conductance")
        self.refuse_indefinite(m.physical_resistance, "resistance")
        self.scalars = [ScalarLine(m.r[k, k], m.inductance[k, k], m.g[k, k], m.capacitance[k, k], length) for k in range(n)]
        # three more real poles per mode in both families
        admittance_poles = [sc.admittance_poles for sc in self.scalars] + [self.extra_poles(sc.admittance_poles) for sc in self.scalars]
        propagation_poles = [np.concatenate([sc.propagation_poles, self.extra_poles(sc.propagation_poles)]) for sc in self.scalars]
        self.admittance_basis = Basis(np.concatenate(admittance_poles))
        self.propagation_bases = [Basis(poles) for poles in propagation_poles]
        self.frequencies = self.band()
        self.samples = [m.exact(1j * w) for w in self.frequencies]
        self.limits()
        self.constants()
        self.fit_admittance()
        self.fit_propagation()
        self.fit_current_propagation()

    @staticmethod
    def refuse_indefinite(physical, name):
        """coupled.msl `refuse_indefinite`: an eigenvalue below -DEFINITE_TOLERANCE of the largest refuses the line. With
        both matrices positive semidefinite the line's high-frequency network is passive, which the stability check rests on."""
        values = np.linalg.eigvalsh(physical)
        if min(values) < -DEFINITE_TOLERANCE * max(abs(values)):
            raise ValueError(f"cpl: the {name} matrix of the multiconductor system is not positive semidefinite")

    def extra_poles(self, poles):
        fastest = max(abs(p) for p in poles); slowest = min(abs(p) for p in poles)
        if self.low:
            first, second, third = EQUILIBRIUM_POLE_FACTORS
            return np.array([-first * fastest, -second * slowest, -third * slowest], complex)
        return np.array([-factor * fastest for factor in WAVE_POLE_FACTORS], complex)

    def band(self):
        poles = np.concatenate([sc.admittance_poles for sc in self.scalars] + [sc.propagation_poles for sc in self.scalars])
        low = min(abs(p) for p in poles) / BAND_BELOW
        high = max(abs(p) for p in poles) * BAND_ABOVE
        return [low * (high / low) ** (k / (SAMPLE_COUNT - 1)) for k in range(SAMPLE_COUNT)]

    def limits(self):
        """Ye(0), Ye'(0), Zo(0), Zo'(0) of the line (coupled.msl `equilibrium_terms`): with G = 0, (l/2) C for Ye' and
        (l/2) R, (l/2) L - (l^3/24) R C R for Zo; else g(RG) by the eigenvectors of R^1/2 G R^1/2 (R positive definite) or
        of G^1/2 R G^1/2 (G positive definite), its derivative along RC + LG by divided differences."""
        m = self.modal; n = m.n; le = m.length
        if np.all(m.g == 0.0):
            self.even_admittance = np.zeros((n, n)); self.even_admittance_slope = le / 2 * m.capacitance
            self.odd_impedance = le / 2 * m.r
            self.odd_impedance_slope = le / 2 * m.inductance - le ** 3 / 24 * (m.r @ m.capacitance) @ m.r
            return
        route = self.symmetric_route(m.r, True) or self.symmetric_route(m.g, False)
        if route is None:
            raise ValueError("cpl: a leaky line needs a positive definite resistance or conductance matrix during setup of CPL")
        half, inverse_half, by_resistance = route
        product = half @ m.g @ half if by_resistance else half @ m.r @ half
        if np.all(product == 0.0):
            mu, us = np.zeros(n), np.eye(n)
        else:
            mu, us = np.linalg.eigh(product)
            if min(mu) < -DEFINITE_TOLERANCE * max(abs(mu)):
                raise ValueError("cpl: the loss of the leaky line is not positive semidefinite during setup of CPL")
        mu = np.maximum(mu, 0.0)
        v, vi = (half @ us, us.T @ inverse_half) if by_resistance else (inverse_half @ us, us.T @ half)
        gv = np.array([self.tanh_ratio(x) for x in mu])
        ratio = v @ np.diag(gv) @ vi
        et = vi @ (m.r @ m.capacitance + m.inductance @ m.g) @ v
        dd = np.array([[(gv[i] - gv[j]) / (mu[i] - mu[j]) if abs(mu[i] - mu[j]) > 1e-12 * max(1.0, abs(mu[i]))
                        else self.tanh_ratio_derivative(mu[i]) for j in range(n)] for i in range(n)])
        derivative = v @ (dd * et) @ vi
        self.odd_impedance = ratio @ m.r
        self.odd_impedance_slope = ratio @ m.inductance + derivative @ m.r
        self.even_admittance = m.g @ ratio
        self.even_admittance_slope = m.capacitance @ ratio + m.g @ derivative

    @staticmethod
    def symmetric_route(matrix, by_resistance):
        """(M^1/2, M^-1/2, by_resistance) when the symmetric `matrix` is positive definite, else None."""
        w, u = np.linalg.eigh(matrix)
        if not min(w) > DEFINITE_TOLERANCE * max(abs(w)):
            return None
        return u @ np.diag(np.sqrt(w)) @ u.T, u @ np.diag(1 / np.sqrt(w)) @ u.T, by_resistance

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
        """Yc: least squares on the samples, no constraint (its value at s = 0 is free). A sample whose Yc exceeds the value
        at infinite frequency weighs by their ratio: along the null space of R a leaky line's Yc goes as sqrt(G / (s L)),
        and its low samples would otherwise outweigh the wave band."""
        n = self.modal.n; basis = self.admittance_basis
        self.admittance = [[None] * n for _ in range(n)]
        wave = np.abs(self.admittance_infinity).max()
        weights = [min(1.0, wave / np.abs(sample[0]).max()) for sample in self.samples]
        rows = []
        for w, weight in zip(self.frequencies, weights):
            values = weight * np.array(basis.values(1j * w))
            rows += [values.real, values.imag]
        system = LeastSquares(rows, np.zeros((0, basis.size())))
        for j in range(n):
            for k in range(n):
                constant = self.admittance_infinity[j, k]
                rhs = []
                for sample, weight in zip(self.samples, weights):
                    target = weight * (sample[0][j, k] - constant)
                    rhs += [target.real, target.imag]
                self.admittance[j][k] = Term(constant, basis, system.solve(rhs, []))
        self.equilibrium_targets()

    def equilibrium_targets(self):
        """P(0), P'(0), H(0), H'(0) that make Ye and Zo of the fitted two-port the line's to first order, from the fitted
        Yc(0) = y0, Yc'(0) = y1 (coupled.msl `equilibrium_targets`): with W = I - Zo0 Ye0,
        P0 = y0^-1 (y0 - 2 Ye0 + y0 Zo0 Ye0) W^-1, H0 = I - y0 (I + P0) Zo0, X = y1 (I + P0) Zo0 + y0 (I + P0) Zo1,
        P1 = y0^-1 (y1 (I - P0) - (I + H0) Ye1 + X Ye0) W^-1, H1 = -(X + y0 P1 Zo0)."""
        n = self.modal.n; eye = np.eye(n)
        y0 = np.array([[self.admittance[j][k].at_zero() for k in range(n)] for j in range(n)])
        y1 = np.array([[self.admittance[j][k].slope_at_zero() for k in range(n)] for j in range(n)])
        ye0, ye1, zo0, zo1 = self.even_admittance, self.even_admittance_slope, self.odd_impedance, self.odd_impedance_slope
        wi = np.linalg.inv(eye - zo0 @ ye0); yi = np.linalg.inv(y0)
        p0 = yi @ (y0 - 2 * ye0 + y0 @ zo0 @ ye0) @ wi
        h0 = eye - y0 @ (eye + p0) @ zo0
        x = y1 @ (eye + p0) @ zo0 + y0 @ (eye + p0) @ zo1
        p1 = yi @ (y1 @ (eye - p0) - (eye + h0) @ ye1 + x @ ye0) @ wi
        h1 = -(x + y0 @ p1 @ zo0)
        self.targets = (p0, p1, h0, h1)

    def delayed_family(self, index, infinity, zero, slope):
        m = self.modal; n = m.n
        family = [[[None] * n for _ in range(n)] for _ in range(n)]
        sizes = [b.size() for b in self.propagation_bases]
        offsets = np.concatenate([[0], np.cumsum(sizes)])
        rows = []
        for w in self.frequencies:
            s = 1j * w
            row = []
            for mode in range(n):
                delay = np.exp(-s * m.delays[mode])
                row += [delay * v for v in self.propagation_bases[mode].values(s)]
            row = np.array(row)
            rows += [row.real, row.imag]
        c = [np.concatenate([np.array(b.values(0.0)).real for b in self.propagation_bases])]
        # sum_m (M_m'(0) - T_m M_m(0)) = slope
        c.append(np.concatenate([np.array(b.derivatives_at_zero()) - m.delays[mode] * np.array(b.values(0.0)).real
                                 for mode, b in enumerate(self.propagation_bases)]))
        system = LeastSquares(rows, c)
        for j in range(n):
            for k in range(n):
                rhs = []
                for w, sample in zip(self.frequencies, self.samples):
                    s = 1j * w
                    constant = sum(np.exp(-s * m.delays[mode]) * infinity[mode][j, k] for mode in range(n))
                    target = sample[index][j, k] - constant
                    rhs += [target.real, target.imag]
                d = [zero[j, k] - sum(infinity[mode][j, k] for mode in range(n))]
                d.append(slope[j, k] + sum(m.delays[mode] * infinity[mode][j, k] for mode in range(n)))
                residues = system.solve(rhs, d)
                for mode in range(n):
                    family[mode][j][k] = Term(infinity[mode][j, k], self.propagation_bases[mode],
                                              residues[offsets[mode]:offsets[mode + 1]])
        return family

    def fit_propagation(self):
        p0, p1, h0, h1 = self.targets
        self.propagation = self.delayed_family(1, self.propagation_infinity, p0, p1)

    def fit_current_propagation(self):
        p0, p1, h0, h1 = self.targets
        self.current_propagation = self.delayed_family(2, self.current_infinity, h0, h1)

    def parts(self, s):
        m = self.modal; n = m.n
        yc = np.array([[self.admittance[j][k].value(s) for k in range(n)] for j in range(n)])
        p = np.zeros((n, n), complex); h = np.zeros((n, n), complex)
        for mode in range(n):
            delay = np.exp(-s * m.delays[mode])
            p += delay * np.array([[self.propagation[mode][j][k].value(s) for k in range(n)] for j in range(n)])
            h += delay * np.array([[self.current_propagation[mode][j][k].value(s) for k in range(n)] for j in range(n)])
        return yc, p, h


class ReferenceReduction:
    """The four reference circuits at one frequency, reduced to their far ends (coupled.msl `ReferenceReduction`), in the
    coordinates of the lines: Yc, P, H are Tv^-T Yc Tv^-1, Tv P Tv^-1, Tv^-T H Tv^T of the modal ones. The near ends drive the
    lines through 50 ohm, k = 1/50, a column per line driven; a far end draws y v2. With A = (Yc + k)^-1,
    U = (k H - Yc P) A and W = I - U H, the far voltages solve (Yc + U Yc P + y W) v2 = k (H - U) or, shorted, the far
    currents W i2 = k (U - H); the near ones are v1 = A (k + H i2 + Yc P v2) with i2 = -y v2. det M of the circuit is
    det(Yc + k) times that of the far matrix."""

    CONDUCTANCE = 1 / REFERENCE_RESISTANCE

    def __init__(self, modal, yc, p, h):
        modes, inverse = modal.modes, modal.inverse_modes
        yc, p, h = inverse.T @ yc @ inverse, modes @ p @ inverse, inverse.T @ h @ modes.T
        eye = np.eye(len(yc))
        near = yc + self.CONDUCTANCE * eye
        self.h = h
        self.near_determinant = np.linalg.det(near)
        self.near_inverse = Complex.inverse(near)
        self.crossing = yc @ p
        self.returned = (self.CONDUCTANCE * h - self.crossing) @ self.near_inverse
        self.wave = eye - self.returned @ h
        self.open = yc + self.returned @ self.crossing

    def far_admittance(self, load, s):
        return {"matched": self.CONDUCTANCE, "open": 0.0, "capacitive": s * CAPACITIVE_LOAD}[load]

    def far_matrix(self, load, s):
        return self.wave if load == "short" else self.open + self.far_admittance(load, s) * self.wave

    def determinant(self, load, s):
        return self.near_determinant * np.linalg.det(self.far_matrix(load, s))

    def voltages(self, load, s):
        """The near and the far voltages, a column per line driven."""
        solved = Complex.inverse(self.far_matrix(load, s)) @ (self.CONDUCTANCE * (self.h - self.returned))
        across, back = self.near_inverse @ self.crossing, self.near_inverse @ self.h
        if load == "short":
            far, carried = np.zeros_like(solved), -back
        else:
            far, carried = solved, across - self.far_admittance(load, s) * back
        return self.CONDUCTANCE * self.near_inverse + carried @ solved, far


class ReferenceCircuit:
    """The self-check: the largest end-voltage difference between the fit and the exact line over the four reference circuits
    (50 ohm near ends, each line driven in turn by 1 V behind its own; the far ends 50 ohm, open, shorted or 5 pF), at the
    samples of the fit and the geometric midpoints between them (coupled.msl `reference_errors`)."""

    LOADS = ("matched", "open", "short", "capacitive")

    def __init__(self, fit, frequencies=None):
        self.fit = fit
        samples = fit.frequencies
        self.frequencies = frequencies or [x for a, b in zip(samples, samples[1:]) for x in (a, math.sqrt(a * b))] + samples[-1:]

    def differences(self, w):
        """The largest difference at the angular frequency w, load by load."""
        s = 1j * w; modal = self.fit.modal
        fitted = ReferenceReduction(modal, *self.fit.parts(s)); exact = ReferenceReduction(modal, *modal.exact(s))
        return [max(np.abs(a - b).max() for a, b in zip(fitted.voltages(load, s), exact.voltages(load, s)))
                for load in self.LOADS]

    def error(self):
        worst = 0.0
        for w in self.frequencies:
            for miss in self.differences(w):
                worst = miss if miss > worst or miss != miss else worst
        return worst


class Stability:
    """The stability of the fitted line in its four reference circuits (coupled.msl `refuse_unstable`), by the argument
    principle. The circuit's natural frequencies are the zeros of det M(s), M entire but for the poles of the fit, all in
    the left half plane. M_inf is the same circuit of the line's high-frequency network, the constants of the fit and its
    delays: with R and G positive semidefinite a bundle of distortionless lines whose attenuation exp(E0) is a contraction
    in the power waves of its real Yc, so with 50 ohm near ends det M_inf has no zero in the closed right half plane, for
    any passive far end. So r(s) = det M(s) / det M_inf(s) is analytic there, tends to 1 (each fitted term falls as 1/s), and
    its zeros are the circuit's unstable poles; their number is minus the winding of r(jw) over the whole axis. r is
    conjugate-symmetric, so the turn of its argument from 0 to infinity is minus pi times that number: there is none
    exactly when r(0) > 0 and the turn is zero, which a sampled turn under a quarter decides since it can only be a
    multiple of a half. The sweep ends at STABILITY_TOP times the fastest pole per line; past it every |1/(jw - x)| falls, so r, within
    STABILITY_SETTLED of 1 over the last third of the sweep, turns no more. A single step that turns by more than
    STABILITY_STEP_TURN proves nothing and fails the check: a zero next to the axis turns r by a half whatever the step."""

    def __init__(self, fit):
        self.fit = fit
        self.details = {}

    def asymptote(self, s):
        f = self.fit; m = f.modal; n = m.n
        yc = np.array([[f.admittance[j][k].constant for k in range(n)] for j in range(n)])
        p = sum(np.exp(-s * m.delays[g]) * np.array([[f.propagation[g][j][k].constant for k in range(n)] for j in range(n)]) for g in range(n))
        h = sum(np.exp(-s * m.delays[g]) * np.array([[f.current_propagation[g][j][k].constant for k in range(n)] for j in range(n)]) for g in range(n))
        return yc, p, h

    def ratios(self, w):
        """r(jw) of the four circuits."""
        s = 1j * w; modal = self.fit.modal
        fitted = ReferenceReduction(modal, *self.fit.parts(s)); wave = ReferenceReduction(modal, *self.asymptote(s))
        return np.array([fitted.determinant(load, s) / wave.determinant(load, s) for load in ReferenceCircuit.LOADS])

    def unstable_load(self):
        """The first reference circuit whose check fails, or None."""
        f = self.fit; m = f.modal
        moduli = [abs(complex(a, b)) for t in [f.admittance[0][0]] + [f.propagation[g][0][0] for g in range(m.n)]
                  for _, a, b in t.basis.terms]
        top = STABILITY_TOP * m.n * max(moduli); round_trip = 2 * sum(m.delays)
        at_zero = previous = self.ratios(0.0)
        turned = np.zeros(4); largest_step = np.zeros(4); unsettled = np.zeros(4)
        w = STABILITY_START * min(moduli); points = 1
        while True:
            current = self.ratios(w); points += 1
            step = np.angle(current / previous)
            turned += step; largest_step = np.maximum(largest_step, np.abs(step)); previous = current
            if w >= top / 3:
                unsettled = np.maximum(unsettled, np.abs(current - 1))
            if w >= top:
                break
            w = min(top, w + min(STABILITY_GROWTH / m.n * w, STABILITY_TURN / round_trip))
        self.details = dict(points=points, at_zero=at_zero.real, turned=turned, largest_step=largest_step, unsettled=unsettled)
        for i, load in enumerate(ReferenceCircuit.LOADS):
            if not (at_zero[i].real > 0 and abs(turned[i]) < math.pi / 2 and largest_step[i] < STABILITY_STEP_TURN
                    and unsettled[i] < STABILITY_SETTLED):
                return load
        return None


class FittedLine:
    """What coupled.msl keeps: of the fit with the extra poles at the wave band and the one with them toward the
    equilibrium, the one of the smaller reference error, refused by name when even that error is above FIT_BOUND, or when
    the kept fit is not shown stable in a reference circuit."""

    def __init__(self, r, l, g, c, length):
        wave = CoupledFit(r, l, g, c, length, low=False)
        equilibrium = CoupledFit(r, l, g, c, length, low=True)
        errors = [ReferenceCircuit(wave).error(), ReferenceCircuit(equilibrium).error()]
        # coupled.msl: the wave fit is kept on a tie and wherever the other's error is not a number
        wave_kept = errors[0] <= errors[1] or not errors[1] == errors[1]
        self.fit, self.reference_error = (wave, errors[0]) if wave_kept else (equilibrium, errors[1])
        if not self.reference_error <= FIT_BOUND:
            raise ValueError(f"cpl: the fitted line misses the exact line by {self.reference_error:.3e} V in the reference "
                             f"circuits, above the stated accuracy {FIT_BOUND:.0e} V, during setup of CPL")
        self.stability = Stability(self.fit)
        load = self.stability.unstable_load()
        if load is not None:
            raise ValueError(f"cpl: the fitted line is not shown stable in the reference circuit with a {load} far end during setup of CPL")
