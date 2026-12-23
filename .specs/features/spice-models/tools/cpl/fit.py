#!/usr/bin/env python3
"""The setup of `CoupledTransmissionLines` (std/spice/line/coupled.msl) when the modal R or G is not diagonal, written with
the operations the MSL port uses: Jacobi rotations for the symmetric matrices, Denman-Beavers for the complex matrix square
root, scaling and squaring for the matrix exponential, Gauss-Jordan for the inverses, and, for the residues, constrained
least squares by elimination of the constraints and modified Gram-Schmidt. numpy is only the array container here; the oracle in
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
The residues are fitted by least squares to the exact Yc = Z^-1 sqrt(ZY), P = exp(-sqrt(ZY) l), H = Z^-1 P Z = P^T sampled
on a logarithmic band (fix round 4b, finding 59): Yc free; P and H under their value and slope at s = 0, chosen so that the
even admittance Ye = (I + H)^-1 Yc (I - P) and the odd impedance Zo = (I + P)^-1 Yc^-1 (I - H) of the fitted two-port
equal the line's, Ye = Y g(ZY) and Zo = g(ZY) Z with g(x) = tanh(sqrt(x) l/2)/sqrt(x), to first order in s. The extra
poles are chosen in two ways, in the wave band (WAVE_POLE_FACTORS) or toward the equilibrium (EQUILIBRIUM_POLE_FACTORS);
the one that suits the line's slowest loss rate is tried first and the other where that one is refused (fix round 5). A fit is
not passive at low frequency when G = 0 (`stability.py`). A fit is checked in four reference circuits (50 ohm near ends;
50 ohm, open, shorted and 5 pF far ends) for its accuracy and for its stability (`Stability`).
"""
import math
import numpy as np

LEAST_RESISTANCE = 1.0e-4
SAMPLE_COUNT = 61
BAND_BELOW = 1.0e3      # the band starts this factor below the slowest pole
BAND_ABOVE = 1.0e3      # and ends this factor above the fastest,
BAND_TURN = 100.0       # or where the least delay turns by this many radians, if that is higher
CLUSTER_TOLERANCE = 1.0e-9
WAVE_POLE_FACTORS = (0.5, 1.5, 4.0)    # coupled.msl: the extra real poles of the wave fit, times a mode's fastest pole
EQUILIBRIUM_POLE_FACTORS = (1.5, 0.1, 0.01)   # coupled.msl: of the equilibrium fit: the first times the fastest, two times the slowest
CAPACITIVE_LOAD = 5.0e-12              # coupled.msl: the capacitive far ends of the fourth reference circuit [F]
LIGHT_MODE = 0.1                       # coupled.msl: a mode at most this lossy, of the mean, lends no poles of its own
LOSS_ABOVE_POLES = 0.5                 # coupled.msl: the wave fit first where the slowest loss rate is this much of the slowest pole
DISTORTIONLESS_POLE_FACTORS = (0.6, 1.0, 1.6)   # single_lossy.msl: the poles of a mode with no Padé form, times a loss rate
STABILITY_START = 1.0e-3               # coupled.msl: the stability check starts at this multiple of the slowest pole
STABILITY_GROWTH = 0.5                 # coupled.msl: its step is at most this fraction of the frequency
STABILITY_TURN = 1.0                   # coupled.msl: and this many radians of the longest round trip, wider by its loss
STABILITY_STEP_TURN = 0.7853981633974483   # coupled.msl: a step that turns the ratio by more is halved [rad]
STABILITY_CALM = 0.1                   # coupled.msl: one that turns it by less lets the fraction double [rad]
STABILITY_HALVINGS = 12                # coupled.msl: the halvings in a row that fail the check
STABILITY_SETTLED = 0.25               # coupled.msl: the check ends with the ratio within this of 1 ..
STABILITY_SPAN = 3.0                   # coupled.msl: .. over this factor of frequency above the fastest pole
STABILITY_BUDGET = 17920               # coupled.msl: the most frequencies of the check of n lines, times n^2 (280 at 8)
REFERENCE_RESISTANCE = 50.0            # coupled.msl: the terminations of the reference circuit of the self-check
FIT_BOUND = 1.0e-2                     # coupled.msl: the largest end-voltage error of the reference circuits accepted [V]
SINGULAR_PIVOT = 1.0e-300   # coupled.msl: below it a complex matrix is singular
ROOT_STEPS = 100            # coupled.msl: the most Denman-Beavers steps
ROOT_TOLERANCE = 1.0e-9     # coupled.msl: the relative change that ends them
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
    def square_roots(a):
        """The principal square root and its inverse by the coupled form of Denman-Beavers (Y <- (Y + Z^-1)/2, Z <- (Z + Y^-1)/2)
        on `a` divided by the mean of its eigenvalues; as `complex_square_roots` of coupled.msl, a relative change under
        ROOT_TOLERANCE ends it and an iteration that has not settled after ROOT_STEPS fails."""
        n = len(a)
        mean = np.trace(a) / n
        y = a / mean
        z = np.eye(n, dtype=complex)
        size = lambda m: max(np.abs(m.real).max(), np.abs(m.imag).max())
        for _ in range(ROOT_STEPS):
            y_next, z_next = 0.5 * (y + Complex.inverse(z)), 0.5 * (z + Complex.inverse(y))
            converged = size(y_next - y) <= ROOT_TOLERANCE * size(y_next)
            y, z = y_next, z_next
            if converged:
                break
        else:
            raise ValueError("cpl: the square root of Z Y does not converge during setup of CPL")
        factor = np.exp(0.5j * np.angle(mean)) * math.sqrt(abs(mean))
        if (np.trace(y) * factor).real < 0.0:
            factor = -factor
        return y * factor, z / factor

    @staticmethod
    def exponential(a):
        """Halved to a norm of at most 1, the Taylor series to the sixteenth power, squared back."""
        squarings = 0
        norm = Complex.norm(a)
        while norm > 1.0:
            norm *= 0.5
            squarings += 1
        x = a / (2.0 ** squarings)
        result = term = np.eye(len(a), dtype=complex)
        for k in range(1, 17):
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
        gamma, inverse_gamma = Complex.square_roots(z @ y)
        propagation = Complex.exponential(-gamma * self.length)
        return y @ inverse_gamma, propagation, propagation.T


