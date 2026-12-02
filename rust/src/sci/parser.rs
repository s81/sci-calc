//! Lexer and recursive descent parser.

use std::rc::Rc;

use num_bigint::BigInt;
use num_complex::Complex64;

use super::value::Value;
use super::Result;

#[derive(Debug)]
pub enum Node {
    Const(Value),
    Name(String),
    Binary(&'static str, Rc<Node>, Rc<Node>),
    Negate(Rc<Node>),
    Not(Rc<Node>),
    List(Vec<Rc<Node>>),
    Index(Rc<Node>, Rc<Node>),
    Lambda(Rc<[String]>, Rc<Node>),
    Define(String, Rc<Node>),
    If(Rc<Node>, Rc<Node>, Rc<Node>),
    Let(String, Rc<Node>, Rc<Node>),
    Call(Rc<Node>, Vec<Rc<Node>>),
}

#[derive(Clone, Debug)]
enum Kind {
    Num(Value),
    Str(String),
    Name(String),
    /// A keyword or an operator.
    Sym(&'static str),
    End,
    Eof,
}

#[derive(Clone, Debug)]
struct Token {
    kind: Kind,
    line: usize,
}

const SYMBOLS: [&str; 22] = [
    "|>", "->", "..", "==", "!=", "<=", ">=", "-", "+", "*", "/", "%", "^", "!", "<", ">", "=", "(", ")", ",", "[", "]",
];
const KEYWORDS: [&str; 8] = ["if", "then", "else", "let", "in", "and", "or", "not"];
/// A line ending with one of these continues on the next.
const OPEN_END: [&str; 25] = [
    "+", "-", "*", "/", "%", "^", "=", "->", "|>", ",", "==", "!=", "<", ">", "<=", ">=", "..", "if", "then", "else",
    "let", "in", "and", "or", "not",
];
/// A line starting with one of these continues the previous one.
const OPEN_START: [&str; 6] = ["|>", "then", "else", "in", "and", "or"];

fn lex(source: &str) -> Result<Vec<Token>> {
    let chars: Vec<char> = source.chars().collect();
    let at = |i: usize| chars.get(i).copied().unwrap_or('\0');
    let mut tokens = Vec::new();
    let (mut pos, mut line, mut depth) = (0usize, 1usize, 0i64);
    while pos < chars.len() {
        let c = chars[pos];
        let start = pos;
        if c == ' ' || c == '\t' || c == '\r' {
            pos += 1;
        } else if c == '#' {
            while pos < chars.len() && chars[pos] != '\n' {
                pos += 1;
            }
        } else if c == '\n' || c == ';' {
            if depth <= 0 {
                tokens.push(Token { kind: Kind::End, line });
            }
            if c == '\n' {
                line += 1;
            }
            pos += 1;
        } else if c.is_ascii_digit() || (c == '.' && at(pos + 1).is_ascii_digit()) {
            let mut real = c == '.';
            if c == '.' {
                pos += 1;
            }
            while at(pos).is_ascii_digit() {
                pos += 1;
            }
            if !real && at(pos) == '.' && at(pos + 1).is_ascii_digit() {
                real = true;
                pos += 1;
                while at(pos).is_ascii_digit() {
                    pos += 1;
                }
            }
            if matches!(at(pos), 'e' | 'E') {
                let digits = if matches!(at(pos + 1), '+' | '-') { pos + 2 } else { pos + 1 };
                if at(digits).is_ascii_digit() {
                    real = true;
                    pos = digits;
                    while at(pos).is_ascii_digit() {
                        pos += 1;
                    }
                }
            }
            let text: String = chars[start..pos].iter().collect();
            let bad = || format!("line {line}: bad number {text}");
            let imaginary = at(pos) == 'i' && !(at(pos + 1).is_ascii_alphanumeric() || at(pos + 1) == '_');
            let value = if imaginary {
                pos += 1;
                Value::Complex(Complex64::new(0.0, text.parse().map_err(|_| bad())?))
            } else if real {
                Value::Float(text.parse().map_err(|_| bad())?)
            } else {
                if text.len() > 5000 {
                    return Err(format!("line {line}: number is too long"));
                }
                Value::Int(text.parse::<BigInt>().map_err(|_| bad())?)
            };
            tokens.push(Token { kind: Kind::Num(value), line });
            // implicit multiplication: 2x, 3(x + 1)
            let next = at(pos);
            if next == '(' || next == '_' || next.is_alphabetic() {
                tokens.push(Token { kind: Kind::Sym("*"), line });
            }
        } else if c.is_ascii_alphabetic() || c == '_' || c == 'π' {
            pos += 1;
            if c != 'π' {
                while at(pos).is_ascii_alphanumeric() || at(pos) == '_' {
                    pos += 1;
                }
            }
            let mut word: String = chars[start..pos].iter().collect();
            if word == "π" {
                word = "pi".into();
            }
            let kind = match KEYWORDS.iter().find(|k| **k == word) {
                Some(k) => Kind::Sym(k),
                None => Kind::Name(word),
            };
            tokens.push(Token { kind, line });
        } else if c == '"' {
            pos += 1;
            while pos < chars.len() && chars[pos] != '"' && chars[pos] != '\n' {
                pos += 1;
            }
            if at(pos) != '"' {
                return Err(format!("line {line}: unexpected character '\"'"));
            }
            let text: String = chars[start + 1..pos].iter().collect();
            tokens.push(Token { kind: Kind::Str(text), line });
            pos += 1;
        } else {
            // two-character operators are listed first
            let found = SYMBOLS.iter().find(|s| s.chars().enumerate().all(|(k, ch)| at(pos + k) == ch));
            let Some(symbol) = found else {
                return Err(format!("line {line}: unexpected character '{c}'"));
            };
            match *symbol {
                "(" | "[" => depth += 1,
                ")" | "]" => depth -= 1,
                _ => {}
            }
            pos += symbol.len();
            tokens.push(Token { kind: Kind::Sym(symbol), line });
        }
    }

    // drop line ends where the statement clearly continues
    let mut following: Vec<bool> = vec![false; tokens.len()];
    let mut opens = false;
    for (i, token) in tokens.iter().enumerate().rev() {
        following[i] = opens;
        if !matches!(token.kind, Kind::End) {
            opens = matches!(token.kind, Kind::Sym(s) if OPEN_START.contains(&s));
        }
    }
    let mut cleaned: Vec<Token> = Vec::new();
    for (i, token) in tokens.into_iter().enumerate() {
        if matches!(token.kind, Kind::End) {
            let ends_open = matches!(cleaned.last().map(|t| &t.kind), Some(Kind::Sym(s)) if OPEN_END.contains(s));
            if ends_open || following[i] {
                continue;
            }
        }
        cleaned.push(token);
    }
    cleaned.push(Token { kind: Kind::Eof, line });
    Ok(cleaned)
}

pub fn unfinished(source: &str) -> bool {
    let Ok(tokens) = lex(source) else { return false };
    let mut depth = 0i64;
    let mut last = None;
    for token in &tokens {
        match token.kind {
            Kind::Sym("(" | "[") => depth += 1,
            Kind::Sym(")" | "]") => depth -= 1,
            _ => {}
        }
        if !matches!(token.kind, Kind::End | Kind::Eof) {
            last = Some(token.kind.clone());
        }
    }
    depth > 0 || matches!(last, Some(Kind::Sym(s)) if OPEN_END.contains(&s))
}

const MAX_NESTING: usize = 1000;

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
}

type Tree = Result<Rc<Node>>;

impl Parser {
    fn token(&self, offset: usize) -> &Token {
        &self.tokens[(self.pos + offset).min(self.tokens.len() - 1)]
    }

