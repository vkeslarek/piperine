"""The differentiated steps of design.md, checked on the smallest circuit with an event (run with `python3 -B`).

A capacitor C charges from 0 through R towards VS until it crosses VTH at t*; the source then drops to 0.
Closed forms: t* = -R C ln(1 - VTH/VS), dt*/dR = t*/R,
x(T) = VTH VS / (VS - VTH) exp(-T / (R C)), dx(T)/dR = x(T) T / (R^2 C).

Every step is differentiated as computed, in R and in its own length. `carry` keeps the motion of the event through
the backward-Euler step that reads the jump, so the next TR-BDF2 step absorbs it; without it that step absorbs it.
The design carries nothing since its first review: it moves the end of that step by the rate of `rate.py`, next to this file.
"""
import math

GAMMA = 2 - math.sqrt(2)
C, VS, VTH, STOP, R = 1e-6, 1.0, 0.6, 2e-3, 1e3


class Run:
    def __init__(self, r, h, carry):
        self.r, self.h, self.carry = r, h, carry

    def flow(self, x, source):
        return (source - x) / (self.r * C)

    def step(self, x, dx, h, dh, source, euler):
        """One step and its tangent: `dx` the tangent of `x`, `dh` that of the length."""
        a, slope = 1 / (self.r * C), lambda v: -(source - v) / (self.r**2 * C)
        if euler:
            y = (x + h * a * source) / (1 + h * a)
            return y, (dx + dh * self.flow(y, source) + h * slope(y)) / (1 + h * a)
        g, dg, f0 = GAMMA * h / 2, GAMMA * dh / 2, self.flow(x, source)
        y = (x + g * f0 + g * a * source) / (1 + g * a)
        dy = (dx + dg * (f0 + self.flow(y, source)) + g * (slope(x) - a * dx + slope(y))) / (1 + g * a)
        c1, c0, b = 1 / (GAMMA * (2 - GAMMA)), (1 - GAMMA) ** 2 / (GAMMA * (2 - GAMMA)), (1 - GAMMA) / (2 - GAMMA)
        z = (c1 * y - c0 * x + b * h * a * source) / (1 + b * h * a)
        return z, (c1 * dy - c0 * dx + b * dh * self.flow(z, source) + b * h * slope(z)) / (1 + b * h * a)

    def run(self):
        """x(STOP), its tangent, and the tangent of the crossing time."""
        t = x = dx = tau = 0.0
        source, crossed, euler, motion = VS, False, False, None
        while t < STOP * (1 - 1e-13):
            h = min(self.h, STOP - t)
            if not crossed and self.step(x, dx, h, 0, source, euler)[0] >= VTH:
                low, high = 0.0, h
                for _ in range(200):
                    middle = (low + high) / 2
                    low, high = (middle, high) if self.step(x, dx, middle, 0, source, euler)[0] < VTH else (low, middle)
                x_new, base = self.step(x, dx, high, -tau, source, euler)
                direction = self.step(x, dx, high, 1 - tau, source, euler)[1] - base
                motion = -base / direction
                x, dx, t, tau = x_new, base + direction * motion, t + high, motion
                crossed, source, euler = True, 0.0, True
                continue
            tau_new = tau if euler and self.carry else 0.0
            x, dx = self.step(x, dx, h, tau_new - tau, source, euler)
            t, tau, euler = t + h, tau_new, False
        return x, dx, motion


exact = VTH * VS / (VS - VTH) * math.exp(-STOP / (R * C)) * STOP / (R * R * C)
edge = -C * math.log(1 - VTH / VS)
print(f"dx(T)/dR = {exact:.9e}   dt*/dR = {edge:.9e}")
for h in (4e-5, 2e-5, 1e-5, 5e-6):
    carried, absorbed = Run(R, h, True).run(), Run(R, h, False).run()
    estimate = lambda d: (Run(R + d, h, True).run()[0] - Run(R - d, h, True).run()[0]) / (2 * d)
    print(f"h = {h:.0e}  carried {carried[1] / exact - 1:+.1e}  absorbed at once {absorbed[1] / exact - 1:+.1e}  "
          f"edge {carried[2] / edge - 1:+.1e}  finite difference {estimate(R * 1e-3) / carried[1] - 1:+.1e} "
          f"and at half {estimate(R * 5e-4) / carried[1] - 1:+.1e}")
