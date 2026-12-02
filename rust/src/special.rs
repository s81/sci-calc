//! Special functions and number theory.

use std::cell::RefCell;
use std::f64::consts::{E, LN_2, PI, TAU};

use num_bigint::BigInt;
use num_complex::Complex64;
use num_rational::BigRational;
use num_traits::{One, ToPrimitive, Zero};

pub const EULER_GAMMA: f64 = 0.577_215_664_901_532_9;
pub const CATALAN: f64 = 0.915_965_594_177_219;

pub type Out = Result<Complex64, String>;
pub type Real = Result<f64, String>;

fn c(x: f64) -> Complex64 {
    Complex64::new(x, 0.0)
}

fn checked(z: Complex64) -> Out {
    if z.re.is_finite() && z.im.is_finite() {
        Ok(z)
    } else {
        Err("number too large".into())
    }
}

/// True at 0, -1, -2, ...
fn is_pole(z: Complex64) -> bool {
    z.im == 0.0 && z.re <= 0.0 && z.re == z.re.floor()
}

// ---------------------------------------------------------------- gamma family

const LANCZOS: [f64; 9] = [
    0.999_999_999_999_809_9,
    676.520_368_121_885_1,
    -1_259.139_216_722_402_8,
    771.323_428_777_653_1,
    -176.615_029_162_140_6,
    12.507_343_278_686_905,
    -0.138_571_095_265_720_12,
    9.984_369_578_019_572e-6,
    1.505_632_735_149_311_6e-7,
];

pub fn gamma(z: Complex64) -> Out {
    if is_pole(z) {
        return Err(format!("gamma has a pole at {}", z.re));
    }
    if z.im == 0.0 {
        return checked(c(libm::tgamma(z.re)));
    }
    if z.re < 0.5 {
        // reflection formula
        return checked(c(PI) / ((PI * z).sin() * gamma(c(1.0) - z)?));
    }
    let z = z - 1.0;
    let total = LANCZOS.iter().enumerate().skip(1).fold(c(LANCZOS[0]), |sum, (k, &q)| sum + c(q) / (z + k as f64));
    let t = z + 7.5;
    checked(TAU.sqrt() * ((z + 0.5) * t.ln() - t).exp() * total)
}

/// ln |gamma(x)| for real x.
pub fn lgamma(x: f64) -> Real {
    if is_pole(c(x)) {
        return Err(format!("gamma has a pole at {x}"));
    }
    Ok(libm::lgamma(x))
}

pub fn beta(a: Complex64, b: Complex64) -> Out {
    let positive = |v: Complex64| v.im == 0.0 && v.re > 0.0;
    if positive(a) && positive(b) {
        // logarithms avoid overflow
        return checked(c((libm::lgamma(a.re) + libm::lgamma(b.re) - libm::lgamma(a.re + b.re)).exp()));
    }
    if is_pole(a + b) && !(is_pole(a) || is_pole(b)) {
        return Ok(c(0.0));
    }
    checked(gamma(a)? * gamma(b)? / gamma(a + b)?)
}

/// Derivative of ln gamma.
pub fn digamma(z: Complex64) -> Out {
    if is_pole(z) {
        return Err(format!("digamma has a pole at {}", z.re));
    }
    if z.re < 0.5 {
        let cot = if z.im == 0.0 { c(1.0 / (PI * z.re).tan()) } else { c(1.0) / (PI * z).tan() };
        return checked(digamma(c(1.0) - z)? - PI * cot);
    }
    let (mut z, mut total) = (z, c(0.0));
    while z.re < 10.0 {
        total -= z.inv();
        z += 1.0;
    }
    let s = (z * z).inv();
    let tail = s
        * (c(1.0 / 12.0)
            - s * (c(1.0 / 120.0)
                - s * (c(1.0 / 252.0) - s * (c(1.0 / 240.0) - s * (c(1.0 / 132.0) - s * (691.0 / 32760.0))))));
    let log = if z.im == 0.0 { c(z.re.ln()) } else { z.ln() };
    checked(total + log - (2.0 * z).inv() - tail)
}

// ----------------------------------------------------------------- zeta family

thread_local! {
    static BERNOULLI: RefCell<Vec<BigRational>> = RefCell::new(vec![BigRational::one()]);
}

pub fn bernoulli(n: usize) -> BigRational {
    BERNOULLI.with(|cache| {
        let mut cache = cache.borrow_mut();
        while cache.len() <= n {
            let m = cache.len();
            let mut binomial = BigInt::one(); // C(m + 1, k)
            let mut total = BigRational::zero();
            for (k, b) in cache.iter().enumerate() {
                total += b * BigRational::from_integer(binomial.clone());
                binomial = binomial * (m + 1 - k) / (k + 1);
            }
            cache.push(-total / BigRational::from_integer(BigInt::from(m + 1)));
        }
        cache[n].clone()
    })
}

