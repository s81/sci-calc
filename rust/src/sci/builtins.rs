//! Built-in names: maths, lists, equation tools and special functions.

use std::collections::HashMap;
use std::f64::consts::{E, PI, TAU};

use num_bigint::BigInt;
use num_complex::Complex64;
use num_integer::Integer;
use num_traits::{FromPrimitive, One, Signed, ToPrimitive};

use super::branch;
use super::eval::Interp;
use super::value::{binary, int, list, show, tidy, Num, Value};
use super::Result;
use crate::special;

pub type Run = fn(&mut Interp, &[Value]) -> Result<Value>;

#[derive(Debug)]
pub struct Builtin {
    pub name: &'static str,
    pub run: Run,
}

// ------------------------------------------------------------ argument helpers

fn take<const N: usize>(name: &str, args: &[Value]) -> Result<[Value; N]> {
    <[Value; N]>::try_from(args.to_vec())
        .map_err(|_| format!("{name} takes {N} argument(s), got {}", args.len()))
}

fn items(value: &Value) -> Result<&[Value]> {
    match value {
        Value::List(items) => Ok(items),
        other => Err(format!("expected a list, got {}", show(other))),
    }
}

/// A whole number within limits; floats such as 3.0 are accepted.
fn whole(value: &Value, name: &str, low: i128, high: i128) -> Result<i128> {
    let n = match value {
        Value::Int(n) => n.to_i128(),
        Value::Bool(b) => Some(*b as i128),
        Value::Float(x) if x.fract() == 0.0 => x.to_i128(),
        _ => None,
    };
    match n {
        Some(n) if (low..=high).contains(&n) => Ok(n),
        _ => Err(format!("{name} needs a whole number from {low} to {high}")),
    }
}

fn integer(value: &Value, name: &str) -> Result<BigInt> {
    match value {
        Value::Int(n) => Ok(n.clone()),
        Value::Bool(b) => Ok(BigInt::from(*b as u8)),
        _ => Err(format!("{name} needs whole numbers")),
    }
}

/// Apply a one-argument function to a number, or to every item of a list.
fn each(interp: &Interp, value: &Value, f: &dyn Fn(&Value) -> Result<Value>) -> Result<Value> {
    interp.check_stop()?;
    match value {
        Value::List(xs) => xs.iter().map(|x| each(interp, x, f)).collect::<Result<_>>().map(list),
        other => f(other),
    }
}

fn finite(z: Complex64, from: Complex64) -> Result<Complex64> {
    let ok = |c: Complex64| c.re.is_finite() && c.im.is_finite();
    if !ok(z) && ok(from) {
        Err("bad value: math domain error".into())
    } else {
        Ok(z)
    }
}

/// Use real maths when possible, complex maths when needed.
fn smart_value(x: &Value, real: fn(f64) -> f64, complex: fn(Complex64) -> Complex64) -> Result<Value> {
    if !matches!(x, Value::Complex(_)) {
        let v = x.real()?;
        let result = real(v);
        if result.is_finite() || !v.is_finite() {
            return Ok(Value::Float(result));
        }
        if result.is_infinite() && v.abs() > 1.0 {
            return Err("number too large".into());
        }
    }
    let z = x.complex()?;
    finite(complex(z), z).map(tidy)
}

macro_rules! smart {
    ($name:literal, $real:expr, $complex:expr) => {
        Builtin {
            name: $name,
            run: |interp, args| {
                let [x] = take($name, args)?;
                each(interp, &x, &|v| smart_value(v, $real, $complex))
            },
        }
    };
}

// ------------------------------------------------------------- special values

/// A one-argument special function that accepts real or complex input.
fn special_one(
    interp: &Interp,
    name: &str,
    args: &[Value],
    f: fn(Complex64) -> special::Out,
) -> Result<Value> {
    let [x] = take(name, args)?;
    each(interp, &x, &|v| {
        let z = v.complex()?;
        let result = f(z)?;
        if !matches!(v, Value::Complex(_)) && result.im == 0.0 {
            Ok(Value::Float(result.re))
        } else {
            Ok(tidy(result))
        }
    })
}