class ScalarLine:
    """The TXL Padé fits of one mode alone (txlsetup.c), as the poles they give: what `admittance_term` and
    `propagation_term` of single_lossy.msl compute."""

    ORDER = 8

    def __init__(self, r, l, g, c, length):
        rate, leak = r / l, g / c
        if max(rate, leak) > 0 and abs(leak - rate) <= 1e-6 * max(rate, leak):
            # single_lossy.msl `lossy_line_poles`: a distortionless mode has no Padé form and lends real poles at
            # DISTORTIONLESS_POLE_FACTORS times its loss rate
            self.admittance_poles = self.propagation_poles = self.substitute_poles(0.5 * (rate + leak))
            return
        self.admittance_poles = self.poles(self.pade(self.admittance_series(r, l, g, c), math.sqrt(g / r)))
        self.propagation_poles = self.poles(self.pade(self.propagation_series(r, l, g, c, length),
                                                      math.exp(-length * math.sqrt(r * g))))

    @staticmethod
    def substitute_poles(rate):
        """single_lossy.msl `distortionless_poles`."""
        return np.array([-factor * rate for factor in DISTORTIONLESS_POLE_FACTORS], complex)

    @staticmethod
    def of_modes(modal):
        """The Padé poles of every mode as `fit_poles` of coupled.msl takes them: a mode of loss rate at most LIGHT_MODE of the
        mean rate of the modes lossy by txlsetup.c's rule, or of no series loss, at the substitute poles of that mean (fix
        round 5, finding 72)."""
        r, l, g, c = (np.diag(x) for x in (modal.r, modal.inductance, modal.g, modal.capacitance))
        lossless = (r / l < 5.0e5) & (g < 1.0e-2)
        rates = 0.5 * (r / l + g / c)
        mean = np.mean(rates[~lossless])
        scalars = []
        for k in range(modal.n):
            if not (rates[k] > LIGHT_MODE * mean and r[k] > 0.0):
                scalar = object.__new__(ScalarLine)
                scalar.admittance_poles = scalar.propagation_poles = ScalarLine.substitute_poles(mean)
            else:
                scalar = ScalarLine(r[k], l[k], g[k], c[k], modal.length)
            scalar.admittance_poles, scalar.propagation_poles = (ScalarLine.mirrored(p) for p in (scalar.admittance_poles, scalar.propagation_poles))
            scalars.append(scalar)
        return scalars

    @staticmethod
    def mirrored(poles):
        """coupled.msl `mirrored`: a pole of positive real part at its mirror image in the left half plane (finding 69)."""
        return np.array([complex(-abs(x.real), x.imag) for x in poles])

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
    """min |A x - b| subject to C x = d (at most two constraints), A and b complex and x real, factored once for many
    right-hand sides, as `ConstrainedLeastSquares` of coupled.msl does: the constraints reduced by Gauss-Jordan with the
    largest free entry as pivot (the row operations kept to replay on d), their pivots eliminated from A, the columns left made
    orthonormal by modified Gram-Schmidt; a column that adds at most RANK_TOLERANCE of itself is left at zero."""

    RANK_TOLERANCE = 1e-10

    def __init__(self, a, c):
        a = np.vstack([np.real(a), np.imag(a)]); c = np.array(c, float)
        self.equations = a
        n = a.shape[1]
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
        self.units, self.triangle = np.zeros((a.shape[0], len(free))), np.zeros((len(free), len(free)))
        for f, k in enumerate(free):
            column = a[:, k] - sum(a[:, col] * c[row, k] for row, col in enumerate(pivots))
            coefficients, left = self.projection(column, f)
            length = np.linalg.norm(left)
            self.triangle[:f, f] = coefficients
            if length > self.RANK_TOLERANCE * np.linalg.norm(column):
                self.triangle[f, f] = length; self.units[:, f] = left / length

    def projection(self, column, count):
        coefficients = np.zeros(count); left = np.array(column, float)
        for j in range(count):
            coefficients[j] = self.units[:, j] @ left
            left -= coefficients[j] * self.units[:, j]
        return coefficients, left

    def solve(self, b, d):
        b = np.concatenate([np.real(b), np.imag(b)]); d = self.transform @ np.array(d, float)
        left, _ = self.projection(b - sum(self.equations[:, col] * d[row] for row, col in enumerate(self.pivots)), len(self.free))
        x = np.zeros(self.equations.shape[1]); y = np.zeros(len(self.free))
        for i in range(len(self.free) - 1, -1, -1):
            if self.triangle[i, i] > 0.0:
                y[i] = (left[i] - self.triangle[i, i + 1:] @ y[i + 1:]) / self.triangle[i, i]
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
        self.scalars = ScalarLine.of_modes(m)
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
        high = max(max(abs(p) for p in poles) * BAND_ABOVE, BAND_TURN / min(self.modal.delays))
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
        self.propagation_infinity = []
        self.current_infinity = []
        for k in range(n):
            row = np.zeros((n, n)); row[k] = attenuation[k]
            self.propagation_infinity.append(row)
            self.current_infinity.append(row.T)     # the exact H is P^T; within a block of one speed the split is free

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
            rows.append(weight * np.array(basis.values(1j * w)))
        system = LeastSquares(rows, np.zeros((0, basis.size())))
        for j in range(n):
            for k in range(n):
                constant = self.admittance_infinity[j, k]
                rhs = []
                for sample, weight in zip(self.samples, weights):
                    rhs.append(weight * (sample[0][j, k] - constant))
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
            rows.append(np.array(row))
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
                    rhs.append(sample[index][j, k] - constant)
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
    samples of the fit and the geometric midpoints between them (coupled.msl `reference_error`)."""

    LOADS = ("matched", "open", "short", "capacitive")

    def __init__(self, fit, frequencies=None):
        self.fit = fit
        samples = fit.frequencies
        self.frequencies = frequencies or list(samples) + [math.sqrt(a * b) for a, b in zip(samples, samples[1:])]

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


UNFINISHED = "unfinished"


class Stability:
    """The stability of the fitted line in its four reference circuits (coupled.msl `stability_doubt`), by the argument
    principle. The circuit's natural frequencies are the zeros of det M(s), M entire but for the poles of the fit, all in
    the left half plane. M_inf is the same circuit of the line's high-frequency network, the constants of the fit and its
    delays: with R and G positive semidefinite a bundle of distortionless lines whose attenuation exp(E0) is a contraction
    in the power waves of its real Yc, so with 50 ohm near ends det M_inf has no zero in the closed right half plane, for
    any passive far end. So r(s) = det M(s) / det M_inf(s) is analytic there, tends to 1 (each fitted term falls as 1/s), and
    its zeros are the circuit's unstable poles; their number is minus the winding of r(jw) over the whole axis. r is
    conjugate-symmetric, so the turn of its argument from 0 to infinity is minus pi times that number: there is none
    exactly when r(0) > 0 and the turn is zero, which a sampled turn under a quarter decides since it can only be a
    multiple of a half. The sweep ends where every r has been within STABILITY_SETTLED of 1 over STABILITY_SPAN of frequency
    above the fastest pole, past which every |1/(jw - x)| falls. A step is at most a fraction of the frequency, doubled while r
    is calm and halved when it turns by STABILITY_STEP_TURN, and STABILITY_TURN of the longest round trip of a mode, wider by
    the loss of the least lossy: a resonance is as wide as the loss of its round trip."""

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

    def stability_doubt(self):
        """The first reference circuit whose check fails, UNFINISHED where the check runs out of frequencies, or None; a pole
        of the fit not in the left half plane, on which the argument rests, is refused by name (finding 69)."""
        f = self.fit; m = f.modal; loads = ReferenceCircuit.LOADS
        terms = [t for basis in [f.admittance_basis] + f.propagation_bases for t in basis.terms]
        if not all(a < 0.0 for _, a, _ in terms):
            raise ValueError("cpl: a pole of the fitted line is not in the left half plane during setup of CPL")
        moduli = [abs(complex(a, b)) for _, a, b in terms]
        passing = max(f.propagation_infinity[k][k, k] for k in range(m.n))
        resolved = STABILITY_TURN * (1.0 - 2.0 * math.log(passing)) / (2.0 * max(m.delays))
        at_zero = previous = self.ratios(0.0)
        turned = np.zeros(4); largest_step = np.zeros(4)
        self.details = dict(points=1, at_zero=at_zero.real, turned=turned, largest_step=largest_step, reached=0.0)
        for l in range(4):
            if not at_zero[l].real > 0.0:
                return loads[l]
        reached, step, growth = 0.0, STABILITY_START * min(moduli), STABILITY_GROWTH / m.n
        settled_from, points, halvings = 0.0, 0, 0
        while settled_from == 0.0 or reached < STABILITY_SPAN * settled_from:
            current = self.ratios(reached + step); points += 1
            turns = np.angle(current / previous)
            sharpest = int(np.argmax(np.abs(turns)))        # the first that is not a number, if one is not
            if halvings > STABILITY_HALVINGS:
                return loads[sharpest]
            if points * m.n * m.n > STABILITY_BUDGET:
                return UNFINISHED
            if not abs(turns[sharpest]) < STABILITY_STEP_TURN:
                halvings += 1; growth *= 0.5; step *= 0.5
                continue
            halvings = 0; reached += step; previous = current
            turned += turns; largest_step[:] = np.maximum(largest_step, np.abs(turns))
            self.details.update(points=points + 1, reached=reached)
            if not (np.abs(current - 1.0) < STABILITY_SETTLED).all():
                settled_from = 0.0
            elif settled_from == 0.0:
                settled_from = max(reached, max(moduli))
            if abs(turns[sharpest]) < STABILITY_CALM:
                growth = min(STABILITY_GROWTH, 2.0 * growth)
            step = min(growth * reached, resolved)
        for l in range(4):
            if not abs(turned[l]) < math.pi / 2:
                return loads[l]
        return None


class FittedLine:
    """What coupled.msl keeps: the fit whose extra poles suit the line if its reference error is within FIT_BOUND and it is
    shown stable in the four reference circuits, else the other under the same two conditions, else a refusal by name."""

    def __init__(self, r, l, g, c, length):
        modal = Modal(r, l, g, c, length)
        first = self.equilibrium_first(modal)
        checked = []
        for low in (first, not first):
            fit = CoupledFit(r, l, g, c, length, low=low)
            error = ReferenceCircuit(fit).error()
            stability = Stability(fit)
            load = stability.stability_doubt() if error <= FIT_BOUND else None
            checked.append((error, load))
            if error <= FIT_BOUND and load is None:
                self.fit, self.reference_error, self.stability = fit, error, stability
                return
        for _, load in checked:
            if load == UNFINISHED:
                raise ValueError("cpl: the stability check of the fitted line ran out of frequencies before it ended, so the line may be stable or not, during setup of CPL")
            if load is not None:
                raise ValueError(f"cpl: the fitted line is not shown stable in the reference circuit with a {load} far end during setup of CPL")
        error = np.nanmin([error for error, _ in checked])
        raise ValueError(f"cpl: the fitted line misses the exact line by {error:.3e} V in the reference "
                         f"circuits, above the stated accuracy {FIT_BOUND:.0e} V, during setup of CPL")

    @staticmethod
    def equilibrium_first(modal):
        """coupled.msl `preferred_poles`: the slowest loss rate against the slowest Padé pole."""
        poles = np.concatenate([p for scalar in ScalarLine.of_modes(modal) for p in (scalar.admittance_poles, scalar.propagation_poles)])
        l, c = np.sqrt(np.diag(modal.inductance)), np.sqrt(np.diag(modal.capacitance))
        rate = min(np.linalg.eigvalsh(modal.r / np.outer(l, l)).min(), np.linalg.eigvalsh(modal.g / np.outer(c, c)).min())
        return not rate >= LOSS_ABOVE_POLES * min(abs(poles))
