# foo

- `calculator.py`: scientific calculator with a window (`python3 calculator.py`),
  with a **Sci language** tab (`sci_panel.py`): write code, press Ctrl+Enter to run
- `sci.py`: the Sci language (below)
- `examples.sci`: example Sci script
- `complex.sci`: complex equation examples
- `special.py`: special functions used by Sci
- `special.sci`: examples of well-known functions and formulas
- `rust/`: the calculator, Sci language and special functions rewritten in Rust

# Rust version

Build once, from the `foo/rust` folder:

```bash
~/.cargo/bin/cargo build --release
```

Then, from the `foo` folder:

```bash
rust/target/release/calculator            # the window
rust/target/release/sci special.sci       # a script (no argument: prompt)
```

`~/.cargo/bin/cargo test --release` runs the tests. The window uses the egui
toolkit. The example scripts are built into it, so rebuild after editing them.

# Sci

A small functional language for scientific and complex-number maths.
Python only (`sci.py` and `special.py`), no extra packages.

```bash
python3 sci.py                  # interactive prompt
python3 sci.py examples.sci     # run a script
python3 sci.py -c "roots([1, 0, 4])"
```

## Syntax

| Feature | Example |
|---|---|
| Comment | `# text` |
| Value | `a = 5` |
| Function | `f(x, y) = x^2 + y` |
| Lambda | `x -> 2x`, `(x, y) -> x + y` |
| Local value | `let r = 2 in pi * r^2` |
| Condition | `if x > 0 then x else -x` |
| Logic | `and`, `or`, `not`, `== != < > <= >=` |
| Complex number | `3 + 4i`, `i` |
| Implicit multiply | `2x`, `3(x + 1)` |
| List, index | `[1, 2, 3]`, `xs[0]`, `xs[-1]` |
| Range (inclusive) | `1..10` |
| List arithmetic | `[1, 2] * 3`, `[1, 2] + [3, 4]` |
| Pipe | `x \|> f` is `f(x)`; `xs \|> map(g)` is `map(g, xs)` |

Statements end at a new line or `;`. A line continues if it is inside brackets,
ends with an operator, or the next line starts with `|>`, `then`, `else`,
`in`, `and` or `or`. Calls in tail position do not use up the stack, so use
recursion where other languages use loops.

## Built-in functions

- **Maths:** `sin cos tan asin acos atan sinh cosh tanh asinh acosh atanh exp ln sqrt abs`,
  `log(x)` (base 10), `log(x, base)`, `floor ceil round min max gcd factorial` (or `n!`)
- **Complex:** `re im conj arg polar(r, angle)`
- **Lists:** `map(f, xs)`, `filter(f, xs)`, `reduce(f, start, xs)`, `sum prod len sort reverse`,
  `head tail concat zip linspace(a, b, n)`
- **Constants:** `pi e tau i inf true false`
- **Output:** `print(...)`

Angles are in radians.

## Special functions

| Group | Functions |
|---|---|
| Gamma | `gamma(z)`, `lgamma(x)`, `digamma(z)`, `beta(a, b)` |
| Zeta | `zeta(s)` (Riemann), `eta(s)` (Dirichlet), `bernoulli(n)` |
| Others | `erf erfc lambertw` (real or complex), `besselj(n, x)`, `legendre(n, x)`, `ellipk(m) ellipe(m)` (real), `agm(a, b)` |
| Numbers | `isprime(n)`, `primes(limit)`, `factors(n)`, `fibonacci(n)`, `choose(n, k)`, `perm(n, k)` |
| Statistics | `mean median variance stdev` (sample), `normalpdf(x, mu, sigma)`, `normalcdf(x, mu, sigma)` |
| Constants | `eulergamma`, `catalan`, `phi` |

`gamma`, `zeta`, `eta`, `digamma` accept complex numbers. Accuracy drops for
very large arguments.

## Equation tools

| Call | Result |
|---|---|
| `solve(f, guess)` | one `x` where `f(x) = 0`; use a complex guess for complex roots |
| `roots([a, b, c])` | all roots of `a x^2 + b x + c` (any degree) |
| `linsolve(A, b)` | solution of the linear system `A x = b` |
| `diff(f, x)` | derivative of `f` at `x` |
| `integrate(f, a, b)` | definite integral |
| `ode(f, y0, t0, t1, steps)` | `y(t1)` for `y' = f(t, y)`; `y` may be a list |

These are numerical methods, so answers are approximate. Repeated roots are
less accurate than simple ones, and integrals with singularities may fail.

## License

MIT, see [LICENSE](LICENSE).
