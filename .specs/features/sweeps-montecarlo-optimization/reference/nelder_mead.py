"""The oracle of the optimizer of `sweeps-montecarlo-optimization` (design.md, "The search"): the bounded Nelder-Mead
search with the feasibility order, on the two problems the tests of T32 and T35 run. Run `python3 nelder_mead.py`.

A candidate is ranked by the key (class, score), larger is better:
  class 0  not simulated (a `where` refused it) or its run failed          score 0
  class 1  simulated, infeasible                                           score -(sum of the constraint shortfalls + failed requires)
  class 2  feasible                                                         score the objectives combined
Coordinates are normalized: (x - lo) / (hi - lo) for a param with both bounds, x / |x0| otherwise (x itself when x0 = 0).
A coordinate outside the limits of its param is clipped before the candidate is ranked: [0, 1] with both bounds, the one bound
in the same unit with one.

A simplex can collapse where no optimum is, so its convergence is not believed: a poll of the best, then a simplex opened again
from it, must both find nothing better. A simplex opened again makes progress only when its best lies farther from the one before
than SPREAD, measured as the stop measures: a better rank nearer than that is what the runs cannot tell apart. The poll steps along the coordinates and along an orthogonal basis turned to a new
direction each time (the idea of mesh adaptive direct search), so a way up between two coordinates, as along the edge of a
constraint, is found with enough of them. `max_iterations` bounds the whole search: the iterations of
every simplex and each candidate of a poll.
"""
import math
import struct

from draws import deviate, unit, word

REFLECT, EXPAND, CONTRACT, SHRINK = 1.0, 2.0, 0.5, 0.5
STEP = 0.05
SPREAD = 1e-6
POLL_SIZES, POLL_START, POLL_FALL = 5, 0.25, 0.25
FIRST_DIRECTION = 2  # the point 1 of the sequence is on an axis in two coordinates
BOX, FREE = (0.0, 1.0), (None, None)


def within_spread(point, best):
    """Whether `point` is within SPREAD of `best` in every coordinate."""
    return all(abs(a - b) <= SPREAD for a, b in zip(point, best))


def prime(k):
    """The prime numbered `k` from 0."""
    found = []
    number = 2
    while len(found) <= k:
        if all(number % p for p in found):
            found.append(number)
        number += 1
    return found[k]


def halton(index, base):
    """The radical inverse of `index` in `base`: its digits mirrored behind the point."""
    share, value = 1.0, 0.0
    while index > 0:
        share /= base
        value += share * (index % base)
        index //= base
    return value


