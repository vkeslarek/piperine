"""The step after a jump (design.md, "The rate of a solution"), run with `python3 -B`.

The RC of saltation.py after its source dropped at the crossing t*. The step that reads the jump is backward Euler, as
`TrBdf2::jump_coefficients` makes it, and the steps after it are TR-BDF2. Each printed number is the relative error of dx/dR at the
fixed time of a row against the closed form. `secant`: the motion of the end taken by the step's own derivative in its length.
`rate`: taken by dx/dt from three back-substitutions of the last stage's matrix. The second table ends the step after the
jump at a timer whose time does not move, where the source comes back: an error made there stays in the run.
"""
import math

G = 2 - math.sqrt(2)
C, VS, VTH, R = 1e-6, 1.0, 0.6, 1e3


def edge(r):
    return -r * C * math.log(1 - VTH / VS)


def falling(t, r):
    return VTH * math.exp(-(t - edge(r)) / (r * C))


def derivative(f):
    e = R * 1e-4
    return (8 * (f(R + e) - f(R - e)) - (f(R + 2 * e) - f(R - 2 * e))) / (12 * e)


def stages(q, i, dq, di, h, dh, source, jump):
    """The last stage of a step: its solution and current, their tangents, and the weight of its charge."""
    slope = lambda v: (v - source) / R**2
    if jump:
        c = 1 / h
        x = (source / R + c * q) / (c * C + 1 / R)
        current = c * (C * x - q)
        dx = (c * dq + current * dh / h + slope(x)) / (c * C + 1 / R)
        return x, current, dx, c * (C * dx - dq) - current * dh / h, c
    c = 2 / (G * h)
    y = (source / R + c * q + i) / (c * C + 1 / R)
    dy = (c * dq + di + c * (C * y - q) * dh / h + slope(y)) / (c * C + 1 / R)
    d0, d1 = (1 - G) * h, G * h
    c0, c1, c2 = (2 * d0 + d1) / (d0 * h), -h / (d0 * d1), d0 / (d1 * h)
    x = (source / R - c1 * C * y - c2 * q) / (c0 * C + 1 / R)
    current = c0 * C * x + c1 * C * y + c2 * q
    dx = (-c1 * C * dy - c2 * dq + current * dh / h + slope(x)) / (c0 * C + 1 / R)
    return x, current, dx, c0 * C * dx + c1 * C * dy + c2 * dq - current * dh / h, c0


def run(h0, rows, by_rate, timer=None):
    t, x, tau, source, jump, i, di = edge(R), VTH, edge(R) / R, 0.0, True, 0.0, 0.0
    q, dq, out = C * x, 0.0, []
    while len(out) < rows:
        ends = timer is not None and source == 0.0 and t + h0 >= timer
        h = timer - t if ends else h0
        x, current, a, da, c0 = stages(q, i, dq, di, h, 0, source, jump)
        _, _, moved, dmoved, _ = stages(q, i, dq, di, h, 1, source, jump)
        rate = moved - a
        if jump and by_rate:
            matrix = c0 * C + 1 / R
            one = c0 * current / matrix
            two = c0 * C * one / matrix
            rate = 3 * one - 3 * two + c0 * C * two / matrix
        # every end here is a fixed time: the motion the step started with ends in it
        dx, di = a - rate * tau, da - (dmoved - da) * tau
        t, tau, q, dq, i, jump = t + h, 0.0, C * x, C * dx, current, False
        if ends:
            source, jump = VS, True
            continue
        out.append((t, dx))
    return out


for title, share in (("rows 1, 2, 10 and the last", None), ("the same, after a timer inside the first step", 0.6)):
    print(title)
    for h in (4e-5, 1e-5, 2.5e-6):
        timer = None if share is None else edge(R) + share * h
        back = lambda t, r: falling(t, r) if timer is None else VS + (falling(timer, r) - VS) * math.exp(-(t - timer) / (r * C))
        for name, by_rate in (("secant", False), ("rate", True)):
            rows = run(h, round(8e-4 / h), by_rate, timer)
            errors = [value / derivative(lambda r: back(t, r)) - 1 for t, value in (rows[0], rows[1], rows[9], rows[-1])]
            print(f"  h = {h:.1e}  {name:6s} " + "  ".join(f"{e:+.1e}" for e in errors))
