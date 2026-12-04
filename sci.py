#!/usr/bin/env python3
"""Sci: a small functional language for scientific and complex-number maths.

    python3 sci.py                 interactive prompt
    python3 sci.py file.sci        run a script
    python3 sci.py -c "sqrt(-4)"   run one line
"""

import cmath
import math
import re
import sys
from functools import reduce

import special


class SciError(Exception):
    pass


STOP = [False]   # a host program sets STOP[0] = True to interrupt a running script


# --------------------------------------------------------------------- lexer

TOKEN = re.compile(r"""
    (?P<space>[ \t\r]+|\#[^\n]*)
  | (?P<newline>[\n;])
  | (?P<num>(?:\d+(?:\.\d+)?|\.\d+)(?:[eE][+-]?\d+)?)(?P<imag>i(?![A-Za-z0-9_]))?
  | (?P<name>[A-Za-z_π][A-Za-z0-9_]*)
  | (?P<str>"[^"\n]*")
  | (?P<op>\|>|->|\.\.|==|!=|<=|>=|[-+*/%^!<>=(),\[\]])
""", re.VERBOSE)

KEYWORDS = {"if", "then", "else", "let", "in", "and", "or", "not"}
# A line ending with one of these, or starting with one of those, continues.
OPEN_END = {"+", "-", "*", "/", "%", "^", "=", "->", "|>", ",", "==", "!=", "<", ">",
            "<=", ">=", "..", "if", "then", "else", "let", "in", "and", "or", "not"}
OPEN_START = {"|>", "then", "else", "in", "and", "or"}


def lex(source):
    tokens, pos, depth = [], 0, 0
    while pos < len(source):
        match = TOKEN.match(source, pos)
        if not match:
            line = source.count("\n", 0, pos) + 1
            raise SciError(f"line {line}: unexpected character {source[pos]!r}")
        pos = match.end()
        line = source.count("\n", 0, match.start()) + 1
        if match["space"]:
            continue
        if match["newline"]:
            if depth == 0:
                tokens.append(("end", None, line))
            continue
        if match["num"]:
            text = match["num"]
            value = float(text) if any(c in text for c in ".eE") else int(text)
            if match["imag"]:
                value = complex(0, value)
            tokens.append(("num", value, line))
            # implicit multiplication: 2x, 3(x + 1)
            if pos < len(source) and (source[pos] in "(π_" or source[pos].isalpha()):
                tokens.append(("*", "*", line))
        elif match["name"]:
            word = match["name"]
            word = "pi" if word == "π" else word
            tokens.append((word if word in KEYWORDS else "name", word, line))
        elif match["str"]:
            tokens.append(("str", match["str"][1:-1], line))
        else:
            op = match["op"]
            depth += (op in "([") - (op in ")]")
            tokens.append((op, op, line))
    cleaned = []
    for index, token in enumerate(tokens):
        if token[0] == "end":
            following = next((t[0] for t in tokens[index + 1:] if t[0] != "end"), None)
            if (cleaned and cleaned[-1][0] in OPEN_END) or following in OPEN_START:
                continue
        cleaned.append(token)
    cleaned.append(("eof", None, source.count("\n") + 1))
    return cleaned


# -------------------------------------------------------------------- parser

