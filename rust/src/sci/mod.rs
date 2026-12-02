//! Sci: a small functional language for scientific and complex-number maths.

mod branch;
mod builtins;
mod eval;
mod parser;
mod value;

pub use builtins::clean;
pub use eval::{Interp, Scope};
pub use value::{show, Value};

pub type Result<T> = std::result::Result<T, String>;

pub const HELP: &str = "Examples:
  f(x) = x^3 - 2x + 1          define a function
  diff(f, 2)                   derivative at 2
  integrate(sin, 0, pi)        definite integral
  roots([1, 0, 4])             all roots of x^2 + 4
  solve(x -> cos(x) - x, 1)    solve an equation
  zeta(2), gamma(1 + i)        special functions
  1..5 |> map(x -> x^2) |> sum
Type :names to list everything, :quit to leave.";

/// Stack size for a thread that runs Sci code, so deep recursion is safe.
pub const STACK: usize = 512 * 1024 * 1024;

/// Is this source obviously unfinished (open bracket or trailing operator)?
pub fn unfinished(source: &str) -> bool {
    parser::unfinished(source)
}

/// Run source text. `echo` receives the value of each bare expression, as text.
pub fn run(interp: &mut Interp, scope: &Scope, source: &str) -> Result<()> {
    for statement in parser::parse(source)? {
        let value = interp.eval(&statement, scope)?;
        if !matches!(value, Value::Nothing) {
            let text = show(&value);
            interp.write(&text);
        }
    }
    Ok(())
}
