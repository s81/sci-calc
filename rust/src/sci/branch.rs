//! Complex square root, powers and inverse functions with the same branch cuts
//! (and accuracy) as Python's cmath, so both versions of Sci agree.

use num_complex::Complex64;

fn c(re: f64, im: f64) -> Complex64 {
    Complex64::new(re, im)
}

pub fn sqrt(z: Complex64) -> Complex64 {
    if z.re == 0.0 && z.im == 0.0 {
        return c(0.0, z.im);
    }
    let eighth = z.re.abs() / 8.0;
    let s = 2.0 * (eighth + eighth.hypot(z.im.abs() / 8.0)).sqrt();
    let d = z.im.abs() / (2.0 * s);
    if z.re >= 0.0 {
        c(s, d.copysign(z.im))
    } else {
        c(d, s.copysign(z.im))
    }
}

pub fn asinh(z: Complex64) -> Complex64 {
    let a = sqrt(c(1.0 + z.im, -z.re));
    let b = sqrt(c(1.0 - z.im, z.re));
    c((a.re * b.im - b.re * a.im).asinh(), z.im.atan2(a.re * b.re - a.im * b.im))
}

pub fn asin(z: Complex64) -> Complex64 {
    let s = asinh(c(-z.im, z.re));
    c(s.im, -s.re)
}

pub fn acos(z: Complex64) -> Complex64 {
    let a = sqrt(c(1.0 - z.re, -z.im));
    let b = sqrt(c(1.0 + z.re, z.im));
    c(2.0 * a.re.atan2(b.re), (b.re * a.im - b.im * a.re).asinh())
}

pub fn acosh(z: Complex64) -> Complex64 {
    let a = sqrt(c(z.re - 1.0, z.im));
    let b = sqrt(c(z.re + 1.0, z.im));
    c((a.re * b.re + a.im * b.im).asinh(), 2.0 * a.im.atan2(b.re))
}

pub fn atanh(z: Complex64) -> Complex64 {
    let (x, y) = (z.re, z.im);
    let real = 0.25 * (4.0 * x / ((1.0 - x) * (1.0 - x) + y * y)).ln_1p();
    c(real, -0.5 * (-2.0 * y).atan2((1.0 - x) * (1.0 + x) - y * y))
}

pub fn atan(z: Complex64) -> Complex64 {
    let s = atanh(c(-z.im, z.re));
    c(s.im, -s.re)
}

/// base^exponent in polar form.
pub fn power(base: Complex64, exponent: Complex64) -> Complex64 {
    let size = base.re.hypot(base.im);
    let angle = base.im.atan2(base.re);
    let mut length = size.powf(exponent.re);
    let mut phase = angle * exponent.re;
    if exponent.im != 0.0 {
        length /= (angle * exponent.im).exp();
        phase += exponent.im * size.ln();
    }
    c(length * phase.cos(), length * phase.sin())
}