class Parser:
    def __init__(self, source):
        self.tokens, self.pos = lex(source), 0

    def peek(self, offset=0):
        return self.tokens[min(self.pos + offset, len(self.tokens) - 1)][0]

    def take(self, kind=None):
        token = self.tokens[self.pos]
        if kind and token[0] != kind:
            found = {"end": "end of line", "eof": "end of input"}.get(token[0], token[1])
            raise SciError(f"line {token[2]}: expected '{kind}' but found '{found}'")
        self.pos += 1
        return token[1]

    def accept(self, kind):
        if self.peek() == kind:
            self.pos += 1
            return True
        return False

    def program(self):
        statements = []
        while self.peek() != "eof":
            if self.accept("end"):
                continue
            statements.append(self.statement())
            if self.peek() != "eof":
                self.take("end")
        return statements

    def statement(self):
        if self.peek() == "name":
            if self.peek(1) == "=":
                name = self.take()
                self.take("=")
                return ("define", name, self.expr())
            if self.peek(1) == "(" and self.after_parens(1) == "=":
                name = self.take()
                params = self.params()
                self.take("=")
                return ("define", name, ("lambda", params, self.expr()))
        return self.expr()

    def after_parens(self, offset):
        """Kind of the token following the bracket group starting at offset."""
        depth = 0
        while self.peek(offset) != "eof":
            depth += (self.peek(offset) == "(") - (self.peek(offset) == ")")
            offset += 1
            if depth == 0:
                break
        return self.peek(offset)

    def params(self):
        self.take("(")
        names = []
        while not self.accept(")"):
            names.append(self.take("name"))
            if self.peek() != ")":
                self.take(",")
        return names

    def expr(self):
        if self.accept("if"):
            test = self.expr()
            self.take("then")
            yes = self.expr()
            self.take("else")
            return ("if", test, yes, self.expr())
        if self.accept("let"):
            name = self.take("name")
            if self.peek() == "(":
                params = self.params()
                self.take("=")
                value = ("lambda", params, self.expr())
            else:
                self.take("=")
                value = self.expr()
            self.take("in")
            return ("let", name, value, self.expr())
        if self.peek() == "name" and self.peek(1) == "->":
            name = self.take()
            self.take("->")
            return ("lambda", [name], self.expr())
        if self.peek() == "(" and self.after_parens(0) == "->":
            params = self.params()
            self.take("->")
            return ("lambda", params, self.expr())
        return self.pipe()

    def pipe(self):
        value = self.logic_or()
        while self.accept("|>"):
            target = self.logic_or()
            if target[0] == "call":   # xs |> map(f)  means  map(f, xs)
                value = ("call", target[1], target[2] + [value])
            else:                     # x |> f  means  f(x)
                value = ("call", target, [value])
        return value

    def logic_or(self):
        value = self.logic_and()
        while self.accept("or"):
            value = ("if", value, ("const", True), self.logic_and())
        return value

    def logic_and(self):
        value = self.logic_not()
        while self.accept("and"):
            value = ("if", value, self.logic_not(), ("const", False))
        return value

    def logic_not(self):
        if self.accept("not"):
            return ("not", self.logic_not())
        return self.comparison()

    def comparison(self):
        value = self.span()
        if self.peek() in ("==", "!=", "<", ">", "<=", ">="):
            op = self.take()
            value = ("binary", op, value, self.span())
        return value

    def span(self):
        value = self.additive()
        if self.accept(".."):
            value = ("binary", "..", value, self.additive())
        return value

    def additive(self):
        value = self.multiplicative()
        while self.peek() in ("+", "-"):
            op = self.take()
            value = ("binary", op, value, self.multiplicative())
        return value

    def multiplicative(self):
        value = self.unary()
        while self.peek() in ("*", "/", "%"):
            op = self.take()
            value = ("binary", op, value, self.unary())
        return value

    def unary(self):
        if self.accept("-"):
            return ("negate", self.unary())
        return self.power()

    def power(self):
        value = self.postfix()
        if self.accept("^"):
            value = ("binary", "^", value, self.unary())
        return value

    def postfix(self):
        value = self.primary()
        while True:
            if self.accept("("):
                value = ("call", value, self.items(")"))
            elif self.accept("["):
                index = self.expr()
                self.take("]")
                value = ("index", value, index)
            elif self.accept("!"):
                value = ("call", ("name", "factorial"), [value])
            else:
                return value

    def items(self, closer):
        found = []
        while not self.accept(closer):
            found.append(self.expr())
            if self.peek() != closer:
                self.take(",")
        return found

    def primary(self):
        kind = self.peek()
        if kind in ("num", "str"):
            return ("const", self.take())
        if kind == "name":
            return ("name", self.take())
        if self.accept("("):
            value = self.expr()
            self.take(")")
            return value
        if self.accept("["):
            return ("list", self.items("]"))
        self.take("expression")


# ----------------------------------------------------------------- evaluator