    fn is(&self, symbol: &str) -> bool {
        self.is_at(0, symbol)
    }

    fn is_at(&self, offset: usize, symbol: &str) -> bool {
        matches!(self.token(offset).kind, Kind::Sym(s) if s == symbol)
    }

    fn accept(&mut self, symbol: &str) -> bool {
        let found = self.is(symbol);
        if found {
            self.pos += 1;
        }
        found
    }

    fn fail<T>(&self, expected: &str) -> Result<T> {
        let token = self.token(0);
        let found = match &token.kind {
            Kind::End => "end of line".to_string(),
            Kind::Eof => "end of input".to_string(),
            Kind::Num(v) => super::value::show(v),
            Kind::Str(s) | Kind::Name(s) => s.clone(),
            Kind::Sym(s) => s.to_string(),
        };
        Err(format!("line {}: expected '{expected}' but found '{found}'", token.line))
    }

    fn expect(&mut self, symbol: &str) -> Result<()> {
        if self.accept(symbol) {
            Ok(())
        } else {
            self.fail(symbol)
        }
    }

    fn name(&mut self) -> Result<String> {
        if let Kind::Name(name) = &self.token(0).kind {
            let name = name.clone();
            self.pos += 1;
            Ok(name)
        } else {
            self.fail("name")
        }
    }

