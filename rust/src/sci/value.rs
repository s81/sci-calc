//! Values, arithmetic and printing.

use std::rc::Rc;

use num_bigint::BigInt;
use num_complex::Complex64;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};

use super::builtins::Builtin;
use super::eval::Function;
use super::Result;

#[derive(Clone, Debug)]
pub enum Value {
    /// The result of a definition or of print().
    Nothing,
    Bool(bool),
    Int(BigInt),
    Float(f64),
    Complex(Complex64),
    Str(Rc<str>),
    List(Rc<Vec<Value>>),
    Function(Rc<Function>),
    Builtin(&'static Builtin),
}

/// The three kinds of number.
pub enum Num {
    Int(BigInt),
    Float(f64),
    Complex(Complex64),
}

pub fn int(n: impl Into<BigInt>) -> Value {
    Value::Int(n.into())
}

pub fn list(items: Vec<Value>) -> Value {
    Value::List(Rc::new(items))
}

/// A complex number with no imaginary part becomes a real one.
pub fn tidy(z: Complex64) -> Value {
    if z.im == 0.0 {
        Value::Float(z.re)
    } else {
        Value::Complex(z)
    }
}

pub fn big_to_f64(n: &BigInt) -> Result<f64> {
    match n.to_f64() {
        Some(x) if x.is_finite() => Ok(x),
        _ => Err("number too large".into()),
    }
}

impl Value {
    pub fn num(&self) -> Option<Num> {
        match self {
            Value::Bool(b) => Some(Num::Int(BigInt::from(*b as u8))),
            Value::Int(n) => Some(Num::Int(n.clone())),
            Value::Float(x) => Some(Num::Float(*x)),
            Value::Complex(z) => Some(Num::Complex(*z)),
            _ => None,
        }
    }

    pub fn complex(&self) -> Result<Complex64> {
        match self.num() {
            Some(Num::Int(n)) => Ok(Complex64::new(big_to_f64(&n)?, 0.0)),
            Some(Num::Float(x)) => Ok(Complex64::new(x, 0.0)),
            Some(Num::Complex(z)) => Ok(z),
            None => Err(format!("expected a number, got {}", show(self))),
        }
    }

    pub fn real(&self) -> Result<f64> {
        match self.num() {
            Some(Num::Int(n)) => big_to_f64(&n),
            Some(Num::Float(x)) => Ok(x),
            _ => Err(format!("expected a real number, got {}", show(self))),
        }
    }

    pub fn truthy(&self) -> bool {
        match self {
            Value::Nothing => false,
            Value::Bool(b) => *b,
            Value::Int(n) => !n.is_zero(),
            Value::Float(x) => *x != 0.0,
            Value::Complex(z) => z.re != 0.0 || z.im != 0.0,
            Value::Str(s) => !s.is_empty(),
            Value::List(items) => !items.is_empty(),
            Value::Function(_) | Value::Builtin(_) => true,
        }
    }
}

pub fn equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Str(a), Value::Str(b)) => a == b,
        (Value::List(a), Value::List(b)) => a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| equal(x, y)),
        (Value::Function(a), Value::Function(b)) => Rc::ptr_eq(a, b),
        (Value::Builtin(a), Value::Builtin(b)) => std::ptr::eq(*a, *b),
        (Value::Nothing, Value::Nothing) => true,
        _ => match (a.num(), b.num()) {
            (Some(Num::Int(a)), Some(Num::Int(b))) => a == b,
            (Some(_), Some(_)) => matches!((a.complex(), b.complex()), (Ok(x), Ok(y)) if x == y),
            _ => false,
        },
    }
}

const MAX_LIST: usize = 1_000_000;
const MAX_BITS: u64 = 200_000;