/// A one-argument function of a real number.
fn real_one(interp: &Interp, name: &str, args: &[Value], f: fn(f64) -> special::Real) -> Result<Value> {
    let [x] = take(name, args)?;
    each(interp, &x, &|v| f(v.real()?).map(Value::Float))
}

// ---------------------------------------------------------------------- tools

fn sample(interp: &mut Interp, f: &Value, x: Complex64) -> Result<Complex64> {
    interp.call(f, vec![tidy(x)])?.complex()
}

fn real_number(x: f64) -> Complex64 {
    Complex64::new(x, 0.0)
}

fn diff(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    let [f, x] = take("diff", args)?;
    let x = x.complex()?;
    let h = 1e-3 * x.norm().max(1.0);
    let a = sample(interp, &f, x + 2.0 * h)?;
    let b = sample(interp, &f, x + h)?;
    let c = sample(interp, &f, x - h)?;
    let d = sample(interp, &f, x - 2.0 * h)?;
    Ok(tidy((-a + 8.0 * b - 8.0 * c + d) / (12.0 * h)))
}

struct Simpson {
    f: Value,
    budget: i64,
}

impl Simpson {
    fn rule(lo: Complex64, hi: Complex64, a: Complex64, b: Complex64, c: Complex64) -> Complex64 {
        (hi - lo) / 6.0 * (a + 4.0 * b + c)
    }

    #[allow(clippy::too_many_arguments)]
    fn refine(
        &mut self,
        interp: &mut Interp,
        lo: Complex64,
        hi: Complex64,
        flo: Complex64,
        fmid: Complex64,
        fhi: Complex64,
        whole: Complex64,
        tolerance: f64,
        depth: u32,
    ) -> Result<Complex64> {
        let mid = (lo + hi) / 2.0;
        let fleft = sample(interp, &self.f, (lo + mid) / 2.0)?;
        let fright = sample(interp, &self.f, (mid + hi) / 2.0)?;
        let left = Self::rule(lo, mid, flo, fleft, fmid);
        let right = Self::rule(mid, hi, fmid, fright, fhi);
        let error = left + right - whole;
        // large values cannot meet an absolute tolerance, so a relative one also counts
        if error.norm() <= 15.0 * tolerance.max(1e-12 * (left + right).norm()) {
            return Ok(left + right + error / 15.0);
        }
        self.budget -= 1;
        if depth >= 50 || self.budget <= 0 {
            return Err("integral did not converge".into());
        }
        let a = self.refine(interp, lo, mid, flo, fleft, fmid, left, tolerance / 2.0, depth + 1)?;
        let b = self.refine(interp, mid, hi, fmid, fright, fhi, right, tolerance / 2.0, depth + 1)?;
        Ok(a + b)
    }
}

fn integrate(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    let [f, a, b] = take("integrate", args)?;
    let (a, b) = (a.complex()?, b.complex()?);
    let mut work = Simpson { f: f.clone(), budget: 100_000 };
    let width = (b - a) / 16.0;
    let mut total = real_number(0.0);
    for k in 0..16 {
        let lo = a + width * k as f64;
        let hi = a + width * (k + 1) as f64;
        let flo = sample(interp, &f, lo)?;
        let fmid = sample(interp, &f, (lo + hi) / 2.0)?;
        let fhi = sample(interp, &f, hi)?;
        let first = Simpson::rule(lo, hi, flo, fmid, fhi);
        total += work.refine(interp, lo, hi, flo, fmid, fhi, first, 1e-11 / 16.0, 0)?;
    }
    Ok(tidy(total))
}

/// Remove floating-point noise such as 2.0000000000001 or 1e-17i.
pub fn clean(z: Complex64) -> Value {
    // near zero the limit shrinks with the value, so small answers are not lost
    let zero = (1e-10 * z.norm()).clamp(1e-15, 1e-10);
    let part = |x: f64| {
        let near = x.round();
        if (x - near).abs() < if near == 0.0 { zero } else { 1e-10 } {
            near + 0.0
        } else {
            x
        }
    };
    tidy(Complex64::new(part(z.re), part(z.im)))
}

