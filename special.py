"""Special functions, number theory and statistics for the Sci language."""

import cmath
import math
from fractions import Fraction
from functools import lru_cache

EULER_GAMMA = 0.5772156649015329
CATALAN = 0.9159655941772190
GOLDEN = (1 + math.sqrt(5)) / 2


def tidy(z):
    if isinstance(z, complex) and z.imag == 0:
        return z.real
    return z


def whole(n, name, low=0, high=10**6):
    if isinstance(n, float) and n.is_integer():
        n = int(n)
    if not isinstance(n, int) or not low <= n <= high:
        raise ValueError(f"{name} needs a whole number from {low} to {high}")
    return n


def is_pole(z):
    """True at 0, -1, -2, ..."""
    return z.imag == 0 and z.real <= 0 and z.real == math.floor(z.real)


# ------------------------------------------------------------- gamma family

LANCZOS = (0.99999999999980993, 676.5203681218851, -1259.1392167224028,
           771.32342877765313, -176.61502916214059, 12.507343278686905,
           -0.13857109526572012, 9.9843695780195716e-6, 1.5056327351493116e-7)


def gamma(z):
    if is_pole(z):
        raise ValueError(f"gamma has a pole at {z.real:g}")
    if not isinstance(z, complex):
        return math.gamma(z)
    if z.real < 0.5:   # reflection formula
        return tidy(math.pi / (cmath.sin(math.pi * z) * gamma(1 - z)))
    z -= 1
    total = LANCZOS[0] + sum(c / (z + k) for k, c in enumerate(LANCZOS[1:], 1))
    t = z + 7.5
    return tidy(math.sqrt(2 * math.pi) * cmath.exp((z + 0.5) * cmath.log(t) - t) * total)


def lgamma(x):
    """ln |gamma(x)| for real x."""
    if is_pole(x):
        raise ValueError(f"gamma has a pole at {x.real:g}")
    return math.lgamma(x)


def beta(a, b):
    positive = all(not isinstance(v, complex) and v > 0 for v in (a, b))
    if positive:   # logarithms avoid overflow
        return math.exp(math.lgamma(a) + math.lgamma(b) - math.lgamma(a + b))
    if is_pole(a + b) and not (is_pole(a) or is_pole(b)):
        return 0.0
    return tidy(gamma(a) * gamma(b) / gamma(a + b))


def digamma(z):
    """Derivative of ln gamma."""
    if is_pole(z):
        raise ValueError(f"digamma has a pole at {z.real:g}")
    if z.real < 0.5:
        return tidy(digamma(1 - z) - math.pi / cmath.tan(math.pi * z))
    total = 0
    while z.real < 10:
        total -= 1 / z
        z += 1
    s = 1 / (z * z)
    tail = s * (1/12 - s * (1/120 - s * (1/252 - s * (1/240 - s * (1/132 - s * 691/32760)))))
    log = cmath.log(z) if isinstance(z, complex) else math.log(z)
    return tidy(total + log - 1 / (2 * z) - tail)


# -------------------------------------------------------------- zeta family

@lru_cache(maxsize=None)
def bernoulli_fraction(n):
    if n == 0:
        return Fraction(1)
    total = sum(math.comb(n + 1, k) * bernoulli_fraction(k) for k in range(n))
    return -total / (n + 1)


def bernoulli(n):
    n = whole(n, "bernoulli", 0, 200)
    for k in range(n):   # fill the cache from the bottom, avoiding deep recursion
        bernoulli_fraction(k)
    value = bernoulli_fraction(n)
    return int(value) if value.denominator == 1 else float(value)