    /// Does `symbol` follow the bracket group starting at `offset`?
    fn after_parens(&self, mut offset: usize, symbol: &str) -> bool {
        let mut depth = 0i64;
        while !matches!(self.token(offset).kind, Kind::Eof) {
            if self.is_at(offset, "(") {
                depth += 1;
            } else if self.is_at(offset, ")") {
                depth -= 1;
            }
            offset += 1;
            if depth == 0 {
                break;
            }
        }
        self.is_at(offset, symbol)
    }

    fn params(&mut self) -> Result<Rc<[String]>> {
        self.expect("(")?;
        let mut names = Vec::new();
        while !self.accept(")") {
            names.push(self.name()?);
            if !self.is(")") {
                self.expect(",")?;
            }
        }
        Ok(names.into())
    }

    fn statement(&mut self) -> Tree {
        if matches!(self.token(0).kind, Kind::Name(_)) {
            if self.is_at(1, "=") {
                let name = self.name()?;
                self.expect("=")?;
                return Ok(Rc::new(Node::Define(name, self.expr()?)));
            }
            if self.is_at(1, "(") && self.after_parens(1, "=") {
                let name = self.name()?;
                let params = self.params()?;
                self.expect("=")?;
                let function = Rc::new(Node::Lambda(params, self.expr()?));
                return Ok(Rc::new(Node::Define(name, function)));
            }
        }
        self.expr()
    }

    /// Guard against stack overflow on absurdly nested input.
    fn nested(&mut self, parse: fn(&mut Self) -> Tree) -> Tree {
        self.depth += 1;
        if self.depth > MAX_NESTING {
            return Err("expression is nested too deeply".into());
        }
        let result = parse(self);
        self.depth -= 1;
        result
    }

    fn expr(&mut self) -> Tree {
        self.nested(Self::expr_inner)
    }

    fn expr_inner(&mut self) -> Tree {
        if self.accept("if") {
            let test = self.expr()?;
            self.expect("then")?;
            let yes = self.expr()?;
            self.expect("else")?;
            return Ok(Rc::new(Node::If(test, yes, self.expr()?)));
        }
        if self.accept("let") {
            let name = self.name()?;
            let value = if self.is("(") {
                let params = self.params()?;
                self.expect("=")?;
                Rc::new(Node::Lambda(params, self.expr()?))
            } else {
                self.expect("=")?;
                self.expr()?
            };
            self.expect("in")?;
            return Ok(Rc::new(Node::Let(name, value, self.expr()?)));
        }
        if matches!(self.token(0).kind, Kind::Name(_)) && self.is_at(1, "->") {
            let name = self.name()?;
            self.expect("->")?;
            return Ok(Rc::new(Node::Lambda(vec![name].into(), self.expr()?)));
        }
        if self.is("(") && self.after_parens(0, "->") {
            let params = self.params()?;
            self.expect("->")?;
            return Ok(Rc::new(Node::Lambda(params, self.expr()?)));
        }
        self.pipe()
    }

    fn pipe(&mut self) -> Tree {
        let mut value = self.logic_or()?;
        let mut links = 0;
        while self.accept("|>") {
            links = self.chain(links)?;
            let target = self.logic_or()?;
            value = match &*target {
                // xs |> map(f)  means  map(f, xs)
                Node::Call(function, args) => {
                    let mut args = args.clone();
                    args.push(value);
                    Rc::new(Node::Call(function.clone(), args))
                }
                // x |> f  means  f(x)
                _ => Rc::new(Node::Call(target, vec![value])),
            };
        }
        Ok(value)
    }

    /// Long operator chains build deep trees, so limit them too.
    fn chain(&self, links: usize) -> Result<usize> {
        if links >= 5 * MAX_NESTING {
            Err("expression is too long".into())
        } else {
            Ok(links + 1)
        }
    }

    fn logic_or(&mut self) -> Tree {
        let mut value = self.logic_and()?;
        let mut links = 0;
        while self.accept("or") {
            links = self.chain(links)?;
            let yes = Rc::new(Node::Const(Value::Bool(true)));
            value = Rc::new(Node::If(value, yes, self.logic_and()?));
        }
        Ok(value)
    }