/// base^exponent for a positive real base.
fn raise(base: f64, exponent: Complex64) -> Complex64 {
    if exponent.im == 0.0 {
        c(base.powf(exponent.re))
    } else {
        Complex64::from_polar(base.powf(exponent.re), exponent.im * base.ln())
    }
}

/// Riemann zeta function for real or complex s.
pub fn zeta(s: Complex64) -> Out {
    if s.re == 1.0 && s.im == 0.0 {
        return Err("zeta has a pole at 1".into());
    }
    if s.im.abs() > 100_000.0 || !s.re.is_finite() {
        return Err("zeta: argument is too large".into());
    }
    if s.re < 0.0 {
        if s.im == 0.0 && s.re % 2.0 == 0.0 {
            return Ok(c(0.0)); // the trivial zeros
        }
        // functional equation
        let angle = PI * s / 2.0;
        let sine = if s.im == 0.0 { c(angle.re.sin()) } else { angle.sin() };
        let other = c(1.0) - s;
        let value = raise(2.0, s) * raise(PI, s - 1.0) * sine * gamma(other)? * zeta(other)?;
        return checked(if s.im == 0.0 { c(value.re) } else { value });
    }
    // Euler-Maclaurin summation
    let n = s.im.abs() as u64 + 20;
    let nf = n as f64;
    let mut total = (1..n).fold(c(0.0), |sum, k| sum + raise(k as f64, -s));
    total += raise(nf, c(1.0) - s) / (s - 1.0) + raise(nf, -s) / 2.0;
    let mut rising = s;
    let mut power = raise(nf, -s - 1.0);
    let mut factorial = 1.0;
    for k in 1..13u32 {
        factorial *= f64::from((2 * k - 1) * (2 * k));
        let b = bernoulli(2 * k as usize).to_f64().ok_or("number too large")?;
        total += b / factorial * rising * power;
        rising *= (s + f64::from(2 * k - 1)) * (s + f64::from(2 * k));
        power /= nf * nf;
    }
    checked(total)
}

/// Dirichlet eta: the alternating zeta function.
pub fn eta(s: Complex64) -> Out {
    if s.re == 1.0 && s.im == 0.0 {
        return Ok(c(LN_2));
    }
    checked((c(1.0) - raise(2.0, c(1.0) - s)) * zeta(s)?)
}

// ------------------------------------------------------ error, Bessel, Lambert

pub fn erf(z: Complex64) -> Out {
    if z.im == 0.0 {
        return Ok(c(libm::erf(z.re)));
    }
    if z.norm() > 26.0 {
        return Err("erf: complex argument is too large".into());
    }
    if z.norm() < 3.0 || z.re.abs() < 1.0 {
        // power series
        let (mut term, mut total) = (z, z);
        for n in 1..2000 {
            term *= -z * z / f64::from(n);
            total += term / f64::from(2 * n + 1);
            if term.norm() < 1e-17 * total.norm() {
                break;
            }
        }
        return checked(2.0 / PI.sqrt() * total);
    }
    if z.re < 0.0 {
        return Ok(-erf(-z)?);
    }
    let mut fraction = z; // continued fraction for erfc
    for n in (1..=200).rev() {
        fraction = z + c(f64::from(n) / 2.0) / fraction;
    }
    checked(c(1.0) - (-z * z).exp() / (PI.sqrt() * fraction))
}

pub fn erfc(z: Complex64) -> Out {
    if z.im == 0.0 {
        Ok(c(libm::erfc(z.re)))
    } else {
        Ok(c(1.0) - erf(z)?)
    }
}

/// Bessel function of the first kind, whole-number order n.
pub fn besselj(n: i32, x: Complex64) -> Out {
    if x.norm() > 10_000.0 {
        return Err("besselj: argument is too large".into());
    }
    let steps = (2.0 * (x.norm() + f64::from(n.abs()))) as u32 + 64;
    let mut total = c(0.0);
    for k in 0..=steps {
        let angle = PI * f64::from(k) / f64::from(steps);
        let weight = if k == 0 || k == steps { 0.5 } else { 1.0 };
        let inner = c(f64::from(n) * angle) - x * angle.sin();
        total += weight * if x.im == 0.0 { c(inner.re.cos()) } else { inner.cos() };
    }
    checked(total / f64::from(steps))
}