fn solve(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    let [f, guess] = take("solve", args)?;
    let mut x = guess.complex()?;
    for _ in 0..200 {
        let value = sample(interp, &f, x)?;
        if value.norm() == 0.0 {
            return Ok(clean(x));
        }
        let h = 1e-7 * x.norm().max(1.0);
        let slope = (sample(interp, &f, x + h)? - sample(interp, &f, x - h)?) / (2.0 * h);
        if slope.norm() == 0.0 {
            x += 1e-3;
            continue;
        }
        let step = value / slope;
        x -= step;
        if !(x.re.is_finite() && x.im.is_finite()) {
            break;
        }
        // the residual limit grows with the slope, as rounding noise in f(x) does
        if step.norm() < 1e-12 * x.norm().max(1.0) && sample(interp, &f, x)?.norm() < 1e-6 * slope.norm().max(1.0) {
            return Ok(clean(x));
        }
    }
    Err("solve did not converge; try another starting guess".into())
}

fn roots(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    let [coefficients] = take("roots", args)?;
    let mut terms: Vec<Complex64> = items(&coefficients)?.iter().map(Value::complex).collect::<Result<_>>()?;
    let leading = terms.iter().position(|t| t.norm() != 0.0).unwrap_or(terms.len());
    terms.drain(..leading);
    if terms.len() < 2 {
        return Err("roots needs a polynomial of degree 1 or more".into());
    }
    if terms.len() > 201 {
        return Err("roots: the degree is too large".into());
    }
    let mut zeros = 0; // trailing zero coefficients are exact roots at 0
    while terms.last().is_some_and(|t| t.norm() == 0.0) {
        terms.pop();
        zeros += 1;
    }
    let first = terms[0];
    for t in &mut terms {
        *t = super::value::divide(*t, first);
    }
    let degree = terms.len() - 1;
    let radius = 1.0 + terms[1..].iter().map(|t| t.norm()).fold(0.0, f64::max);
    let mut found: Vec<Complex64> =
        (0..degree).map(|k| Complex64::from_polar(radius, TAU * k as f64 / degree as f64 + 0.4)).collect();
    for _ in 0..2000 {
        interp.check_stop()?;
        let mut largest: f64 = 0.0;
        for k in 0..degree {
            let x = found[k];
            let value = terms.iter().fold(real_number(0.0), |total, t| total * x + t);
            let mut below = real_number(1.0);
            for (j, other) in found.iter().enumerate() {
                if j != k {
                    below *= x - other;
                }
            }
            if below.norm() == 0.0 {
                below = real_number(1e-12);
            }
            let step = value / below;
            found[k] = x - step;
            largest = largest.max(step.norm() / x.norm().max(1.0));
        }
        if largest < 1e-14 {
            break;
        }
    }
    let mut cleaned: Vec<(Complex64, Value)> = found
        .into_iter()
        .chain(std::iter::repeat_n(real_number(0.0), zeros))
        .map(|z| {
            let value = clean(z);
            value.complex().map(|c| (c, value))
        })
        .collect::<Result<_>>()?;
    cleaned.sort_by(|a, b| a.0.re.total_cmp(&b.0.re).then(a.0.im.total_cmp(&b.0.im)));
    Ok(list(cleaned.into_iter().map(|pair| pair.1).collect()))
}

