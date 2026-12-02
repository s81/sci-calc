# Run with:  python3 sci.py examples.sci

print("--- complex numbers")
z = 3 + 4i
print("z =", z, " |z| =", abs(z), " arg =", arg(z))
print("sqrt(-9) =", sqrt(-9))
print("e^(i*pi) + 1 =", exp(i*pi) + 1)      # tiny rounding error, close to 0

print("--- functions")
f(x) = x^3 - 2x - 5
square = x -> x^2
print("f(3) =", f(3))

fact(n, total) = if n <= 1 then total else fact(n - 1, total * n)
print("20! =", fact(20, 1))

compose(g, h) = x -> g(h(x))
print("(square after f)(3) =", compose(square, f)(3))

print("--- lists and pipes")
total = 1..10
    |> filter(n -> n % 2 == 0)
    |> map(square)
    |> sum
print("sum of even squares =", total)

print("--- equations")
print("real root of f:", solve(f, 2))
print("all roots of f:", roots([1, 0, -2, -5]))
print("roots of x^2 + 2x + 5:", roots([1, 2, 5]))
print("cos(x) = x at", solve(x -> cos(x) - x, 1))
print("z^2 = i at", solve(z -> z^2 - i, 1 + 1i))

print("--- linear systems")
# 2x + y = 5,  x - 3y = -1
print("x, y =", linsolve([[2, 1], [1, -3]], [5, -1]))
print("complex:", linsolve([[1, 1i], [1i, 1]], [2, 0]))

print("--- calculus")
print("d/dx sin(x) at 0 =", diff(sin, 0))
print("integral of exp(-x^2), -5..5 =", integrate(x -> exp(-x^2), -5, 5))
print("sqrt(pi) =", sqrt(pi))

print("--- differential equations")
# y' = y, y(0) = 1, so y(1) = e
print("y(1) =", ode((t, y) -> y, 1, 0, 1, 100))
# harmonic oscillator, state = [position, velocity], one full period
swing(t, s) = [s[1], -s[0]]
print("after one period:", ode(swing, [1, 0], 0, tau, 200))