def zeta(s):
    """Riemann zeta function for real or complex s."""
    if s == 1:
        raise ValueError("zeta has a pole at 1")
    if abs(s.imag) > 100_000:
        raise ValueError("zeta: imaginary part is too large")
    if s.real < 0:
        if s.imag == 0 and s.real % 2 == 0:
            return 0.0   # the trivial zeros
        # functional equation
        sine = cmath.sin(math.pi * s / 2)
        value = 2 ** s * math.pi ** (s - 1) * sine * gamma(1 - s) * zeta(1 - s)
        return tidy(value if isinstance(s, complex) else value.real)
    # Euler-Maclaurin summation
    n = int(abs(s.imag)) + 20
    total = sum(k ** -s for k in range(1, n))
    total += n ** (1 - s) / (s - 1) + n ** -s / 2
    rising, power = s, n ** (-s - 1)
    for k in range(1, 13):
        bernoulli(2 * k)
        total += float(bernoulli_fraction(2 * k) / math.factorial(2 * k)) * rising * power
        rising *= (s + 2 * k - 1) * (s + 2 * k)
        power /= n * n
    return tidy(total)


def eta(s):
    """Dirichlet eta: the alternating zeta function."""
    if s == 1:
        return math.log(2)
    return tidy((1 - 2 ** (1 - s)) * zeta(s))


# ------------------------------------------------ error, Bessel, Lambert, ...

def erf(z):
    if not isinstance(z, complex):
        return math.erf(z)
    if abs(z) > 26:
        raise ValueError("erf: complex argument is too large")
    if abs(z) < 3 or abs(z.real) < 1:   # power series
        term, total = z, z
        for n in range(1, 2000):
            term *= -z * z / n
            total += term / (2 * n + 1)
            if abs(term) < 1e-17 * abs(total):
                break
        return tidy(2 / math.sqrt(math.pi) * total)
    if z.real < 0:
        return -erf(-z)
    fraction = z   # continued fraction for erfc
    for n in range(200, 0, -1):
        fraction = z + (n / 2) / fraction
    return tidy(1 - cmath.exp(-z * z) / (math.sqrt(math.pi) * fraction))


def erfc(z):
    return math.erfc(z) if not isinstance(z, complex) else tidy(1 - erf(z))


def besselj(n, x):
    """Bessel function of the first kind, whole-number order n."""
    n = whole(n, "besselj order", -1000, 1000)
    if abs(x) > 10_000:
        raise ValueError("besselj: argument is too large")
    steps = int(2 * (abs(x) + abs(n))) + 64
    sine, cosine = (cmath.sin, cmath.cos) if isinstance(x, complex) else (math.sin, math.cos)
    total = 0
    for k in range(steps + 1):
        angle = math.pi * k / steps
        weight = 0.5 if k in (0, steps) else 1
        total += weight * cosine(n * angle - x * sine(angle))
    return tidy(total / steps)


def lambertw(z):
    """Principal branch of w in w * e^w = z."""
    if z == 0:
        return 0.0
    branch = -1 / math.e
    if abs(z - branch) < 1e-15:
        return -1.0
    if abs(z - branch) < 0.3:
        p = cmath.sqrt(2 * (math.e * z + 1))
        w = -1 + p - p * p / 3
    elif abs(z) > 3:
        w = cmath.log(z) - cmath.log(cmath.log(z))
    else:
        w = cmath.log(1 + z)
    for _ in range(100):   # Halley's method
        grow = cmath.exp(w)
        error = w * grow - z
        step = error / (grow * (w + 1) - (w + 2) * error / (2 * w + 2))
        w -= step
        if abs(step) < 1e-15 * (1 + abs(w)):
            break
    if abs(w.imag) < 1e-14 and not isinstance(z, complex) and z > branch:
        return w.real
    return tidy(w)


def agm(a, b):
    """Arithmetic-geometric mean of two non-negative numbers."""
    if a < 0 or b < 0:
        raise ValueError("agm needs numbers that are not negative")
    for _ in range(60):
        a, b = (a + b) / 2, math.sqrt(a * b)
    return a


def ellipk(m):
    """Complete elliptic integral K(m), with m = k^2 < 1."""
    if m >= 1:
        raise ValueError("ellipk needs m < 1")
    return math.pi / (2 * agm(1, math.sqrt(1 - m)))


def ellipe(m):
    """Complete elliptic integral E(m), with m = k^2 <= 1."""
    if m > 1:
        raise ValueError("ellipe needs m <= 1")
    if m == 1:
        return 1.0
    a, b, total, weight = 1.0, math.sqrt(1 - m), m / 2, 0.5
    for _ in range(60):
        c = (a - b) / 2
        a, b = (a + b) / 2, math.sqrt(a * b)
        weight *= 2
        total += weight * c * c
    return math.pi / (2 * a) * (1 - total)


