//! The calculator's expression engine (real numbers, DEG or RAD).

use std::f64::consts::{E, PI};

const FUNCTIONS: [&str; 10] = ["asin", "acos", "atan", "sin", "cos", "tan", "sqrt", "log", "ln", "abs"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Token {
    Number(f64),
    Pi,
    E,
    Ans,
    Function(&'static str),
    Op(&'static str),
}

pub type Result<T> = std::result::Result<T, String>;

fn error<T>(message: &str) -> Result<T> {
    Err(message.to_string())
}

fn tokenize(text: &str) -> Result<Vec<Token>> {
    const WORDS: [(&str, Token); 18] = [
        ("mod", Token::Op("mod")),
        ("Ans", Token::Ans),
        ("pi", Token::Pi),
        ("π", Token::Pi),
        ("e", Token::E),
        ("√", Token::Function("sqrt")),
        ("+", Token::Op("+")),
        ("-", Token::Op("-")),
        ("−", Token::Op("-")),
        ("*", Token::Op("*")),
        ("×", Token::Op("*")),
        ("/", Token::Op("/")),
        ("÷", Token::Op("/")),
        ("^", Token::Op("^")),
        ("(", Token::Op("(")),
        (")", Token::Op(")")),
        ("!", Token::Op("!")),
        ("%", Token::Op("%")),
    ];
    let mut tokens = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        let bytes = rest.as_bytes();
        let digit = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_digit);
        if digit(0) || (bytes[0] == b'.' && digit(1)) {
            let mut end = 0;
            while digit(end) {
                end += 1;
            }
            if bytes.get(end) == Some(&b'.') {
                end += 1;
                while digit(end) {
                    end += 1;
                }
            }
            if bytes.get(end) == Some(&b'E') {
                let first = if matches!(bytes.get(end + 1), Some(b'+' | b'-')) { end + 2 } else { end + 1 };
                if digit(first) {
                    end = first;
                    while digit(end) {
                        end += 1;
                    }
                }
            }
            let Ok(number) = rest[..end].parse() else { return error("Unknown symbol") };
            tokens.push(Token::Number(number));
            rest = &rest[end..];
        } else if let Some(name) = FUNCTIONS.iter().find(|f| rest.starts_with(**f)) {
            tokens.push(Token::Function(name));
            rest = &rest[name.len()..];
        } else if let Some((word, token)) = WORDS.iter().find(|(w, _)| rest.starts_with(w)) {
            tokens.push(*token);
            rest = &rest[word.len()..];
        } else {
            return error("Unknown symbol");
        }
        rest = rest.trim_start();
    }
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    depth: u32,
    degrees: bool,
    ans: f64,
}

impl Parser {
    fn peek(&self) -> Option<Token> {
        self.tokens.get(self.pos).copied()
    }

    fn accept(&mut self, op: &'static str) -> bool {
        let found = self.peek() == Some(Token::Op(op));
        if found {
            self.pos += 1;
        }
        found
    }

    fn expression(&mut self) -> Result<f64> {
        let mut value = self.term()?;
        loop {
            if self.accept("+") {
                value += self.term()?;
            } else if self.accept("-") {
                value -= self.term()?;
            } else {
                return Ok(value);
            }
        }
    }

    fn term(&mut self) -> Result<f64> {
        let mut value = self.unary()?;
        loop {
            if self.accept("*") {
                value *= self.unary()?;
                continue;
            }
            let divide = self.accept("/");
            if divide || self.accept("mod") {
                let other = self.unary()?;
                if other == 0.0 {
                    return error("Cannot divide by zero");
                }
                if divide {
                    value /= other;
                } else {
                    // the result takes the sign of the divisor
                    let r = value % other;
                    value = if r != 0.0 && (r < 0.0) != (other < 0.0) { r + other } else { r };
                }
                continue;
            }
            match self.peek() {
                Some(Token::Number(_)) if matches!(self.tokens[self.pos - 1], Token::Number(_)) => {
                    return error("Syntax error"); // e.g. 1..2
                }
                // implicit multiply: 2π, 3(4+1)
                Some(Token::Number(_) | Token::Pi | Token::E | Token::Ans | Token::Function(_) | Token::Op("(")) => {
                    value *= self.unary()?;
                }
                _ => return Ok(value),
            }
        }
    }

    fn unary(&mut self) -> Result<f64> {
        self.depth += 1;
        if self.depth > 500 {
            return error("Number too large");
        }
        let value = if self.accept("-") {
            -self.unary()?
        } else if self.accept("+") {
            self.unary()?
        } else {
            self.power()?
        };
        self.depth -= 1;
        Ok(value)
    }

    fn power(&mut self) -> Result<f64> {
        let value = self.postfix()?;
        if !self.accept("^") {
            return Ok(value);
        }
        let exponent = self.unary()?; // right associative
        if value == 0.0 && exponent < 0.0 {
            return error("Math domain error");
        }
        let result = value.powf(exponent);
        if result.is_nan() {
            return error("Math domain error");
        }
        Ok(result)
    }

    fn postfix(&mut self) -> Result<f64> {
        let mut value = self.primary()?;
        loop {
            if self.accept("%") {
                value /= 100.0;
            } else if self.accept("!") {
                if value < 0.0 || value != value.trunc() {
                    return error("Factorial needs a whole number ≥ 0");
                }
                if value > 170.0 {
                    return error("Number too large");
                }
                value = (1..=value as u32).fold(1.0, |total, k| total * f64::from(k));
            } else {
                return Ok(value);
            }
        }
    }

    fn primary(&mut self) -> Result<f64> {
        let token = self.peek();
        self.pos += 1;
        match token {
            Some(Token::Number(n)) => Ok(n),
            Some(Token::Pi) => Ok(PI),
            Some(Token::E) => Ok(E),
            Some(Token::Ans) => Ok(self.ans),
            Some(Token::Op("(")) => {
                let value = self.expression()?;
                self.close()?;
                Ok(value)
            }
            Some(Token::Function(name)) => {
                let value = if self.accept("(") {
                    let value = self.expression()?;
                    self.close()?;
                    value
                } else {
                    self.unary()? // allows √9
                };
                self.apply(name, value)
            }
            _ => error("Incomplete expression"),
        }
    }

    fn close(&mut self) -> Result<()> {
        // a missing ")" at the very end is fine
        if self.accept(")") || self.peek().is_none() {
            Ok(())
        } else {
            error("Missing )")
        }
    }

    fn apply(&self, name: &str, x: f64) -> Result<f64> {
        let angle = if self.degrees { x.to_radians() } else { x };
        let result = match name {
            "sin" | "cos" | "tan" => {
                if name == "tan" && angle.cos().abs() < 1e-15 {
                    return error("Undefined");
                }
                let result = match name {
                    "sin" => angle.sin(),
                    "cos" => angle.cos(),
                    _ => angle.tan(),
                };
                if result.abs() < 1e-15 {
                    0.0
                } else {
                    result
                }
            }
            "asin" | "acos" | "atan" => {
                let result = match name {
                    "asin" => x.asin(),
                    "acos" => x.acos(),
                    _ => x.atan(),
                };
                if self.degrees {
                    result.to_degrees()
                } else {
                    result
                }
            }
            "sqrt" => x.sqrt(),
            "log" => x.log10(),
            "ln" => x.ln(),
            _ => x.abs(),
        };
        if result.is_nan() || (x == 0.0 && matches!(name, "log" | "ln")) {
            return error("Math domain error");
        }
        Ok(result)
    }
}

pub fn evaluate(text: &str, degrees: bool, ans: f64) -> Result<f64> {
    let mut parser = Parser { tokens: tokenize(text)?, pos: 0, depth: 0, degrees, ans };
    let value = parser.expression()?;
    if parser.peek().is_some() {
        return error("Syntax error");
    }
    if !value.is_finite() {
        return error("Number too large");
    }
    Ok(value)
}

pub fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    crate::sci::show(&crate::sci::Value::Float(value)).replace('e', "E")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results() {
        let cases = [
            ("2+3×4", "14"), ("0.1+0.2", "0.3"), ("(2+3)(4)", "20"), ("2π", "6.28318530718"), ("−2^2", "-4"),
            ("2^3^2", "512"), ("2^−1", "0.5"), ("√9+1", "4"), ("√(16", "4"), ("5!", "120"), ("50%", "0.5"),
            ("10 mod 3", "1"), ("sin(30)", "0.5"), ("sin(180)", "0"), ("asin(1)", "90"), ("log(1000)", "3"),
            ("ln(e)", "1"), ("Ans+1", "1"), ("1E+20", "1E+20"),
        ];
        for (text, expected) in cases {
            assert_eq!(format_number(evaluate(text, true, 0.0).unwrap()), expected, "{text}");
        }
        assert_eq!(format_number(evaluate("sin(π÷2)", false, 0.0).unwrap()), "1");
    }

    #[test]
    fn errors() {
        let deep = "(".repeat(5000);
        for text in ["1÷0", "tan(90)", "√(−1)", "171!", "9^9^9", "(−8)^(1÷3)", "2+", "1..2", "import os",
            deep.as_str(), "10^308×10", "5 mod 0", "ln(0)"] {
            assert!(evaluate(text, true, 0.0).is_err(), "{text:.20}");
        }
    }
}