fn linsolve(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    let [matrix, vector] = take("linsolve", args)?;
    let (matrix, vector) = (items(&matrix)?, items(&vector)?);
    let n = vector.len();
    let shape = "linsolve needs a square matrix matching the vector";
    if matrix.len() != n || n > 500 {
        return Err(shape.into());
    }
    let mut rows: Vec<Vec<Complex64>> = Vec::new();
    for (row, right) in matrix.iter().zip(vector) {
        let row = items(row)?;
        if row.len() != n {
            return Err(shape.into());
        }
        let mut numbers: Vec<Complex64> = row.iter().map(Value::complex).collect::<Result<_>>()?;
        // scale each equation, so that equations of any size compare
        let mut scale = numbers.iter().map(|x| x.norm()).fold(0.0, f64::max);
        if scale == 0.0 {
            scale = 1.0;
        }
        numbers.push(right.complex()?);
        rows.push(numbers.into_iter().map(|x| x / scale).collect());
    }
    for column in 0..n {
        interp.check_stop()?;
        let pivot = (column..n)
            .max_by(|&a, &b| rows[a][column].norm().total_cmp(&rows[b][column].norm()))
            .expect("column range");
        if rows[pivot][column].norm() <= 1e-12 {
            return Err("the system has no unique solution".into());
        }
        rows.swap(column, pivot);
        let lead = rows[column].clone();
        for (r, row) in rows.iter_mut().enumerate() {
            if r != column {
                let factor = super::value::divide(row[column], lead[column]);
                for (x, y) in row.iter_mut().zip(&lead) {
                    *x -= factor * y;
                }
            }
        }
    }
    Ok(list((0..n).map(|k| clean(super::value::divide(rows[k][n], rows[k][k]))).collect()))
}

fn ode(interp: &mut Interp, args: &[Value]) -> Result<Value> {
    let [f, y0, t0, t1, steps] = take("ode", args)?;
    let steps = match &steps {
        Value::Int(n) => n.to_u32().filter(|n| (1..=100_000).contains(n)),
        _ => None,
    }
    .ok_or("steps must be a whole number from 1 to 100000")?;
    let h = (t1.real()? - t0.real()?) / steps as f64;
    let start = t0.real()?;
    let mut y = y0;
    let moved = |base: &Value, slope: &Value, amount: f64| -> Result<Value> {
        binary("+", base, &binary("*", slope, &Value::Float(amount))?)
    };
    for n in 0..steps {
        let t = start + n as f64 * h;
        let k1 = interp.call(&f, vec![Value::Float(t), y.clone()])?;
        let k2 = interp.call(&f, vec![Value::Float(t + h / 2.0), moved(&y, &k1, h / 2.0)?])?;
        let k3 = interp.call(&f, vec![Value::Float(t + h / 2.0), moved(&y, &k2, h / 2.0)?])?;
        let k4 = interp.call(&f, vec![Value::Float(t + h), moved(&y, &k3, h)?])?;
        let middle = binary("*", &binary("+", &k2, &k3)?, &int(2))?;
        let slope = binary("+", &binary("+", &k1, &k4)?, &middle)?;
        y = moved(&y, &slope, h / 6.0)?;
    }
    Ok(y)
}

// ---------------------------------------------------------------------- lists

fn fold(op: &str, start: Value, xs: &[Value]) -> Result<Value> {
    xs.iter().try_fold(start, |total, x| {
        if x.num().is_none() {
            return Err(format!("expected numbers, got {}", show(x)));
        }
        binary(op, &total, x)
    })
}

fn extreme(name: &str, args: &[Value], better: &str) -> Result<Value> {
    let choices: &[Value] = if args.len() == 1 { items(&args[0])? } else { args };
    let mut found = choices.first().ok_or_else(|| format!("{name} of an empty list"))?.clone();
    for x in &choices[1..] {
        if binary(better, x, &found)?.truthy() {
            found = x.clone();
        }
    }
    Ok(found)
}

fn sorted(xs: &[Value]) -> Result<Vec<Value>> {
    if xs.iter().all(|x| matches!(x, Value::Str(_))) {
        let mut out = xs.to_vec();
        out.sort_by_key(show);
        return Ok(out);
    }
    let mut keyed: Vec<(f64, Value)> = xs.iter().map(|x| x.real().map(|k| (k, x.clone()))).collect::<Result<_>>()?;
    keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    Ok(keyed.into_iter().map(|pair| pair.1).collect())
}

