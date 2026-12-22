"""The oracle of the optimizer of `sweeps-montecarlo-optimization` (design.md, "The search"): the bounded Nelder-Mead
search with the feasibility order, on the two problems the tests of T32 and T35 run. Run `python3 nelder_mead.py`.

A candidate is ranked by the key (class, score), larger is better:
  class 0  not simulated (a `where` refused it) or its run failed          score 0
  class 1  simulated, infeasible                                           score -(sum of the constraint shortfalls + failed requires)
  class 2  feasible                                                         score the objectives combined
Coordinates are normalized: (x - lo) / (hi - lo) for a param with both bounds, x / |x0| otherwise (x itself when x0 = 0).
A coordinate outside [0, 1] of a bounded param is clipped before the candidate is ranked.
"""
import math

from draws import deviate, unit, word

REFLECT, EXPAND, CONTRACT, SHRINK = 1.0, 2.0, 0.5, 0.5
STEP = 0.05
SPREAD = 1e-6


class Search:
    def __init__(self, rank, start, bounded, max_iterations):
        self.rank, self.bounded, self.max_iterations = rank, bounded, max_iterations
        self.count = 0
        self.start = start

    def clip(self, point):
        return [min(1.0, max(0.0, t)) if b else t for t, b in zip(point, self.bounded)]

    def judge(self, point):
        point = self.clip(point)
        self.count += 1
        return (self.rank(point), point)

    def simplex(self, origin):
        vertices = [self.judge(origin)]
        for k in range(len(origin)):
            moved = list(origin)
            moved[k] = moved[k] + STEP if not self.bounded[k] or moved[k] + STEP <= 1.0 else moved[k] - STEP
            vertices.append(self.judge(moved))
        return vertices

    def pass_(self, origin):
        """One search from `origin`: the best vertex and why it stopped."""
        vertices = self.simplex(origin)
        n = len(origin)
        iterations = 0
        while True:
            vertices.sort(key=lambda v: v[0], reverse=True)
            best = vertices[0][1]
            spread = max(max(abs(a - b) for a, b in zip(v[1], best)) for v in vertices[1:])
            if spread <= SPREAD:
                return vertices[0], "converged"
            if iterations >= self.max_iterations:
                return vertices[0], "max_iterations"
            iterations += 1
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

    def run(self):
        """Searches, then again from each best vertex until a search does not improve on the one before."""
        best, why = self.pass_(self.start)
        while why == "converged":
            again, why_again = self.pass_(best[1])
            if not again[0] > best[0]:
                return best, "converged"
            best, why = again, why_again
        return best, why


def size_rc():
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

    start = [(2e3 - lo[0]) / (hi[0] - lo[0]), (2e-10 - lo[1]) / (hi[1] - lo[1])]
    search = Search(rank, start, [True, True], 400)
    (key, point), why = search.run()
    r, c = real(point)
    print(f"size_rc: r = {r!r} (1e4, off {abs(r - 1e4) / 1e4:.2e}), c = {c!r} (1e-9, off {abs(c - 1e-9) / 1e-9:.2e})")
    print(f"  bw_margin {key[1]!r} (closed form {2e4 * 2 * math.pi * 1e4 * 1e-9 - 1!r}), {search.count} candidates, {why}")


def centre():
    """T35: a comparator whose threshold `vth` has an offset of sigma 10 mV, required to trip inside 0.5 V +- 15 mV;
    400 draws, seed 11, the same draws at every candidate. The yield is highest with `vth` at 0.5."""
    def rank(point):
        vth = point[0]
        inside = sum(1 for k in range(400) if abs(vth + 0.010 * deviate(unit(word(11, k, "Top.cmp.offset"))) - 0.5) < 0.015)
        return (2, inside / 400.0)

    search = Search(rank, [0.49], [True], 200)
    (key, point), why = search.run()
    at_centre = rank([0.5])[1]
    exact = math.erf(1.5 / math.sqrt(2.0))
    error = math.sqrt(exact * (1.0 - exact) / 400.0)
    print(f"centre: vth = {point[0]!r}, yield {key[1]!r}; at 0.5 {at_centre!r}; at the start {rank([0.49])[1]!r}")
    print(f"  closed form {exact!r}, {abs(key[1] - exact) / error:.2f} standard errors off (bound 6); {search.count} candidates, {why}")


if __name__ == "__main__":
    size_rc()
    centre()