    fn logic_and(&mut self) -> Tree {
        let mut value = self.logic_not()?;
        let mut links = 0;
        while self.accept("and") {
            links = self.chain(links)?;
            let no = Rc::new(Node::Const(Value::Bool(false)));
            value = Rc::new(Node::If(value, self.logic_not()?, no));
        }
        Ok(value)
    }

    fn logic_not(&mut self) -> Tree {
        if self.accept("not") {
            return Ok(Rc::new(Node::Not(self.nested(Self::logic_not)?)));
        }
        self.comparison()
    }

    fn operator(&mut self, choices: &[&'static str]) -> Option<&'static str> {
        let found = choices.iter().copied().find(|s| self.is(s))?;
        self.pos += 1;
        Some(found)
    }

    fn comparison(&mut self) -> Tree {
        let value = self.span()?;
        match self.operator(&["==", "!=", "<", ">", "<=", ">="]) {
            Some(op) => Ok(Rc::new(Node::Binary(op, value, self.span()?))),
            None => Ok(value),
        }
    }

    fn span(&mut self) -> Tree {
        let value = self.additive()?;
        match self.operator(&[".."]) {
            Some(op) => Ok(Rc::new(Node::Binary(op, value, self.additive()?))),
            None => Ok(value),
        }
    }

    fn additive(&mut self) -> Tree {
        let mut value = self.multiplicative()?;
        let mut links = 0;
        while let Some(op) = self.operator(&["+", "-"]) {
            links = self.chain(links)?;
            value = Rc::new(Node::Binary(op, value, self.multiplicative()?));
        }
        Ok(value)
    }

    fn multiplicative(&mut self) -> Tree {
        let mut value = self.unary()?;
        let mut links = 0;
        while let Some(op) = self.operator(&["*", "/", "%"]) {
            links = self.chain(links)?;
            value = Rc::new(Node::Binary(op, value, self.unary()?));
        }
        Ok(value)
    }

    fn unary(&mut self) -> Tree {
        if self.accept("-") {
            return Ok(Rc::new(Node::Negate(self.nested(Self::unary)?)));
        }
        self.power()
    }

    fn power(&mut self) -> Tree {
        let value = self.postfix()?;
        if self.accept("^") {
            return Ok(Rc::new(Node::Binary("^", value, self.nested(Self::unary)?)));
        }
        Ok(value)
    }

    fn postfix(&mut self) -> Tree {
        let mut value = self.primary()?;
        let mut links = 0;
        loop {
            if self.accept("(") {
                let args = self.items(")")?;
                value = Rc::new(Node::Call(value, args));
            } else if self.accept("[") {
                let index = self.expr()?;
                self.expect("]")?;
                value = Rc::new(Node::Index(value, index));
            } else if self.accept("!") {
                let factorial = Rc::new(Node::Name("factorial".into()));
                value = Rc::new(Node::Call(factorial, vec![value]));
            } else {
                return Ok(value);
            }
            links = self.chain(links)?;
        }
    }

    fn items(&mut self, closer: &str) -> Result<Vec<Rc<Node>>> {
        let mut found = Vec::new();
        while !self.accept(closer) {
            found.push(self.expr()?);
            if !self.is(closer) {
                self.expect(",")?;
            }
        }
        Ok(found)
    }

    fn primary(&mut self) -> Tree {
        let node = match &self.token(0).kind {
            Kind::Num(value) => Some(Node::Const(value.clone())),
            Kind::Str(text) => Some(Node::Const(Value::Str(text.as_str().into()))),
            Kind::Name(name) => Some(Node::Name(name.clone())),
            _ => None,
        };
        if let Some(node) = node {
            self.pos += 1;
            return Ok(Rc::new(node));
        }
        if self.accept("(") {
            let value = self.expr()?;
            self.expect(")")?;
            return Ok(value);
        }
        if self.accept("[") {
            return Ok(Rc::new(Node::List(self.items("]")?)));
        }
        self.fail("expression")
    }
}

pub fn parse(source: &str) -> Result<Vec<Rc<Node>>> {
    let mut parser = Parser { tokens: lex(source)?, pos: 0, depth: 0 };
    let mut statements = Vec::new();
    while !matches!(parser.token(0).kind, Kind::Eof) {
        if matches!(parser.token(0).kind, Kind::End) {
            parser.pos += 1;
            continue;
        }
        statements.push(parser.statement()?);
        match parser.token(0).kind {
            Kind::Eof => {}
            Kind::End => parser.pos += 1,
            _ => return parser.fail("end"),
        }
    }
    Ok(statements)
}