fn to_whole(x: &Value, f: fn(f64) -> f64) -> Result<Value> {
    match x {
        Value::Int(_) => Ok(x.clone()),
        _ => BigInt::from_f64(f(x.real()?)).map(Value::Int).ok_or_else(|| "number too large".to_string()),
    }
}

fn factorial(n: &Value) -> Result<Value> {
    let n = match n {
        Value::Int(n) => n.to_u32().filter(|n| *n <= 2000),
        Value::Bool(_) => Some(1),
        _ => None,
    }
    .ok_or("factorial needs a whole number from 0 to 2000")?;
    Ok(Value::Int((1..=n).fold(BigInt::one(), |total, k| total * k)))
}

fn mean(xs: &[Value]) -> Result<Value> {
    if xs.is_empty() {
        return Err("mean of an empty list".into());
    }
    binary("/", &fold("+", int(0), xs)?, &int(xs.len()))
}

fn variance(xs: &[Value]) -> Result<f64> {
    if xs.len() < 2 {
        return Err("variance needs at least 2 values".into());
    }
    let middle = mean(xs)?.complex()?;
    let mut total = 0.0;
    for x in xs {
        total += (x.complex()? - middle).norm_sqr();
    }
    Ok(total / (xs.len() - 1) as f64)
}

fn normal_args(name: &str, args: &[Value]) -> Result<(f64, f64, f64)> {
    if args.is_empty() || args.len() > 3 {
        return Err(format!("{name} takes 1 to 3 arguments, got {}", args.len()));
    }
    let x = args[0].real()?;
    let mu = args.get(1).map_or(Ok(0.0), Value::real)?;
    let sigma = args.get(2).map_or(Ok(1.0), Value::real)?;
    if sigma <= 0.0 {
        return Err("sigma must be positive".into());
    }
    Ok((x, mu, sigma))
}

fn counts(name: &str, args: &[Value], limit: i128) -> Result<(u32, u32)> {
    let [n, k] = take(name, args)?;
    Ok((whole(&n, name, 0, limit)? as u32, whole(&k, name, 0, limit)? as u32))
}

macro_rules! builtin {
    ($name:literal, $run:expr) => {
        Builtin { name: $name, run: $run }
    };
}