class Function:
    def __init__(self, params, body, scope, name="lambda"):
        self.params, self.body, self.scope, self.name = params, body, scope, name

    def bind(self, args):
        if len(args) != len(self.params):
            raise SciError(f"{self.name} takes {len(self.params)} argument(s), got {len(args)}")
        return Scope(dict(zip(self.params, args)), self.scope)

    def __call__(self, *args):
        return evaluate(self.body, self.bind(args))


class Scope:
    def __init__(self, values, parent=None):
        self.values, self.parent = values, parent

    def find(self, name):
        scope = self
        while scope:
            if name in scope.values:
                return scope.values[name]
            scope = scope.parent
        raise SciError(f"unknown name '{name}'")


def evaluate(node, scope):
    while True:   # loop instead of recursing, so tail calls use no stack
        if STOP[0]:
            raise SciError("stopped")
        kind = node[0]
        if kind == "const":
            return node[1]
        if kind == "name":
            return scope.find(node[1])
        if kind == "binary":
            return binary(node[1], evaluate(node[2], scope), evaluate(node[3], scope))
        if kind == "negate":
            return binary("*", -1, evaluate(node[1], scope))
        if kind == "not":
            return not evaluate(node[1], scope)
        if kind == "list":
            return [evaluate(item, scope) for item in node[1]]
        if kind == "index":
            items, index = evaluate(node[1], scope), evaluate(node[2], scope)
            if not isinstance(items, list) or not isinstance(index, int):
                raise SciError("indexing needs a list and a whole number")
            if not -len(items) <= index < len(items):
                raise SciError(f"index {index} is out of range")
            return items[index]
        if kind == "lambda":
            return Function(node[1], node[2], scope)
        if kind == "define":
            value = evaluate(node[2], scope)
            if isinstance(value, Function) and value.name == "lambda":
                value.name = node[1]
            scope.values[node[1]] = value
            return None
        if kind == "if":
            node = node[2] if evaluate(node[1], scope) else node[3]
        elif kind == "let":
            scope = Scope({}, scope)
            scope.values[node[1]] = evaluate(node[2], scope)
            node = node[3]
        elif kind == "call":
            function = evaluate(node[1], scope)
            args = [evaluate(arg, scope) for arg in node[2]]
            if isinstance(function, Function):
                node, scope = function.body, function.bind(args)
            elif callable(function):
                return function(*args)
            else:
                raise SciError(f"{show(function)} is not a function")


def tidy(value):
    """Turn a complex number with no imaginary part back into a real one."""
    if isinstance(value, complex) and value.imag == 0:
        return value.real
    return value


def binary(op, a, b):
    if op == "==":
        return a == b
    if op == "!=":
        return a != b
    if isinstance(a, list) or isinstance(b, list):   # element by element
        if isinstance(a, list) and isinstance(b, list):
            if len(a) != len(b):
                raise SciError("lists must be the same length")
            return [binary(op, x, y) for x, y in zip(a, b)]
        if isinstance(a, list):
            return [binary(op, x, b) for x in a]
        return [binary(op, a, y) for y in b]
    if isinstance(a, str) and isinstance(b, str) and op == "+":
        return a + b
    if not isinstance(a, (int, float, complex)) or not isinstance(b, (int, float, complex)):
        raise SciError(f"cannot use '{op}' on {show(a)} and {show(b)}")
    if op in ("<", ">", "<=", ">=", "..", "%") and (isinstance(a, complex) or isinstance(b, complex)):
        raise SciError(f"'{op}' does not work on complex numbers")
    if op in ("/", "%") and b == 0:
        raise SciError("division by zero")
    if op == "^":
        return power(a, b)
    if op == "..":
        if not (isinstance(a, int) and isinstance(b, int)):
            raise SciError("'..' needs whole numbers")
        if b - a >= 1_000_000:
            raise SciError("range is too large")
        return list(range(a, b + 1))
    operations = {
        "+": lambda: a + b, "-": lambda: a - b, "*": lambda: a * b,
        "/": lambda: a / b, "%": lambda: a % b, "<": lambda: a < b,
        ">": lambda: a > b, "<=": lambda: a <= b, ">=": lambda: a >= b,
    }
    return tidy(operations[op]())


