# Complex equations in Sci.  Run with:  python3 sci.py complex.sci

print("--- 1. quadratic with complex coefficients: z^2 - (3 + 2i)z + 6i = 0")
quadratic(a, b, c) =
    let d = sqrt(b^2 - 4a*c) in
    [(-b + d) / (2a), (-b - d) / (2a)]
q(z) = z^2 - (3 + 2i)*z + 6i
answers = quadratic(1, -(3 + 2i), 6i)
print("roots:", answers)
print("check:", answers |> map(q))

print("--- 2. polynomials")
print("z^4 + 4 = 0:", roots([1, 0, 0, 0, 4]))
print("z^6 = 1:", roots([1, 0, 0, 0, 0, 0, -1]))
print("z^3 + (1 - i)z + 2i = 0:", roots([1, 0, 1 - i, 2i]))

print("--- 3. all n-th roots of any number")
nth_roots(w, n) =
    0..(n - 1) |> map(k -> polar(abs(w)^(1/n), (arg(w) + tau*k) / n))
cube = nth_roots(8i, 3)
print("cube roots of 8i:", cube)

print("--- 4. transcendental equations")
print("exp(z) = -1 :", solve(z -> exp(z) + 1, 3i))
a = solve(z -> sin(z) - 2, 1.5 + 1i)
print("sin(z) = 2  :", a, "  check:", sin(a))
b = solve(z -> z * exp(z) - 1i, 0.5 + 0.5i)
print("z e^z = i   :", b, "  check:", b * exp(b))
c = solve(z -> exp(z) - z, 0.5 + 1i)        # no real solution exists
print("exp(z) = z  :", c, "  check:", exp(c))

print("--- 5. linear system, 3 unknowns")
A = [[2,  1i,     0],
     [1i, 3,      1 - 1i],
     [0,  1 + 1i, 4]]
rhs = [1, 2i, 3]
x = linsolve(A, rhs)
dot(u, v) = zip(u, v) |> map(p -> p[0] * p[1]) |> sum
print("x     =", x)
print("check =", A |> map(row -> dot(row, x)))

print("--- 6. AC circuit: series R, L, C at 50 Hz, 230 V")
R = 100
L = 0.5
C = 20e-6
w = tau * 50
Z = R + 1i*w*L + 1 / (1i*w*C)
current = 230 / Z
print("impedance (ohm):", Z)
print("current (A):", abs(current), " phase (deg):", arg(current) * 180 / pi)
resonance = 1 / (tau * sqrt(L*C))
print("resonant frequency (Hz):", resonance)

print("--- 7. contour integrals around the unit circle")
contour(f) = integrate(t -> f(exp(i*t)) * i * exp(i*t), 0, tau)
print("of 1/z       :", contour(z -> 1/z), "  (theory: 2 pi i)")
print("of exp(z)/z^2:", contour(z -> exp(z) / z^2), "  (theory: 2 pi i)")
print("of z^2       :", contour(z -> z^2), "  (theory: 0)")

print("--- 8. complex derivative of exp(z) sin(z) at 1 + i")
g(z) = exp(z) * sin(z)
z0 = 1 + 1i
print("numerical:", diff(g, z0))
print("exact    :", exp(z0) * (sin(z0) + cos(z0)))

print("--- 9. complex differential equation: y' = (-1 + 2i) y, y(0) = 1")
print("numerical:", ode((t, y) -> (-1 + 2i) * y, 1, 0, 2, 400))
print("exact    :", exp((-1 + 2i) * 2))

print("--- 10. discrete Fourier transform")
dft(xs) =
    let n = len(xs) in
    0..(n - 1) |> map(k ->
        0..(n - 1) |> map(m -> xs[m] * exp(-tau*i*k*m / n)) |> sum)
signal = 0..7 |> map(m -> cos(tau * m / 8))
print("magnitudes:", dft(signal) |> map(abs))

print("--- 11. Mandelbrot set: steps before z -> z^2 + c escapes (max 100)")
escape(c, z, n) =
    if n == 100 or abs(z) > 2 then n
    else escape(c, z^2 + c, n + 1)
points = [0, -1, 1, 0.3 + 0.5i, -0.75 + 0.2i]
print("points:", points)
print("steps :", points |> map(c -> escape(c, 0, 0)))