def legendre(n, x):
    n = whole(n, "legendre degree", 0, 10_000)
    previous, current = 1, x
    if n == 0:
        return 1
    for k in range(1, n):
        previous, current = current, ((2 * k + 1) * x * current - k * previous) / (k + 1)
    return tidy(current)


# ------------------------------------------------------------ number theory

def isprime(n):
    n = whole(n, "isprime", -10**24, 10**24)
    bases = (2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37)
    if n < 2:
        return False
    for p in bases:
        if n % p == 0:
            return n == p
    d, r = n - 1, 0
    while d % 2 == 0:
        d, r = d // 2, r + 1
    for a in bases:   # Miller-Rabin, exact for this range
        x = pow(a, d, n)
        if x in (1, n - 1):
            continue
        for _ in range(r - 1):
            x = x * x % n
            if x == n - 1:
                break
        else:
            return False
    return True


def primes(limit):
    """All primes up to limit."""
    limit = whole(limit, "primes", 0, 1_000_000)
    sieve = bytearray([1]) * (limit + 1)
    sieve[:2] = bytes(len(sieve[:2]))
    for p in range(2, math.isqrt(limit) + 1):
        if sieve[p]:
            sieve[p * p::p] = bytes(len(sieve[p * p::p]))
    return [k for k, flag in enumerate(sieve) if flag]


def factors(n):
    """Prime factors, smallest first."""
    n = whole(n, "factors", 1, 10**14)
    found, d = [], 2
    while d * d <= n:
        while n % d == 0:
            found.append(d)
            n //= d
        d += 1 if d == 2 else 2
    return found + ([n] if n > 1 else [])


def fibonacci(n):
    n = whole(n, "fibonacci", 0, 10_000)
    a, b = 0, 1
    for _ in range(n):
        a, b = b, a + b
    return a


def choose(n, k):
    return math.comb(whole(n, "choose", 0, 5000), whole(k, "choose", 0, 5000))


def permutations(n, k):
    return math.perm(whole(n, "perm", 0, 2000), whole(k, "perm", 0, 2000))


# --------------------------------------------------------------- statistics

def mean(xs):
    if not xs:
        raise ValueError("mean of an empty list")
    return tidy(sum(xs) / len(xs))


def median(xs):
    if not xs:
        raise ValueError("median of an empty list")
    ordered, half = sorted(xs), len(xs) // 2
    return ordered[half] if len(xs) % 2 else (ordered[half - 1] + ordered[half]) / 2


def variance(xs):
    """Sample variance (divides by n - 1)."""
    if len(xs) < 2:
        raise ValueError("variance needs at least 2 values")
    middle = mean(xs)
    return sum(abs(x - middle) ** 2 for x in xs) / (len(xs) - 1)


def normalpdf(x, mu=0, sigma=1):
    if sigma <= 0:
        raise ValueError("sigma must be positive")
    return math.exp(-((x - mu) / sigma) ** 2 / 2) / (sigma * math.sqrt(2 * math.pi))


def normalcdf(x, mu=0, sigma=1):
    if sigma <= 0:
        raise ValueError("sigma must be positive")
    return math.erfc((mu - x) / (sigma * math.sqrt(2))) / 2


def each(function):
    """Let a one-argument function work on lists too."""
    def apply(x):
        if isinstance(x, list):
            return [apply(item) for item in x]
        return function(x)
    return apply


def names():
    table = {"eulergamma": EULER_GAMMA, "catalan": CATALAN, "phi": GOLDEN}
    for function in (gamma, lgamma, digamma, zeta, eta, erf, erfc, lambertw,
                     ellipk, ellipe, bernoulli, isprime, fibonacci):
        table[function.__name__] = each(function)
    for function in (beta, besselj, agm, legendre, primes, factors, choose,
                     mean, median, variance, normalpdf, normalcdf):
        table[function.__name__] = function
    table["perm"] = permutations
    table["stdev"] = lambda xs: math.sqrt(variance(xs))
    return table