pub fn binary(op: &str, a: &Value, b: &Value) -> Result<Value> {
    match op {
        "==" => return Ok(Value::Bool(equal(a, b))),
        "!=" => return Ok(Value::Bool(!equal(a, b))),
        _ => {}
    }
    // lists work element by element
    match (a, b) {
        (Value::List(x), Value::List(y)) => {
            if x.len() != y.len() {
                return Err("lists must be the same length".into());
            }
            return x.iter().zip(y.iter()).map(|(p, q)| binary(op, p, q)).collect::<Result<_>>().map(list);
        }
        (Value::List(x), _) => return x.iter().map(|p| binary(op, p, b)).collect::<Result<_>>().map(list),
        (_, Value::List(y)) => return y.iter().map(|q| binary(op, a, q)).collect::<Result<_>>().map(list),
        (Value::Str(x), Value::Str(y)) if op == "+" => {
            if x.len() + y.len() > MAX_LIST {
                return Err("string is too long".into());
            }
            return Ok(Value::Str(format!("{x}{y}").into()));
        }
        _ => {}
    }
    let (Some(x), Some(y)) = (a.num(), b.num()) else {
        return Err(format!("cannot use '{op}' on {} and {}", show(a), show(b)));
    };
    let complex = matches!(x, Num::Complex(_)) || matches!(y, Num::Complex(_));
    if complex && matches!(op, "<" | ">" | "<=" | ">=" | ".." | "%") {
        return Err(format!("'{op}' does not work on complex numbers"));
    }
    if matches!(op, "/" | "%") && !b.truthy() {
        return Err("division by zero".into());
    }
    if op == "^" {
        return power(x, y);
    }
    if op == ".." {
        let (Num::Int(first), Num::Int(last)) = (x, y) else {
            return Err("'..' needs whole numbers".into());
        };
        let span = &last - &first;
        if span >= BigInt::from(MAX_LIST) {
            return Err("range is too large".into());
        }
        let count = span.to_i64().map_or(0, |n| n + 1).max(0);
        return Ok(list((0..count).map(|k| Value::Int(&first + k)).collect()));
    }
    match (x, y) {
        (Num::Int(x), Num::Int(y)) => integers(op, x, y),
        (Num::Complex(_), _) | (_, Num::Complex(_)) => {
            let (x, y) = (a.complex()?, b.complex()?);
            Ok(tidy(match op {
                "+" => x + y,
                "-" => x - y,
                "*" => x * y,
                "/" => divide(x, y),
                _ => return Err(format!("unknown operator '{op}'")),
            }))
        }
        _ => {
            let (x, y) = (a.real()?, b.real()?);
            Ok(match op {
                "+" => Value::Float(x + y),
                "-" => Value::Float(x - y),
                "*" => Value::Float(x * y),
                "/" => Value::Float(x / y),
                "%" => {
                    // the result takes the sign of the divisor
                    let r = x % y;
                    Value::Float(if r != 0.0 && (r < 0.0) != (y < 0.0) { r + y } else { r })
                }
                "<" => Value::Bool(x < y),
                ">" => Value::Bool(x > y),
                "<=" => Value::Bool(x <= y),
                ">=" => Value::Bool(x >= y),
                _ => return Err(format!("unknown operator '{op}'")),
            })
        }
    }
}

/// Complex division that stays accurate for very large and small numbers.
pub fn divide(a: Complex64, b: Complex64) -> Complex64 {
    if b.re.abs() >= b.im.abs() {
        let ratio = b.im / b.re;
        let below = b.re + b.im * ratio;
        Complex64::new((a.re + a.im * ratio) / below, (a.im - a.re * ratio) / below)
    } else {
        let ratio = b.re / b.im;
        let below = b.re * ratio + b.im;
        Complex64::new((a.re * ratio + a.im) / below, (a.im * ratio - a.re) / below)
    }
}

fn integers(op: &str, x: BigInt, y: BigInt) -> Result<Value> {
    let result = match op {
        "+" => x + y,
        "-" => x - y,
        "*" => {
            if x.bits() + y.bits() > MAX_BITS {
                return Err("number too large".into());
            }
            x * y
        }
        "%" => x.mod_floor(&y),
        "/" => {
            return match BigRational::new(x, y).to_f64() {
                Some(q) if q.is_finite() => Ok(Value::Float(q)),
                _ => Err("number too large".into()),
            }
        }
        "<" => return Ok(Value::Bool(x < y)),
        ">" => return Ok(Value::Bool(x > y)),
        "<=" => return Ok(Value::Bool(x <= y)),
        ">=" => return Ok(Value::Bool(x >= y)),
        _ => return Err(format!("unknown operator '{op}'")),
    };
    if result.bits() > MAX_BITS {
        return Err("number too large".into());
    }
    Ok(Value::Int(result))
}

fn as_complex(n: &Num) -> Result<Complex64> {
    Ok(match n {
        Num::Int(n) => Complex64::new(big_to_f64(n)?, 0.0),
        Num::Float(x) => Complex64::new(*x, 0.0),
        Num::Complex(z) => *z,
    })
}