def power(a, b):
    if a == 0 and (isinstance(b, complex) or b < 0):
        raise SciError("zero cannot be raised to that power")
    if isinstance(a, int) and isinstance(b, int):
        if b >= 0 and (abs(a) < 2 or b * math.log2(abs(a)) < 10_000):
            return a ** b
        a = float(a)
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        if a < 0 and b != int(b):
            a = complex(a)        # (-8)^(1/3) has a complex principal value
    return tidy(a ** b)


# ------------------------------------------------------------------ builtins

def smart(real, complex_version):
    """Use real maths when possible, complex maths when needed. Maps over lists."""
    def function(x):
        if isinstance(x, list):
            return [function(item) for item in x]
        if not isinstance(x, complex):
            try:
                return real(x)
            except ValueError:
                pass
        return tidy(complex_version(x))
    return function


def log(x, base=10):
    natural = smart(math.log, cmath.log)
    return binary("/", natural(x), natural(base))


def factorial(n):
    if not isinstance(n, int) or not 0 <= n <= 2000:
        raise SciError("factorial needs a whole number from 0 to 2000")
    return math.factorial(n)


def diff(f, x):
    """Numerical derivative (five-point stencil)."""
    h = 1e-3 * max(1.0, abs(x))
    return tidy((-f(x + 2 * h) + 8 * f(x + h) - 8 * f(x - h) + f(x - 2 * h)) / (12 * h))


def integrate(f, a, b):
    """Adaptive Simpson's rule. The function may return complex values."""
    def simpson(lo, hi, flo, fmid, fhi):
        return (hi - lo) / 6 * (flo + 4 * fmid + fhi)

    def refine(lo, hi, flo, fmid, fhi, whole, tolerance, depth):
        mid = (lo + hi) / 2
        fleft, fright = f((lo + mid) / 2), f((mid + hi) / 2)
        left = simpson(lo, mid, flo, fleft, fmid)
        right = simpson(mid, hi, fmid, fright, fhi)
        error = left + right - whole
        # large values cannot meet an absolute tolerance, so a relative one also counts
        if abs(error) <= 15 * max(tolerance, 1e-12 * abs(left + right)):
            return left + right + error / 15
        budget[0] -= 1
        if depth >= 50 or budget[0] <= 0:
            raise SciError("integral did not converge")
        return (refine(lo, mid, flo, fleft, fmid, left, tolerance / 2, depth + 1)
                + refine(mid, hi, fmid, fright, fhi, right, tolerance / 2, depth + 1))

    budget, total = [100_000], 0
    width = (b - a) / 16
    for index in range(16):
        lo, hi = a + index * width, a + (index + 1) * width
        flo, fmid, fhi = f(lo), f((lo + hi) / 2), f(hi)
        total += refine(lo, hi, flo, fmid, fhi, simpson(lo, hi, flo, fmid, fhi), 1e-11 / 16, 0)
    return tidy(total)


def solve(f, guess):
    """Find x with f(x) = 0 by Newton's method. A complex guess finds complex roots."""
    x = guess
    for _ in range(200):
        value = f(x)
        if value == 0:
            return clean(x)
        h = 1e-7 * max(1.0, abs(x))
        slope = (f(x + h) - f(x - h)) / (2 * h)
        if slope == 0:
            x += 1e-3
            continue
        step = value / slope
        x = tidy(x - step)
        # the residual limit grows with the slope, as rounding noise in f(x) does
        if abs(step) < 1e-12 * max(1.0, abs(x)) and abs(f(x)) < 1e-6 * max(1.0, abs(slope)):
            return clean(x)
    raise SciError("solve did not converge; try another starting guess")


def roots(coefficients):
    """All roots of a polynomial, highest power first (Durand-Kerner)."""
    terms = list(coefficients)
    while terms and terms[0] == 0:
        terms.pop(0)
    if len(terms) < 2:
        raise SciError("roots needs a polynomial of degree 1 or more")
    zeros = 0   # trailing zero coefficients are exact roots at 0
    while terms[-1] == 0:
        terms.pop()
        zeros += 1
    terms = [t / terms[0] for t in terms]
    degree = len(terms) - 1
    radius = 1 + max((abs(t) for t in terms[1:]), default=0)
    found = [radius * cmath.exp(1j * (2 * math.pi * k / degree + 0.4)) for k in range(degree)]
    for _ in range(2000):
        largest = 0
        for k, x in enumerate(found):
            value = reduce(lambda total, term: total * x + term, terms, 0)
            below = math.prod((x - other for j, other in enumerate(found) if j != k), start=1)
            step = value / (below or 1e-12)
            found[k] = x - step
            largest = max(largest, abs(step) / max(1.0, abs(x)))
        if largest < 1e-14:
            break
    return sorted((clean(x) for x in found + [0.0] * zeros), key=lambda z: (z.real, z.imag))