static BUILTINS: &[Builtin] = &[
    smart!("sin", f64::sin, |z| z.sin()),
    smart!("cos", f64::cos, |z| z.cos()),
    smart!("tan", f64::tan, |z| z.tan()),
    smart!("asin", f64::asin, branch::asin),
    smart!("acos", f64::acos, branch::acos),
    smart!("atan", f64::atan, branch::atan),
    smart!("sinh", f64::sinh, |z| z.sinh()),
    smart!("cosh", f64::cosh, |z| z.cosh()),
    smart!("tanh", f64::tanh, |z| z.tanh()),
    smart!("asinh", f64::asinh, branch::asinh),
    smart!("acosh", f64::acosh, branch::acosh),
    smart!("atanh", f64::atanh, branch::atanh),
    smart!("exp", f64::exp, |z| z.exp()),
    smart!("sqrt", f64::sqrt, branch::sqrt),
    smart!("ln", f64::ln, |z| z.ln()),
    builtin!("log", |_, args| {
        if args.is_empty() || args.len() > 2 {
            return Err(format!("log takes 1 or 2 arguments, got {}", args.len()));
        }
        let natural = |v: &Value| smart_value(v, f64::ln, |z| z.ln());
        let base = args.get(1).cloned().unwrap_or_else(|| int(10));
        match &args[0] {
            Value::List(xs) => {
                let top = list(xs.iter().map(natural).collect::<Result<_>>()?);
                binary("/", &top, &natural(&base)?)
            }
            x => binary("/", &natural(x)?, &natural(&base)?),
        }
    }),
    builtin!("abs", |_, args| {
        let [x] = take("abs", args)?;
        match x.num() {
            Some(Num::Int(n)) => Ok(Value::Int(n.abs())),
            _ => Ok(Value::Float(x.complex()?.norm())),
        }
    }),
    builtin!("re", |_, args| {
        let [x] = take("re", args)?;
        match x {
            Value::Complex(z) => Ok(Value::Float(z.re)),
            Value::Int(_) => Ok(x),
            _ => Ok(Value::Float(x.real()?)),
        }
    }),
    builtin!("im", |_, args| {
        let [x] = take("im", args)?;
        match x {
            Value::Int(_) => Ok(int(0)),
            _ => Ok(Value::Float(x.complex()?.im)),
        }
    }),
    builtin!("conj", |_, args| {
        let [x] = take("conj", args)?;
        match x {
            Value::Complex(z) => Ok(tidy(z.conj())),
            _ => x.complex().map(|_| x.clone()),
        }
    }),
    builtin!("arg", |_, args| {
        let [x] = take("arg", args)?;
        let z = x.complex()?;
        Ok(Value::Float(z.im.atan2(z.re)))
    }),
    builtin!("polar", |_, args| {
        let [r, angle] = take("polar", args)?;
        let (r, angle) = (r.real()?, angle.real()?);
        Ok(tidy(Complex64::new(r * angle.cos(), r * angle.sin())))
    }),
    builtin!("floor", |_, args| {
        let [x] = take("floor", args)?;
        to_whole(&x, f64::floor)
    }),
    builtin!("ceil", |_, args| {
        let [x] = take("ceil", args)?;
        to_whole(&x, f64::ceil)
    }),
    builtin!("round", |_, args| {
        if let [x, digits] = args {
            let places = whole(digits, "round", -300, 300)? as i32;
            let scale = 10f64.powi(places);
            return Ok(Value::Float((x.real()? * scale).round_ties_even() / scale));
        }
        let [x] = take("round", args)?;
        to_whole(&x, f64::round_ties_even)
    }),
    builtin!("gcd", |_, args| {
        args.iter()
            .try_fold(BigInt::from(0), |g, x| integer(x, "gcd").map(|n| g.gcd(&n)))
            .map(Value::Int)
    }),
    builtin!("factorial", |_, args| {
        let [n] = take("factorial", args)?;
        factorial(&n)
    }),
    builtin!("min", |_, args| extreme("min", args, "<")),
    builtin!("max", |_, args| extreme("max", args, ">")),
    builtin!("len", |_, args| {
        let [x] = take("len", args)?;
        match &x {
            Value::Str(s) => Ok(int(s.chars().count())),
            other => Ok(int(items(other)?.len())),
        }
    }),
    builtin!("sum", |_, args| {
        let [xs] = take("sum", args)?;
        fold("+", int(0), items(&xs)?)
    }),
    builtin!("prod", |_, args| {
        let [xs] = take("prod", args)?;
        fold("*", int(1), items(&xs)?)
    }),
    builtin!("sort", |_, args| {
        let [xs] = take("sort", args)?;
        sorted(items(&xs)?).map(list)
    }),
    builtin!("reverse", |_, args| {
        let [xs] = take("reverse", args)?;
        Ok(list(items(&xs)?.iter().rev().cloned().collect()))
    }),
    builtin!("concat", |_, args| {
        let [a, b] = take("concat", args)?;
        if let (Value::Str(_), Value::Str(_)) = (&a, &b) {
            return binary("+", &a, &b);
        }
        let mut out = items(&a)?.to_vec();
        out.extend_from_slice(items(&b)?);
        if out.len() > 1_000_000 {
            return Err("list is too large".into());
        }
        Ok(list(out))
    }),
    builtin!("head", |_, args| {
        let [xs] = take("head", args)?;
        items(&xs)?.first().cloned().ok_or_else(|| "head of an empty list".to_string())
    }),
    builtin!("tail", |_, args| {
        let [xs] = take("tail", args)?;
        Ok(list(items(&xs)?.iter().skip(1).cloned().collect()))
    }),
    builtin!("map", |interp, args| {
        let [f, xs] = take("map", args)?;
        items(&xs)?.iter().map(|x| interp.call(&f, vec![x.clone()])).collect::<Result<_>>().map(list)
    }),
    builtin!("filter", |interp, args| {
        let [f, xs] = take("filter", args)?;
        let mut kept = Vec::new();
        for x in items(&xs)? {
            if interp.call(&f, vec![x.clone()])?.truthy() {
                kept.push(x.clone());
            }
        }
        Ok(list(kept))
    }),
    builtin!("reduce", |interp, args| {
        let [f, start, xs] = take("reduce", args)?;
        items(&xs)?.iter().try_fold(start, |total, x| interp.call(&f, vec![total, x.clone()]))
    }),
    builtin!("zip", |_, args| {
        let [a, b] = take("zip", args)?;
        Ok(list(items(&a)?.iter().zip(items(&b)?).map(|(x, y)| list(vec![x.clone(), y.clone()])).collect()))
    }),
    builtin!("linspace", |_, args| {
        let [a, b, n] = take("linspace", args)?;
        let n = whole(&n, "linspace", 2, 1_000_000)?;
        let step = binary("-", &b, &a)?;
        (0..n)
            .map(|k| {
                let part = binary("/", &binary("*", &step, &int(k))?, &int(n - 1))?;
                binary("+", &a, &part)
            })
            .collect::<Result<_>>()
            .map(list)
    }),
    builtin!("diff", diff),
    builtin!("integrate", integrate),
    builtin!("solve", solve),
    builtin!("roots", roots),
    builtin!("linsolve", linsolve),
    builtin!("ode", ode),
    builtin!("print", |interp, args| {
        let line = args.iter().map(show).collect::<Vec<_>>().join(" ");
        interp.write(&line);
        Ok(Value::Nothing)
    }),
    // ---- special functions
    builtin!("gamma", |i, a| special_one(i, "gamma", a, special::gamma)),
    builtin!("digamma", |i, a| special_one(i, "digamma", a, special::digamma)),
    builtin!("zeta", |i, a| special_one(i, "zeta", a, special::zeta)),
    builtin!("eta", |i, a| special_one(i, "eta", a, special::eta)),
    builtin!("erf", |i, a| special_one(i, "erf", a, special::erf)),
    builtin!("erfc", |i, a| special_one(i, "erfc", a, special::erfc)),
    builtin!("lambertw", |i, a| special_one(i, "lambertw", a, special::lambertw)),
    builtin!("lgamma", |i, a| real_one(i, "lgamma", a, special::lgamma)),
    builtin!("ellipk", |i, a| real_one(i, "ellipk", a, special::ellipk)),
    builtin!("ellipe", |i, a| real_one(i, "ellipe", a, special::ellipe)),
    builtin!("beta", |_, args| {
        let [a, b] = take("beta", args)?;
        special::beta(a.complex()?, b.complex()?).map(tidy)
    }),
    builtin!("besselj", |_, args| {
        let [n, x] = take("besselj", args)?;
        let n = whole(&n, "besselj order", -1000, 1000)? as i32;
        special::besselj(n, x.complex()?).map(tidy)
    }),
    builtin!("agm", |_, args| {
        let [a, b] = take("agm", args)?;
        special::agm(a.real()?, b.real()?).map(Value::Float)
    }),
    builtin!("legendre", |_, args| {
        let [n, x] = take("legendre", args)?;
        let n = whole(&n, "legendre degree", 0, 10_000)?;
        // exact for whole-number x at low degree, floating point otherwise
        if n == 0 {
            return Ok(int(1));
        }
        let (mut previous, mut current) = (int(1), x.clone());
        for k in 1..n {
            let first = binary("*", &binary("*", &int(2 * k + 1), &x)?, &current)?;
            let top = binary("-", &first, &binary("*", &int(k), &previous)?)?;
            let next = binary("/", &top, &int(k + 1))?;
            previous = std::mem::replace(&mut current, next);
        }
        Ok(current)
    }),
    builtin!("bernoulli", |i, args| {
        let [n] = take("bernoulli", args)?;
        each(i, &n, &|v| {
            let n = whole(v, "bernoulli", 0, 200)? as usize;
            let b = special::bernoulli(n);
            if b.is_integer() {
                Ok(Value::Int(b.to_integer()))
            } else {
                b.to_f64().map(Value::Float).ok_or_else(|| "number too large".to_string())
            }
        })
    }),
    builtin!("isprime", |i, args| {
        let [n] = take("isprime", args)?;
        let limit = 10i128.pow(24);
        each(i, &n, &|v| Ok(Value::Bool(special::isprime(whole(v, "isprime", -limit, limit)?))))
    }),
    builtin!("primes", |_, args| {
        let [n] = take("primes", args)?;
        let n = whole(&n, "primes", 0, 1_000_000)? as usize;
        Ok(list(special::primes(n).into_iter().map(int).collect()))
    }),
    builtin!("factors", |_, args| {
        let [n] = take("factors", args)?;
        let n = whole(&n, "factors", 1, 10i128.pow(14))? as u64;
        Ok(list(special::factors(n).into_iter().map(int).collect()))
    }),
    builtin!("fibonacci", |i, args| {
        let [n] = take("fibonacci", args)?;
        each(i, &n, &|v| Ok(Value::Int(special::fibonacci(whole(v, "fibonacci", 0, 10_000)? as u32))))
    }),
    builtin!("choose", |_, args| {
        let (n, k) = counts("choose", args, 5000)?;
        Ok(Value::Int(special::choose(n, k)))
    }),
    builtin!("perm", |_, args| {
        let (n, k) = counts("perm", args, 2000)?;
        Ok(Value::Int(special::permutations(n, k)))
    }),
    builtin!("mean", |_, args| {
        let [xs] = take("mean", args)?;
        mean(items(&xs)?)
    }),
    builtin!("median", |_, args| {
        let [xs] = take("median", args)?;
        let ordered = sorted(items(&xs)?)?;
        if ordered.is_empty() {
            return Err("median of an empty list".into());
        }
        let half = ordered.len() / 2;
        if ordered.len() % 2 == 1 {
            Ok(ordered[half].clone())
        } else {
            binary("/", &binary("+", &ordered[half - 1], &ordered[half])?, &int(2))
        }
    }),
    builtin!("variance", |_, args| {
        let [xs] = take("variance", args)?;
        variance(items(&xs)?).map(Value::Float)
    }),
    builtin!("stdev", |_, args| {
        let [xs] = take("stdev", args)?;
        variance(items(&xs)?).map(|v| Value::Float(v.sqrt()))
    }),
    builtin!("normalpdf", |_, args| {
        let (x, mu, sigma) = normal_args("normalpdf", args)?;
        let u = (x - mu) / sigma;
        Ok(Value::Float((-u * u / 2.0).exp() / (sigma * TAU.sqrt())))
    }),
    builtin!("normalcdf", |_, args| {
        let (x, mu, sigma) = normal_args("normalcdf", args)?;
        Ok(Value::Float(libm::erfc((mu - x) / (sigma * 2f64.sqrt())) / 2.0))
    }),
];

pub fn table() -> HashMap<String, Value> {
    let constants = [
        ("pi", Value::Float(PI)),
        ("e", Value::Float(E)),
        ("tau", Value::Float(TAU)),
        ("inf", Value::Float(f64::INFINITY)),
        ("i", Value::Complex(Complex64::new(0.0, 1.0))),
        ("true", Value::Bool(true)),
        ("false", Value::Bool(false)),
        ("eulergamma", Value::Float(special::EULER_GAMMA)),
        ("catalan", Value::Float(special::CATALAN)),
        ("phi", Value::Float((1.0 + 5f64.sqrt()) / 2.0)),
    ];
    constants
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .chain(BUILTINS.iter().map(|b| (b.name.to_string(), Value::Builtin(b))))
        .collect()
}