fn power(a: Num, b: Num) -> Result<Value> {
    let (x, y) = (as_complex(&a), as_complex(&b)?);
    let base_zero = match &a {
        Num::Int(n) => n.is_zero(),
        _ => matches!(&x, Ok(z) if z.re == 0.0 && z.im == 0.0),
    };
    let negative = match &b {
        Num::Int(n) => n.is_negative(),
        Num::Float(v) => *v < 0.0,
        Num::Complex(_) => true,
    };
    if base_zero && negative {
        return Err("zero cannot be raised to that power".into());
    }
    if let (Num::Int(a), Num::Int(b)) = (&a, &b) {
        if !b.is_negative() {
            if a.bits() <= 1 {
                // 0, 1 and -1 stay small whatever the exponent
                let result = if b.is_zero() {
                    BigInt::from(1)
                } else if a.is_negative() && b.is_even() {
                    BigInt::from(1)
                } else {
                    a.clone()
                };
                return Ok(Value::Int(result));
            }
            let log2 = a.abs().to_f64().map_or(f64::INFINITY, f64::log2);
            let size = b.to_f64().unwrap_or(f64::INFINITY) * log2;
            if size < 10_000.0 {
                return Ok(Value::Int(num_traits::pow(a.clone(), b.to_usize().unwrap_or(0))));
            }
        }
    }
    let x = x?;
    let real = !matches!(a, Num::Complex(_)) && !matches!(b, Num::Complex(_));
    if real && !(x.re < 0.0 && y.re != y.re.trunc()) {
        let result = x.re.powf(y.re);
        if result.is_infinite() && x.re.is_finite() && y.re.is_finite() {
            return Err("number too large".into());
        }
        return Ok(Value::Float(result));
    }
    let result = complex_power(x, y);
    if !(result.re.is_finite() && result.im.is_finite()) && x.re.is_finite() && y.re.is_finite() {
        return Err("number too large".into());
    }
    Ok(tidy(result))
}

/// Small whole exponents use repeated multiplication, so i^2 is exactly -1.
pub fn complex_power(a: Complex64, b: Complex64) -> Complex64 {
    if b.re == 0.0 && b.im == 0.0 {
        return Complex64::new(1.0, 0.0);
    }
    if a.re == 0.0 && a.im == 0.0 {
        return a;
    }
    if b.im == 0.0 && b.re == b.re.trunc() && b.re.abs() <= 100.0 {
        let mut n = b.re.abs() as u32;
        let (mut result, mut square) = (Complex64::new(1.0, 0.0), a);
        while n > 0 {
            if n & 1 == 1 {
                result *= square;
            }
            n >>= 1;
            if n > 0 {
                square *= square;
            }
        }
        return if b.re < 0.0 { divide(Complex64::new(1.0, 0.0), result) } else { result };
    }
    super::branch::power(a, b)
}

/// Format like Python's ".12g".
pub fn general(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if x == 0.0 {
        return if x.is_sign_negative() { "-0".into() } else { "0".into() };
    }
    let scientific = format!("{x:.11e}");
    let (mantissa, exponent) = scientific.split_once('e').expect("scientific format");
    let exponent: i32 = exponent.parse().expect("exponent");
    let trim = |s: &str| -> String {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s.to_string()
        }
    };
    if !(-4..12).contains(&exponent) {
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", trim(mantissa), exponent.abs())
    } else {
        trim(&format!("{x:.*}", (11 - exponent) as usize))
    }
}

pub fn show(value: &Value) -> String {
    match value {
        Value::Nothing => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Int(n) => {
            if n.bits() > 10_000 {
                let top = n.bits() - 53;
                let lead = (n.abs() >> top).to_f64().unwrap_or(1.0);
                let log = lead.log10() + top as f64 * 2f64.log10();
                let places = 5usize.saturating_sub(log.log10() as usize);
                let mut text = format!("{log:.places$}");
                if text.contains('.') {
                    text = text.trim_end_matches('0').trim_end_matches('.').to_string();
                }
                format!("about 10^{text}")
            } else {
                n.to_string()
            }
        }
        Value::Float(x) => general(*x),
        Value::Complex(z) => {
            let size = z.re.hypot(z.im);
            let real = if z.re.abs() <= size * 1e-14 { 0.0 } else { z.re };
            let imag = if z.im.abs() <= size * 1e-14 { 0.0 } else { z.im };
            if imag == 0.0 {
                return general(real);
            }
            let number = if imag.abs() == 1.0 { String::new() } else { general(imag.abs()) };
            if real == 0.0 {
                format!("{}{number}i", if imag < 0.0 { "-" } else { "" })
            } else {
                format!("{} {} {number}i", general(real), if imag < 0.0 { "-" } else { "+" })
            }
        }
        Value::Str(s) => s.to_string(),
        Value::List(items) => {
            let mut text = String::from("[");
            for (k, item) in items.iter().enumerate() {
                if k > 0 {
                    text.push_str(", ");
                }
                text.push_str(&show(item));
                if text.len() > 200_000 {
                    text.push_str(", ...");
                    break;
                }
            }
            text.push(']');
            text
        }
        Value::Function(f) => format!("<function {}({})>", f.name.borrow(), f.params.join(", ")),
        Value::Builtin(_) => "<built-in function>".into(),
    }
}