class Search:
    def __init__(self, rank, start, limits, max_iterations):
        self.rank, self.limits, self.left = rank, limits, max_iterations
        self.count = 0
        self.start = start
        self.direction = FIRST_DIRECTION

    def clip(self, point):
        raised = [t if lo is None else max(lo, t) for t, (lo, _) in zip(point, self.limits)]
        return [t if hi is None else min(hi, t) for t, (_, hi) in zip(raised, self.limits)]

    def judge(self, point):
        point = self.clip(point)
        self.count += 1
        return (self.rank(point), point)

    def simplex(self, origin, steps):
        vertices = [self.judge(origin)]
        for k, (_, hi) in enumerate(self.limits):
            moved = list(origin)
            moved[k] = moved[k] + steps[k] if hi is None or moved[k] + steps[k] <= hi else moved[k] - steps[k]
            vertices.append(self.judge(moved))
        return vertices

    def pass_(self, origin, steps):
        """One simplex from `origin`: the best vertex and why it stopped."""
        vertices = self.simplex(origin, steps)
        n = len(origin)
        while True:
            vertices.sort(key=lambda v: v[0], reverse=True)
            best = vertices[0][1]
            if all(within_spread(v[1], best) for v in vertices[1:]):
                return vertices[0], "converged"
            if self.left == 0:
                return vertices[0], "max_iterations"
            self.left -= 1
            centre = [sum(v[1][k] for v in vertices[:-1]) / n for k in range(n)]
            worst = vertices[-1]
            toward = lambda factor: [c + factor * (c - w) for c, w in zip(centre, worst[1])]
            reflected = self.judge(toward(REFLECT))
            if reflected[0] > vertices[0][0]:
                expanded = self.judge(toward(REFLECT * EXPAND))
                vertices[-1] = expanded if expanded[0] > reflected[0] else reflected
            elif reflected[0] > vertices[-2][0]:
                vertices[-1] = reflected
            else:
                inside = reflected[0] <= worst[0]
                contracted = self.judge(toward(-CONTRACT) if inside else toward(REFLECT * CONTRACT))
                if contracted[0] > (worst[0] if inside else reflected[0]):
                    vertices[-1] = contracted
                else:
                    vertices = [vertices[0]] + [self.judge([b + SHRINK * (t - b) for b, t in zip(best, v[1])]) for v in vertices[1:]]

    def steps(self, size):
        """`size` in each coordinate: a share of the box, or of the first step where there is no box."""
        return [size if lo is not None and hi is not None else size * STEP for lo, hi in self.limits]

    def turned(self):
        """The next orthogonal basis: the reflection I - 2 v v^T of the axes, v the unit vector of the next Halton point."""
        n = len(self.limits)
        v = [2.0 * halton(self.direction, prime(k)) - 1.0 for k in range(n)]
        self.direction += 1
        squared = 0.0
        for x in v:
            squared += x * x
        return [[(1.0 if j == k else 0.0) - 2.0 * v[j] * v[k] / squared for k in range(n)] for j in range(n)]

    def ring(self, best, steps, basis):
        """`best` moved a step up, then down, along each direction of `basis`, clipped; a point met before is left out."""
        ring = []
        for direction in basis:
            for sign in (1.0, -1.0):
                point = self.clip([t + sign * step * d for t, step, d in zip(best, steps, direction)])
                if point != best and point not in ring:
                    ring.append(point)
        return ring

    def poll(self, best):
        """The best candidate of the first ring around `best` that has a better one, with the size it was found at, and whether
        every ring was judged. Each size, from the largest, has a ring along the axes and one along a turned basis."""
        n = len(self.limits)
        axes = [[1.0 if j == k else 0.0 for k in range(n)] for j in range(n)]
        size = POLL_START
        for _ in range(POLL_SIZES):
            for basis in (lambda: axes, self.turned)[: 1 if n == 1 else 2]:
                ring = self.ring(best[1], self.steps(size), basis())
                allowed = ring[:self.left]
                self.left -= len(allowed)
                found = max((self.judge(p) for p in allowed), key=lambda v: v[0], default=best)
                if found[0] > best[0]:
                    return found, size, True
                if len(allowed) < len(ring):
                    return None, size, False
            size *= POLL_FALL
        return None, size, True

    def run(self):
        """Searches, and goes on from what a poll or a new simplex around the best finds, until neither finds anything better,
        or the new simplex finds a better one only within SPREAD of it."""
        first = [STEP] * len(self.limits)
        best, why = self.pass_(self.start, first)
        while why == "converged":
            better, size, whole = self.poll(best)
            if better is not None:
                best, why = self.pass_(better[1], self.steps(size))
                continue
            if not whole:
                return best, "max_iterations"
            again, why = self.pass_(best[1], first)
            if not again[0] > best[0]:
                return best, why
            if within_spread(again[1], best[1]):
                return again, why
            best = again
        return best, why

    def at_bounds(self, point):
        """The coordinates of `point` that lie on a bound."""
        return [k for k, t in enumerate(point) if t in self.limits[k]]


LO, HI = [100.0, 1e-12], [1e5, 1e-8]
BEST_MARGIN = 2e4 * 2.0 * math.pi * 1e4 * 1e-9 - 1.0


def real(point):
    """The `r` and `c` of a candidate of `size_rc`."""
    return [l + t * (h - l) for t, l, h in zip(point, LO, HI)]


def searched_rc(r0, c0):
    """T32: maximize bw_margin = 2e4 * 2 pi r c - 1 with area_margin = 1 - (r / 2e4 + c / 2e-9) >= 0.
    r in [100, 1e5], c in [1e-12, 1e-8]; optimum r = 1e4, c = 1e-9 (the product r c under a linear budget)."""
    def rank(point):
        r, c = real(point)
        area = 1.0 - (r / 2e4 + c / 2e-9)
        if area < 0.0:
            return (1, area)
        return (2, 2e4 * 2.0 * math.pi * r * c - 1.0)

    search = Search(rank, [(r0 - LO[0]) / (HI[0] - LO[0]), (c0 - LO[1]) / (HI[1] - LO[1])], [BOX, BOX], 400)
    return (search, *search.run())


def size_rc(r0, c0):
    """The search from one start."""
    search, (key, point), why = searched_rc(r0, c0)
    r, c = real(point)
    print(f"size_rc from r = {r0!r}, c = {c0!r}: r = {r!r} (1e4, off {abs(r - 1e4) / 1e4:.2e}), c = {c!r} (1e-9, off {abs(c - 1e-9) / 1e-9:.2e})")
    on_bound = [("r", "c")[k] for k in search.at_bounds(point)]
    print(f"  bw_margin {key[1]!r} (closed form {BEST_MARGIN!r}), {search.count} candidates, {why}, on a bound: {on_bound}")