/// Principal branch of w in w * e^w = z.
pub fn lambertw(z: Complex64) -> Out {
    if z.norm() == 0.0 {
        return Ok(c(0.0));
    }
    let branch = -1.0 / E;
    if (z - branch).norm() < 1e-15 {
        return Ok(c(-1.0));
    }
    let mut w = if (z - branch).norm() < 0.3 {
        let p = (2.0 * (E * z + 1.0)).sqrt();
        c(-1.0) + p - p * p / 3.0
    } else if z.norm() > 3.0 {
        z.ln() - z.ln().ln()
    } else {
        (c(1.0) + z).ln()
    };
    for _ in 0..100 {
        // Halley's method
        let grow = w.exp();
        let error = w * grow - z;
        let step = error / (grow * (w + 1.0) - (w + 2.0) * error / (2.0 * w + 2.0));
        w -= step;
        if step.norm() < 1e-15 * (1.0 + w.norm()) {
            break;
        }
    }
    if w.im.abs() < 1e-14 && z.im == 0.0 && z.re > branch {
        return Ok(c(w.re));
    }
    checked(w)
}

/// Arithmetic-geometric mean of two numbers that are not negative.
pub fn agm(mut a: f64, mut b: f64) -> Real {
    if a < 0.0 || b < 0.0 {
        return Err("agm needs numbers that are not negative".into());
    }
    for _ in 0..60 {
        (a, b) = ((a + b) / 2.0, (a * b).sqrt());
    }
    Ok(a)
}

/// Complete elliptic integral K(m), with m = k^2 < 1.
pub fn ellipk(m: f64) -> Real {
    if m >= 1.0 {
        return Err("ellipk needs m < 1".into());
    }
    Ok(PI / (2.0 * agm(1.0, (1.0 - m).sqrt())?))
}

/// Complete elliptic integral E(m), with m = k^2 <= 1.
pub fn ellipe(m: f64) -> Real {
    if m > 1.0 {
        return Err("ellipe needs m <= 1".into());
    }
    if m == 1.0 {
        return Ok(1.0);
    }
    let (mut a, mut b, mut total, mut weight) = (1.0f64, (1.0 - m).sqrt(), m / 2.0, 0.5);
    for _ in 0..60 {
        let d = (a - b) / 2.0;
        (a, b) = ((a + b) / 2.0, (a * b).sqrt());
        weight *= 2.0;
        total += weight * d * d;
    }
    Ok(PI / (2.0 * a) * (1.0 - total))
}

// -------------------------------------------------------------- number theory

fn multiply_mod(mut a: u128, mut b: u128, m: u128) -> u128 {
    if let Some(product) = a.checked_mul(b) {
        return product % m;
    }
    let mut result = 0;
    while b > 0 {
        if b & 1 == 1 {
            result = (result + a) % m;
        }
        a = (a + a) % m;
        b >>= 1;
    }
    result
}

fn power_mod(mut base: u128, mut exponent: u128, m: u128) -> u128 {
    let mut result = 1;
    base %= m;
    while exponent > 0 {
        if exponent & 1 == 1 {
            result = multiply_mod(result, base, m);
        }
        base = multiply_mod(base, base, m);
        exponent >>= 1;
    }
    result
}

/// Miller-Rabin, exact for n up to 10^24.
pub fn isprime(n: i128) -> bool {
    const BASES: [u128; 12] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37];
    if n < 2 {
        return false;
    }
    let n = n as u128;
    for p in BASES {
        if n % p == 0 {
            return n == p;
        }
    }
    let r = (n - 1).trailing_zeros();
    let d = (n - 1) >> r;
    BASES.iter().all(|&a| {
        let mut x = power_mod(a, d, n);
        if x == 1 || x == n - 1 {
            return true;
        }
        (1..r).any(|_| {
            x = multiply_mod(x, x, n);
            x == n - 1
        })
    })
}

/// All primes up to limit.
pub fn primes(limit: usize) -> Vec<usize> {
    let mut composite = vec![false; limit + 1];
    let mut found = Vec::new();
    for n in 2..=limit {
        if !composite[n] {
            found.push(n);
            for m in (n.saturating_mul(n)..=limit).step_by(n) {
                composite[m] = true;
            }
        }
    }
    found
}

/// Prime factors, smallest first.
pub fn factors(mut n: u64) -> Vec<u64> {
    let (mut found, mut d) = (Vec::new(), 2);
    while d * d <= n {
        while n % d == 0 {
            found.push(d);
            n /= d;
        }
        d += if d == 2 { 1 } else { 2 };
    }
    if n > 1 {
        found.push(n);
    }
    found
}

pub fn fibonacci(n: u32) -> BigInt {
    let (mut a, mut b) = (BigInt::zero(), BigInt::one());
    for _ in 0..n {
        let next = &a + &b;
        a = std::mem::replace(&mut b, next);
    }
    a
}

pub fn choose(n: u32, k: u32) -> BigInt {
    if k > n {
        return BigInt::zero();
    }
    (0..k.min(n - k)).fold(BigInt::one(), |total, j| total * (n - j) / (j + 1))
}

pub fn permutations(n: u32, k: u32) -> BigInt {
    if k > n {
        return BigInt::zero();
    }
    (n - k + 1..=n).fold(BigInt::one(), |total, j| total * j)
}
