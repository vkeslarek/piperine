"""The oracle of the optimizer of `sweeps-montecarlo-optimization` (design.md, "The search"): the bounded Nelder-Mead
search with the feasibility order, on the two problems the tests of T32 and T35 run. Run `python3 nelder_mead.py`.

A candidate is ranked by the key (class, score), larger is better:
  class 0  not simulated (a `where` refused it) or its run failed          score 0
  class 1  simulated, infeasible                                           score -(sum of the constraint shortfalls + failed requires)
  class 2  feasible                                                         score the objectives combined
Coordinates are normalized: (x - lo) / (hi - lo) for a param with both bounds, x / |x0| otherwise (x itself when x0 = 0).
A coordinate outside the limits of its param is clipped before the candidate is ranked: [0, 1] with both bounds, the one bound
in the same unit with one.

A simplex can collapse where no optimum is, so its convergence is not believed: a restart from the best vertex, then a poll of
the best along each coordinate, must both find nothing better. `max_iterations` bounds the whole search: the iterations of
every simplex and each candidate of a poll.
"""
import math

from draws import deviate, unit, word

REFLECT, EXPAND, CONTRACT, SHRINK = 1.0, 2.0, 0.5, 0.5
STEP = 0.05
SPREAD = 1e-6
POLL_SIZES, POLL_START, POLL_FALL = 5, 0.25, 0.25
BOX, FREE = (0.0, 1.0), (None, None)


class Search:
    def __init__(self, rank, start, limits, max_iterations):
        self.rank, self.limits, self.left = rank, limits, max_iterations
        self.count = 0
        self.start = start

    def clip(self, point):
        raised = [t if lo is None else max(lo, t) for t, (lo, _) in zip(point, self.limits)]
        return [t if hi is None else min(hi, t) for t, (_, hi) in zip(raised, self.limits)]

    def judge(self, point):
        point = self.clip(point)
        self.count += 1
        return (self.rank(point), point)

    def simplex(self, origin):
        vertices = [self.judge(origin)]
        for k, (_, hi) in enumerate(self.limits):
            moved = list(origin)
            moved[k] = moved[k] + STEP if hi is None or moved[k] + STEP <= hi else moved[k] - STEP
            vertices.append(self.judge(moved))
        return vertices

    def pass_(self, origin):
        """One search from `origin`: the best vertex and why it stopped."""
        vertices = self.simplex(origin)
        n = len(origin)
        while True:
            vertices.sort(key=lambda v: v[0], reverse=True)
            best = vertices[0][1]
            spread = max(max(abs(a - b) for a, b in zip(v[1], best)) for v in vertices[1:])
            if spread <= SPREAD:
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

    def poll(self, best):
        """The best of the first ring around `best` that has a better candidate, and whether every ring was judged. A ring is
        `best` moved by one size up, then down, along each coordinate; the sizes fall from a quarter of the box, or of the first
        step for a coordinate without one."""
        size = POLL_START
        for _ in range(POLL_SIZES):
            ring = []
            for k, (lo, hi) in enumerate(self.limits):
                step = size * (1.0 if lo is not None and hi is not None else STEP)
                for moved in (best[1][k] + step, best[1][k] - step):
                    point = self.clip(best[1][:k] + [moved] + best[1][k + 1:])
                    if point != best[1]:
                        ring.append(point)
            allowed = ring[:self.left]
            self.left -= len(allowed)
            found = max((self.judge(p) for p in allowed), key=lambda v: v[0], default=best)
            if found[0] > best[0]:
                return found, True
            if len(allowed) < len(ring):
                return None, False
            size *= POLL_FALL
        return None, True

    def run(self):
        """Searches, and starts again from what a restart or a poll finds, until neither finds anything better."""
        best, why = self.pass_(self.start)
        while why == "converged":
            again, why_again = self.pass_(best[1])
            if again[0] > best[0]:
                best, why = again, why_again
                continue
            if why_again != "converged":
                return best, why_again
            better, whole = self.poll(best)
            if better is None:
                return best, "converged" if whole else "max_iterations"
            best, why = self.pass_(better[1])
        return best, why

    def at_bounds(self, point):
        """The coordinates of `point` that lie on a bound."""
        return [k for k, t in enumerate(point) if t in self.limits[k]]


def size_rc(r0=2e3, c0=2e-10):
    """T32: maximize bw_margin = 2e4 * 2 pi r c - 1 with area_margin = 1 - (r / 2e4 + c / 2e-9) >= 0.
    r in [100, 1e5], c in [1e-12, 1e-8]; optimum r = 1e4, c = 1e-9 (the product r c under a linear budget)."""
    lo, hi = [100.0, 1e-12], [1e5, 1e-8]
    real = lambda p: [l + t * (h - l) for t, l, h in zip(p, lo, hi)]

    def rank(point):
        r, c = real(point)
        area = 1.0 - (r / 2e4 + c / 2e-9)
        if area < 0.0:
            return (1, area)
        return (2, 2e4 * 2.0 * math.pi * r * c - 1.0)

    start = [(r0 - lo[0]) / (hi[0] - lo[0]), (c0 - lo[1]) / (hi[1] - lo[1])]
    search = Search(rank, start, [BOX, BOX], 400)
    (key, point), why = search.run()
    r, c = real(point)
    print(f"size_rc from r = {r0!r}, c = {c0!r}: r = {r!r} (1e4, off {abs(r - 1e4) / 1e4:.2e}), c = {c!r} (1e-9, off {abs(c - 1e-9) / 1e-9:.2e})")
    print(f"  bw_margin {key[1]!r} (closed form {2e4 * 2 * math.pi * 1e4 * 1e-9 - 1!r}), {search.count} candidates, {why}, on a bound: {[('r', 'c')[k] for k in search.at_bounds(point)]}")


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


def bowls():
    """The bowls of the unit tests of `search.rs`, from (0.9, 0.1): highest at (0.3, 0.6), then cut by x + y <= 0.5."""
    bowl = lambda p: (2, -((p[0] - 0.3) ** 2 + (p[1] - 0.6) ** 2))
    cut = lambda p: (1, 0.5 - p[0] - p[1]) if p[0] + p[1] > 0.5 else bowl(p)
    for name, rank, bound in (("bowl", bowl, 400), ("bowl cut", cut, 400), ("bowl, 3 iterations", bowl, 3)):
        search = Search(rank, [0.9, 0.1], [BOX, BOX], bound)
        (_, point), why = search.run()
        print(f"{name}: {point!r}, {search.count} candidates, {why}")
    # a low top at 0.1 where the simplex converges, and a higher one at 0.35 that only the poll sees
    two_tops = lambda p: (2, 1.0 - abs(p[0] - 0.35)) if p[0] > 0.3 else (2, -abs(p[0] - 0.1))
    search = Search(two_tops, [0.1], [BOX], 400)
    (_, point), why = search.run()
    print(f"two tops: {point!r}, {search.count} candidates, {why}")


if __name__ == "__main__":
    size_rc()
    size_rc(1e5)
    centre()
    bowls()
