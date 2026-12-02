//! The evaluator.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::builtins;
use super::parser::Node;
use super::value::{binary, int, list, show, Value};
use super::Result;

/// Deepest chain of calls that are not tail calls.
const MAX_DEPTH: usize = 20_000;

#[derive(Debug)]
pub struct Function {
    pub params: Rc<[String]>,
    body: Rc<Node>,
    scope: Scope,
    pub name: RefCell<String>,
}

impl Function {
    fn bind(&self, args: Vec<Value>) -> Result<Scope> {
        if args.len() != self.params.len() {
            return Err(format!(
                "{} takes {} argument(s), got {}",
                self.name.borrow(),
                self.params.len(),
                args.len()
            ));
        }
        Ok(self.scope.child(self.params.iter().cloned().zip(args).collect()))
    }
}

#[derive(Clone, Debug)]
pub struct Scope(Rc<Frame>);

#[derive(Debug)]
struct Frame {
    values: RefCell<HashMap<String, Value>>,
    parent: Option<Scope>,
}

impl Scope {
    fn new(values: HashMap<String, Value>, parent: Option<Scope>) -> Scope {
        Scope(Rc::new(Frame { values: RefCell::new(values), parent }))
    }

    /// A fresh set of variables on top of the built-in names.
    pub fn global() -> Scope {
        Scope::new(builtins::table(), None).child(HashMap::new())
    }

    fn child(&self, values: HashMap<String, Value>) -> Scope {
        Scope::new(values, Some(self.clone()))
    }

    pub fn set(&self, name: &str, value: Value) {
        self.0.values.borrow_mut().insert(name.to_string(), value);
    }

    pub fn find(&self, name: &str) -> Result<Value> {
        let mut scope = Some(self);
        while let Some(s) = scope {
            if let Some(value) = s.0.values.borrow().get(name) {
                return Ok(value.clone());
            }
            scope = s.0.parent.as_ref();
        }
        Err(format!("unknown name '{name}'"))
    }

    pub fn names(&self) -> Vec<String> {
        let mut found = Vec::new();
        let mut scope = Some(self);
        while let Some(s) = scope {
            found.extend(s.0.values.borrow().keys().cloned());
            scope = s.0.parent.as_ref();
        }
        found.sort();
        found.dedup();
        found
    }
}

pub struct Interp {
    /// Set to true from another thread to interrupt a running script.
    pub stop: Arc<AtomicBool>,
    depth: usize,
    output: Box<dyn FnMut(&str)>,
}

impl Interp {
    pub fn new(output: impl FnMut(&str) + 'static) -> Interp {
        Interp { stop: Arc::new(AtomicBool::new(false)), depth: 0, output: Box::new(output) }
    }

    pub fn write(&mut self, line: &str) {
        (self.output)(line);
    }

    pub fn check_stop(&self) -> Result<()> {
        if self.stop.load(Ordering::Relaxed) {
            Err("stopped".into())
        } else {
            Ok(())
        }
    }

    /// Call a Sci function or a built-in with the given arguments.
    pub fn call(&mut self, function: &Value, args: Vec<Value>) -> Result<Value> {
        match function {
            Value::Function(f) => {
                let scope = f.bind(args)?;
                self.eval(&f.body, &scope)
            }
            Value::Builtin(b) => {
                self.check_stop()?;
                (b.run)(self, &args)
            }
            other => Err(format!("{} is not a function", show(other))),
        }
    }

    pub fn eval(&mut self, node: &Rc<Node>, scope: &Scope) -> Result<Value> {
        if self.depth >= MAX_DEPTH {
            return Err("recursion is too deep".into());
        }
        self.depth += 1;
        let result = self.step(node.clone(), scope.clone());
        self.depth -= 1;
        result
    }

    /// Loops instead of recursing for if, let and calls, so tail calls use no stack.
    fn step(&mut self, mut node: Rc<Node>, mut scope: Scope) -> Result<Value> {
        loop {
            self.check_stop()?;
            let next = match &*node {
                Node::Const(value) => return Ok(value.clone()),
                Node::Name(name) => return scope.find(name),
                Node::Binary(op, a, b) => {
                    let a = self.eval(a, &scope)?;
                    let b = self.eval(b, &scope)?;
                    return binary(op, &a, &b);
                }
                Node::Negate(a) => {
                    let a = self.eval(a, &scope)?;
                    return binary("*", &int(-1), &a);
                }
                Node::Not(a) => return Ok(Value::Bool(!self.eval(a, &scope)?.truthy())),
                Node::List(items) => {
                    let values = items.iter().map(|item| self.eval(item, &scope)).collect::<Result<_>>()?;
                    return Ok(list(values));
                }
                Node::Index(items, index) => {
                    let items = self.eval(items, &scope)?;
                    let index = self.eval(index, &scope)?;
                    let (Value::List(items), Value::Int(index)) = (&items, &index) else {
                        return Err("indexing needs a list and a whole number".into());
                    };
                    let length = items.len() as i64;
                    return match i64::try_from(index) {
                        Ok(k) if k >= -length && k < length => Ok(items[k.rem_euclid(length) as usize].clone()),
                        _ => Err(format!("index {index} is out of range")),
                    };
                }
                Node::Lambda(params, body) => {
                    return Ok(Value::Function(Rc::new(Function {
                        params: params.clone(),
                        body: body.clone(),
                        scope: scope.clone(),
                        name: RefCell::new("lambda".into()),
                    })))
                }
                Node::Define(name, value) => {
                    let value = self.eval(value, &scope)?;
                    if let Value::Function(f) = &value {
                        if *f.name.borrow() == "lambda" {
                            *f.name.borrow_mut() = name.clone();
                        }
                    }
                    scope.set(name, value);
                    return Ok(Value::Nothing);
                }
                Node::If(test, yes, no) => {
                    if self.eval(test, &scope)?.truthy() {
                        yes.clone()
                    } else {
                        no.clone()
                    }
                }
                Node::Let(name, value, body) => {
                    let inner = scope.child(HashMap::new());
                    let value = self.eval(value, &inner)?;
                    inner.set(name, value);
                    scope = inner;
                    body.clone()
                }
                Node::Call(function, args) => {
                    let function = self.eval(function, &scope)?;
                    let args: Vec<Value> = args.iter().map(|a| self.eval(a, &scope)).collect::<Result<_>>()?;
                    match &function {
                        Value::Function(f) => {
                            scope = f.bind(args)?;
                            f.body.clone()
                        }
                        other => return self.call(other, args),
                    }
                }
            };
            node = next;
        }
    }
}