def size_rc_grid():
    """The search from 5 by 5 starts, each param log-spaced over its box."""
    ends = [searched_rc(10.0 ** (2 + 3 * i / 4), 10.0 ** (j - 12)) for i in range(5) for j in range(5)]
    reached = sum(key[0] == 2 and abs(key[1] - BEST_MARGIN) <= 0.01 * BEST_MARGIN for _, (key, _), _ in ends)
    false_ends = sum(why == "converged" and key[1] < 0.99 * BEST_MARGIN for _, (key, _), why in ends)
    counts = sorted(search.count for search, _, _ in ends)
    print(f"size_rc from 25 starts: {reached} within 1 % of the best margin, {false_ends} converged elsewhere, candidates mean {sum(counts) / 25:.0f}, median {counts[12]}, most {counts[-1]}")


def centre():
    """T35: a comparator whose threshold `vth` has an offset of sigma 10 mV, required to trip inside 0.5 V +- 15 mV;
    400 draws, seed 11, the same draws at every candidate. The yield is highest with `vth` at 0.5."""
    def rank(point):
        vth = point[0]
        inside = sum(1 for k in range(400) if abs(vth + 0.010 * deviate(unit(word(11, k, "Top.cmp.offset"))) - 0.5) < 0.015)
        return (2, inside / 400.0)

    search = Search(rank, [0.49], [BOX], 200)
    (key, point), why = search.run()
    at_centre = rank([0.5])[1]
    exact = math.erf(1.5 / math.sqrt(2.0))
    error = math.sqrt(exact * (1.0 - exact) / 400.0)
    print(f"centre: vth = {point[0]!r}, yield {key[1]!r}; at 0.5 {at_centre!r}; at the start {rank([0.49])[1]!r}")
    print(f"  closed form {exact!r}, {abs(key[1] - exact) / error:.2f} standard errors off (bound 6); {search.count} candidates, {why}")


def noisy(point):
    """The bowl of highest point (0.31, 0.57) with a noise of 1e-9 that the bits of the coordinates choose."""
    bits = 0
    for t in point:
        bits = ((bits * 1000003) ^ struct.unpack("<Q", struct.pack("<d", t))[0]) * 0x9E3779B97F4A7C15 % 2**64
    x, y = point[0] - 0.31, point[1] - 0.57
    return (2, -(x * x + y * y) + 1e-9 * ((bits >> 11) / 2**53 - 0.5))


def narrow_floor(point):
    """A narrow floor with steep sides whose lowest point is (0.7, 0.3), along (0.8, 0.6)."""
    x, y = point[0] - 0.7, point[1] - 0.3
    along, across = 0.8 * x + 0.6 * y, abs(0.6 * x - 0.8 * y)
    return (2, -(100.0 * across + along * along))


def bowls():
    """The bowls of the unit tests of `search.rs`, from (0.9, 0.1): highest at (0.3, 0.6), then cut by x + y <= 0.5."""
    bowl = lambda p: (2, -((p[0] - 0.3) ** 2 + (p[1] - 0.6) ** 2))
    cut = lambda p: (1, 0.5 - p[0] - p[1]) if p[0] + p[1] > 0.5 else bowl(p)
    for name, rank, bound in (("bowl", bowl, 400), ("bowl cut", cut, 400), ("bowl, 3 iterations", bowl, 3)):
        search = Search(rank, [0.9, 0.1], [BOX, BOX], bound)
        (_, point), why = search.run()
        print(f"{name}: {point!r}, {search.count} candidates, {why}")
    for name, rank, start in (("bowl with noise", noisy, [0.9, 0.1]), ("narrow floor", narrow_floor, [0.9, 0.9])):
        search = Search(rank, start, [BOX, BOX], 400)
        (_, point), why = search.run()
        print(f"{name}: {point!r}, {search.count} candidates, {why}")
    # a low top at 0.1 where the simplex converges, and a higher one at 0.35 that only the poll sees
    two_tops = lambda p: (2, 1.0 - abs(p[0] - 0.35)) if p[0] > 0.3 else (2, -abs(p[0] - 0.1))
    search = Search(two_tops, [0.1], [BOX], 400)
    (_, point), why = search.run()
    print(f"two tops: {point!r}, {search.count} candidates, {why}")


if __name__ == "__main__":
    size_rc(2e3, 2e-10)
    size_rc(1e5, 2e-10)
    size_rc_grid()
    centre()
    bowls()
