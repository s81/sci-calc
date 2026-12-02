# Well-known functions and formulas.  Run with:  python3 sci.py special.sci

print("--- gamma function")
print("gamma(5) = 4! =", gamma(5))
print("gamma(1/2) =", gamma(0.5), " sqrt(pi) =", sqrt(pi))
print("gamma(1 + i) =", gamma(1 + 1i))
z = 0.3 + 0.4i
print("reflection:", gamma(z) * gamma(1 - z), "=", pi / sin(pi*z))

print("--- Stirling's approximation of 20!")
stirling(n) = sqrt(2 * pi * n) * (n / e)^n
print("exact:", 20!, " Stirling:", stirling(20))

print("--- Riemann zeta function")
print("zeta(2) =", zeta(2), " pi^2/6 =", pi^2 / 6)
print("zeta(4) =", zeta(4), " pi^4/90 =", pi^4 / 90)
print("zeta(-1) =", zeta(-1), " -1/12 =", -1/12)
print("zeta(3), Apery's constant =", zeta(3))
zero = solve(zeta, 0.5 + 14i)
print("first non-trivial zero:", zero)

print("--- Euler product over primes, close to zeta(2)")
print(primes(10000) |> map(p -> 1 / (1 - p^(-2))) |> prod)

print("--- related functions")
print("eta(1) = ln 2:", eta(1), ln(2))
print("beta(2, 3) =", beta(2, 3))
print("digamma(1) = -eulergamma:", digamma(1), -eulergamma)

print("--- error function and the normal distribution")
print("erf(1) =", erf(1), "  erf(1 + i) =", erf(1 + 1i))
print("within 1 sigma:", normalcdf(1) - normalcdf(-1))
print("Gaussian integral:", integrate(x -> exp(-x^2), -6, 6), sqrt(pi))

print("--- Bessel, Lambert W, elliptic, Legendre")
print("J0 first zero:", solve(x -> besselj(0, x), 2.4))
print("lambertw(1) =", lambertw(1), "  solves w e^w = 1")
pendulum(length, angle) = 4 * sqrt(length / 9.80665) * ellipk(sin(angle/2)^2)
print("period of a 1 m pendulum swung to 90 degrees (s):", pendulum(1, pi/2))
print("legendre P3(0.5) =", legendre(3, 0.5))

print("--- numbers")
print("primes up to 50:", primes(50))
print("factors of 360:", factors(360))
print("is 2^31 - 1 prime?", isprime(2^31 - 1))
print("10 choose 3 =", choose(10, 3), "  fibonacci(50) =", fibonacci(50))
print("golden ratio:", phi, "~", fibonacci(31) / fibonacci(30))
print("bernoulli 0..6:", bernoulli(0..6))

print("--- statistics")
data = [2, 4, 4, 4, 5, 5, 7, 9]
print("mean:", mean(data), " median:", median(data), " stdev:", stdev(data))

print("--- classic formulas written in Sci")
quadratic(a, b, c) = let d = sqrt(b^2 - 4a*c) in [(-b + d)/(2a), (-b - d)/(2a)]
heron(a, b, c) = let s = (a + b + c)/2 in sqrt(s*(s - a)*(s - b)*(s - c))
kepler(a) = tau * sqrt(a^3 / (6.6743e-11 * 1.989e30))
print("quadratic x^2 - x - 1:", quadratic(1, -1, -1))
print("Heron, 3-4-5 triangle:", heron(3, 4, 5))
print("Kepler, Earth's year (days):", kepler(1.496e11) / 86400)