def clean(value, tolerance=1e-10):
    """Remove floating-point noise such as 2.0000000000001 or 1e-17i."""
    # near zero the limit shrinks with the value, so small answers are not lost
    zero = min(tolerance, max(tolerance * abs(value), 1e-15))

    def part(x):
        near = round(x)
        return float(near) if abs(x - near) < (tolerance if near else zero) else x
    if isinstance(value, complex):
        return tidy(complex(part(value.real), part(value.imag)))
    return part(value)


def linsolve(matrix, vector):
    """Solve the linear system matrix * x = vector (real or complex)."""
    n = len(vector)
    if len(matrix) != n or any(len(row) != n for row in matrix):
        raise SciError("linsolve needs a square matrix matching the vector")
    rows = []
    for row, value in zip(matrix, vector):
        scale = max(abs(x) for x in row) or 1   # so that equations of any size compare
        rows.append([x / scale for x in row] + [value / scale])
    for column in range(n):
        pivot = max(range(column, n), key=lambda r: abs(rows[r][column]))
        if abs(rows[pivot][column]) <= 1e-12:
            raise SciError("the system has no unique solution")
        rows[column], rows[pivot] = rows[pivot], rows[column]
        for r in range(n):
            if r != column:
                factor = rows[r][column] / rows[column][column]
                rows[r] = [x - factor * y for x, y in zip(rows[r], rows[column])]
    return [clean(tidy(rows[k][n] / rows[k][k])) for k in range(n)]


def ode(f, y0, t0, t1, steps):
    """Solve y' = f(t, y) with Runge-Kutta 4. y may be a number or a list."""
    if not isinstance(steps, int) or not 0 < steps <= 100_000:
        raise SciError("steps must be a whole number from 1 to 100000")
    h, y = (t1 - t0) / steps, y0

    def move(base, slope, amount):
        return binary("+", base, binary("*", slope, amount))

    for n in range(steps):
        t = t0 + n * h
        k1 = f(t, y)
        k2 = f(t + h / 2, move(y, k1, h / 2))
        k3 = f(t + h / 2, move(y, k2, h / 2))
        k4 = f(t + h, move(y, k3, h))
        slope = binary("+", binary("+", k1, k4), binary("*", binary("+", k2, k3), 2))
        y = move(y, slope, h / 6)
    return y


def show(value):
    if value is None:
        return ""
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, int):
        if value.bit_length() > 10_000:
            return format(math.log10(abs(value)), ".6g").join(("about 10^", ""))
        return str(value)
    if isinstance(value, float):
        return format(value, ".12g")
    if isinstance(value, complex):
        size = abs(value)
        real = 0.0 if abs(value.real) <= size * 1e-14 else value.real
        imag = 0.0 if abs(value.imag) <= size * 1e-14 else value.imag
        if imag == 0:
            return show(real)
        number = "" if abs(imag) == 1 else show(abs(imag))
        if real == 0:
            return f"{'-' if imag < 0 else ''}{number}i"
        return f"{show(real)} {'-' if imag < 0 else '+'} {number}i"
    if isinstance(value, list):
        return "[" + ", ".join(show(item) for item in value) + "]"
    if isinstance(value, str):
        return value
    if isinstance(value, Function):
        return f"<function {value.name}({', '.join(value.params)})>"
    return "<built-in function>"


