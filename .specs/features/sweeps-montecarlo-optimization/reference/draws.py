"""The oracle of the Monte Carlo generator of `sweeps-montecarlo-optimization` (design.md, "The generator").

Run `python3 draws.py`: it prints every value the tests of T21, T22 and T27 pin. Nothing here is read by the build; the
Rust code is written from design.md and held to these numbers.

word(seed, draw, label) = mix(mix(mix(seed + GOLDEN) ^ draw) ^ fnv1a64(label)), the SplitMix64 finalizer three times.
unit(word)              = ((word >> 11) + 0.5) * 2**-53, at most the largest float below 1: in (0, 1), never 0 and never 1.
deviate(u)              = Wichura's AS241 PPND16, the inverse of the normal distribution; only + - * / for |u - 0.5| <= 0.425.
"""
import math
import statistics

MASK = (1 << 64) - 1
GOLDEN = 0x9E3779B97F4A7C15


def mix(z):
    z &= MASK
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & MASK
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & MASK
    return z ^ (z >> 31)


def fnv1a64(text):
    h = 0xCBF29CE484222325
    for byte in text.encode("utf-8"):
        h = ((h ^ byte) * 0x100000001B3) & MASK
    return h


def word(seed, draw, label):
    return mix(mix(mix((seed + GOLDEN) & MASK) ^ draw) ^ fnv1a64(label))


def unit(w):
    # the middle of the last cell rounds to 1.0: the largest float below 1 takes its place
    return min(((w >> 11) + 0.5) * 2.0 ** -53, math.nextafter(1.0, 0.0))


A = [3.3871328727963666080e0, 1.3314166789178437745e2, 1.9715909503065514427e3, 1.3731693765509461125e4,
     4.5921953931549871457e4, 6.7265770927008700853e4, 3.3430575583588128105e4, 2.5090809287301226727e3]
B = [1.0, 4.2313330701600911252e1, 6.8718700749205790830e2, 5.3941960214247511077e3, 2.1213794301586595867e4,
     3.9307895800092710610e4, 2.8729085735721942674e4, 5.2264952788528545610e3]
C = [1.42343711074968357734e0, 4.63033784615654529590e0, 5.76949722146069140550e0, 3.64784832476320460504e0,
     1.27045825245236838258e0, 2.41780725177450611770e-1, 2.27238449892691845833e-2, 7.74545014278341407640e-4]
D = [1.0, 2.05319162663775882187e0, 1.67638483018380384940e0, 6.89767334985100004550e-1, 1.48103976427480074590e-1,
     1.51986665636164571966e-2, 5.47593808499534494600e-4, 1.05075007164441684324e-9]
E = [6.65790464350110377720e0, 5.46378491116411436990e0, 1.78482653991729133580e0, 2.96560571828504891230e-1,
     2.65321895265761230930e-2, 1.24266094738807843860e-3, 2.71155556874348757815e-5, 2.01033439929228813265e-7]
F = [1.0, 5.99832206555887937690e-1, 1.36929880922735805310e-1, 1.48753612908506148525e-2, 7.86869131145613259100e-4,
     1.84631831751005468180e-5, 1.42151175831644588870e-7, 2.04426310338993978564e-15]


def horner(coefficients, r):
    """coefficients[7] * r**7 + ... + coefficients[0], highest first, one multiply and one add per step."""
    value = coefficients[7]
    for k in range(6, -1, -1):
        value = value * r + coefficients[k]
    return value


def deviate(u):
    q = u - 0.5
    if abs(q) <= 0.425:
        r = 0.180625 - q * q
        return q * horner(A, r) / horner(B, r)
    r = u if q < 0.0 else 1.0 - u
    r = math.sqrt(-math.log(r))
    if r <= 5.0:
        r = r - 1.6
        value = horner(C, r) / horner(D, r)
    else:
        r = r - 5.0
        value = horner(E, r) / horner(F, r)
    return -value if q < 0.0 else value


def show(name, value):
    print(f"{name} = {value!r}  bits 0x{int.from_bytes(__import__('struct').pack('>d', value), 'big'):016x}")


if __name__ == "__main__":
    # SplitMix64's published vector: the stream of seed 1234567 is mix(seed + k * GOLDEN)
    stream = [mix((1234567 + k * GOLDEN) & MASK) for k in range(1, 4)]
    print("splitmix64(1234567) =", stream)
    assert stream == [6457827717110365317, 3203168211198807973, 9817491932198370423]
    print("fnv1a64('') =", hex(fnv1a64("")), " fnv1a64('a') =", hex(fnv1a64("a")))
    assert fnv1a64("a") == 0xAF63DC4C8601EC8C
    for u in [0.5, 0.25, 0.975, 0.001, 1e-12]:
        mine, theirs = deviate(u), statistics.NormalDist().inv_cdf(u)
        print(f"deviate({u}) = {mine!r}  statistics: {theirs!r}")
        assert mine == theirs or abs(mine - theirs) <= 4e-16 * abs(theirs)
    print()
    show("unit of the last word", unit(MASK))
    show("  deviate", deviate(unit(MASK)))
    for label in ["Top.r1.r", "Top.r2.r", "Resistor::r"]:
        for draw in range(3):
            w = word(7, draw, label)
            u = unit(w)
            print(f"word(7, {draw}, {label!r}) = {w}")
            show("  unit", u)
            show("  deviate", deviate(u))
    print()
    # the divider of T27: vout = vin * r2 / (r1 + r2), r1 = r2 = 1 k, vin = 1 V, 1 % normal on each, 1000 draws, seed 7
    outs = []
    for draw in range(1000):
        r1 = 1e3 + 1e3 * 0.01 * deviate(unit(word(7, draw, "Top.r1.r")))
        r2 = 1e3 + 1e3 * 0.01 * deviate(unit(word(7, draw, "Top.r2.r")))
        outs.append(r2 / (r1 + r2))
    mean, deviation = statistics.fmean(outs), statistics.stdev(outs)
    closed = math.sqrt(2.0) * 0.01 / 4.0
    print(f"divider: mean {mean!r}, standard deviation {deviation!r}, closed form {closed!r}")
    print(f"  deviation off by {abs(deviation - closed) / (closed / math.sqrt(2 * 999)):.3f} standard errors (bound 6)")
    print(f"  mean off by {abs(mean - 0.5) / (closed / math.sqrt(1000)):.3f} standard errors (bound 6)")
    first = [1e3 + 1e3 * 0.01 * deviate(unit(word(7, 0, label))) for label in ("Top.r1.r", "Top.r2.r")]
    show("draw 0 r1", first[0])
    show("draw 0 r2", first[1])
    inside = sum(1 for v in outs if abs(v - 0.5) < 0.005)
    print(f"  draws with |vout - 0.5| < 0.005: {inside} of 1000, yield {inside / 1000!r}")