def builtins(write=print):
    names = {
        "pi": math.pi, "e": math.e, "tau": math.tau, "inf": math.inf,
        "i": 1j, "true": True, "false": False,
    }
    for name in ("sin", "cos", "tan", "asin", "acos", "atan", "sinh", "cosh", "tanh",
                 "asinh", "acosh", "atanh", "exp", "sqrt"):
        names[name] = smart(getattr(math, name), getattr(cmath, name))
    names.update({
        "ln": smart(math.log, cmath.log), "log": log, "abs": abs,
        "re": lambda z: z.real, "im": lambda z: z.imag,
        "conj": lambda z: tidy(z.conjugate()), "arg": cmath.phase,
        "polar": lambda r, angle: tidy(cmath.rect(r, angle)),
        "floor": math.floor, "ceil": math.ceil, "round": round,
        "gcd": math.gcd, "factorial": factorial, "min": min, "max": max,
        "len": len, "sum": lambda xs: tidy(sum(xs)),
        "prod": lambda xs: tidy(math.prod(xs)), "sort": sorted,
        "reverse": lambda xs: xs[::-1], "concat": lambda a, b: a + b,
        "head": lambda xs: xs[0], "tail": lambda xs: xs[1:],
        "map": lambda f, xs: [f(x) for x in xs],
        "filter": lambda f, xs: [x for x in xs if f(x)],
        "reduce": lambda f, start, xs: reduce(f, xs, start),
        "zip": lambda a, b: [list(pair) for pair in zip(a, b)],
        "linspace": lambda a, b, n: [a + (b - a) * k / (n - 1) for k in range(n)],
        "diff": diff, "integrate": integrate, "solve": solve, "roots": roots,
        "linsolve": linsolve, "ode": ode,
        "print": lambda *values: write(" ".join(show(v) for v in values)),
    })
    names.update(special.names())
    return names


def new_scope(write=print):
    """A fresh set of variables. `write` receives each line from print(...)."""
    return Scope({}, Scope(builtins(write)))


def run(source, scope, echo):
    """Run source text. `echo` is called with the value of each bare expression."""
    try:
        for statement in Parser(source).program():
            value = evaluate(statement, scope)
            if value is not None:
                echo(value)
    except RecursionError:
        raise SciError("recursion is too deep")
    except ZeroDivisionError:
        raise SciError("division by zero")
    except OverflowError:
        raise SciError("number too large")
    except (ValueError, TypeError, IndexError, AttributeError) as error:
        raise SciError(f"bad value: {error}")


# ----------------------------------------------------------------------- main

HELP = """Examples:
  f(x) = x^3 - 2x + 1          define a function
  diff(f, 2)                   derivative at 2
  integrate(sin, 0, pi)        definite integral
  roots([1, 0, 4])             all roots of x^2 + 4
  solve(x -> cos(x) - x, 1)    solve an equation
  zeta(2), gamma(1 + i)        special functions
  1..5 |> map(x -> x^2) |> sum
Type :names to list everything, :quit to leave."""


def echo(value):
    print(show(value))


def prompt():
    try:
        import readline  # noqa: F401  (arrow keys and history)
    except ImportError:
        pass
    print("Sci: scientific functional language. Type :help for examples.")
    scope, pending = new_scope(), ""
    while True:
        try:
            line = input("...> " if pending else "sci> ")
        except EOFError:
            print()
            return
        except KeyboardInterrupt:
            print()
            pending = ""
            continue
        command = line.strip()
        if command in (":quit", ":q"):
            return
        if command == ":help":
            print(HELP)
            continue
        if command == ":names":
            print(" ".join(sorted(set(builtins()) | set(scope.values))))
            continue
        pending += line + "\n"
        try:
            tokens = lex(pending)
            open_brackets = sum((t[0] in "([") - (t[0] in ")]") for t in tokens if t[0] in ("(", ")", "[", "]"))
            unfinished = len(tokens) > 1 and tokens[-2][0] in OPEN_END
            if command and (open_brackets > 0 or unfinished):
                continue
            run(pending, scope, echo)
        except SciError as error:
            print("error:", error)
        except KeyboardInterrupt:
            print("stopped")
        pending = ""


def main(argv):
    sys.setrecursionlimit(20_000)
    if not argv:
        prompt()
        return 0
    try:
        if argv[0] == "-c" and len(argv) == 2:
            source = argv[1]
        else:
            with open(argv[0], encoding="utf-8") as handle:
                source = handle.read()
        run(source, new_scope(), echo)
    except (SciError, OSError) as error:
        print("error:", error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
