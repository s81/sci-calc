//! What the calculator tab does, separate from how it is drawn.

use foo::calc::{evaluate, format_number};

const CONTINUES: [&str; 13] = ["+", "-", "−", "*", "×", "/", "÷", "^", "%", "!", " mod ", "^2", "="];

/// Should typing this after "=" keep the result (rather than start over)?
pub fn continues(text: &str) -> bool {
    // typed or pasted text may carry more than the operator itself, as in "+1"
    CONTINUES.iter().any(|operator| text.starts_with(operator))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Insert(&'static str),
    Equals,
    Clear,
    Back,
    Inverse,
    Negate,
    Angle,
    MemoryClear,
    MemoryRecall,
    MemoryAdd,
    MemorySubtract,
}

pub struct Calculator {
    pub text: String,
    /// Selected characters, as (start, end); equal when there is only a cursor.
    pub selection: (usize, usize),
    pub degrees: bool,
    pub ans: f64,
    pub memory: f64,
    /// True right after "=", so a new digit starts over.
    pub fresh: bool,
    /// (expression, result), newest first.
    pub history: Vec<(String, String)>,
    /// An error to show until the text changes.
    pub message: Option<String>,
}

impl Default for Calculator {
    fn default() -> Self {
        Calculator {
            text: String::new(),
            selection: (0, 0),
            degrees: true,
            ans: 0.0,
            memory: 0.0,
            fresh: false,
            history: Vec::new(),
            message: None,
        }
    }
}

impl Calculator {
    fn byte(&self, character: usize) -> usize {
        self.text.char_indices().nth(character).map_or(self.text.len(), |(i, _)| i)
    }

    pub fn set_text(&mut self, text: String) {
        let end = text.chars().count();
        self.text = text;
        self.selection = (end, end);
        self.message = None;
    }

    fn replace(&mut self, from: usize, to: usize, new: &str) {
        let range = self.byte(from)..self.byte(to);
        self.text.replace_range(range, new);
        let cursor = from + new.chars().count();
        self.selection = (cursor, cursor);
        self.message = None;
    }

    pub fn insert(&mut self, text: &str) {
        if self.fresh {
            if continues(text) {
                let end = self.text.chars().count();
                self.selection = (end, end);
            } else {
                self.set_text(String::new());
            }
            self.fresh = false;
        }
        let (from, to) = self.selection;
        self.replace(from, to, text);
    }

    fn backspace(&mut self) {
        self.fresh = false;
        let (from, to) = self.selection;
        if from != to {
            self.replace(from, to, "");
        } else if from > 0 {
            self.replace(from - 1, from, "");
        }
    }

    pub fn value(&self) -> Result<f64, String> {
        evaluate(&self.text, self.degrees, self.ans)
    }

    pub fn preview(&self) -> String {
        if let Some(message) = &self.message {
            return message.clone();
        }
        let mut line = String::new();
        if self.memory != 0.0 {
            line = format!("M = {}    ", format_number(self.memory));
        }
        if !self.text.trim().is_empty() {
            if let Ok(value) = self.value() {
                line.push_str("= ");
                line.push_str(&format_number(value));
            }
        }
        line
    }

    fn equals(&mut self) {
        let text = self.text.trim().to_string();
        if text.is_empty() {
            return;
        }
        match self.value() {
            Err(message) => self.message = Some(message),
            Ok(value) => {
                self.ans = value;
                let result = format_number(value);
                self.history.insert(0, (text, result.clone()));
                self.history.truncate(200);
                self.set_text(result);
                self.fresh = true;
            }
        }
    }

    pub fn reuse(&mut self, index: usize) {
        if let Some((_, result)) = self.history.get(index) {
            let number = if result.starts_with('-') { format!("({result})") } else { result.clone() };
            self.insert(&number);
        }
    }

    pub fn press(&mut self, action: Action) {
        match action {
            Action::Insert(text) => self.insert(text),
            Action::Equals => self.equals(),
            Action::Clear => {
                self.fresh = false;
                self.set_text(String::new());
            }
            Action::Back => self.backspace(),
            Action::Inverse if !self.text.is_empty() => {
                self.fresh = false;
                self.set_text(format!("1÷({})", self.text));
            }
            Action::Negate if !self.text.is_empty() => {
                self.fresh = false;
                let inner = self.text.strip_prefix("−(").and_then(|t| t.strip_suffix(')'));
                let new = match inner {
                    Some(inner) => inner.to_string(),
                    None => format!("−({})", self.text),
                };
                self.set_text(new);
            }
            Action::Angle => {
                self.degrees = !self.degrees;
                self.message = None;
            }
            Action::MemoryClear => self.memory = 0.0,
            Action::MemoryRecall => {
                let number = format_number(self.memory);
                if self.memory < 0.0 {
                    self.insert(&format!("({number})"));
                } else {
                    self.insert(&number);
                }
            }
            Action::MemoryAdd | Action::MemorySubtract if !self.text.is_empty() => match self.value() {
                Err(message) => self.message = Some(message),
                Ok(value) => {
                    let sign = if action == Action::MemoryAdd { 1.0 } else { -1.0 };
                    self.memory += sign * value;
                    self.fresh = true;
                }
            },
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;

    fn press(c: &mut Calculator, actions: &[Action]) {
        for a in actions {
            c.press(*a);
        }
    }

    #[test]
    fn buttons() {
        let mut c = Calculator::default();
        press(&mut c, &[Insert("7"), Insert("×"), Insert("6"), Equals]);
        assert_eq!(c.text, "42");
        press(&mut c, &[Insert("+"), Insert("8"), Equals]);
        assert_eq!(c.text, "50");
        press(&mut c, &[Insert("3")]);
        assert_eq!(c.text, "3");
        press(&mut c, &[MemoryAdd, Clear, MemoryRecall]);
        assert_eq!(c.text, "3");
        press(&mut c, &[Inverse, Equals]);
        assert_eq!(c.text, "0.333333333333");
        press(&mut c, &[Clear, Insert("5"), Negate]);
        assert_eq!(c.text, "−(5)");
        press(&mut c, &[Negate, Back]);
        assert_eq!(c.text, "");
        c.reuse(0);
        assert_eq!(c.text, "0.333333333333");
    }

    #[test]
    fn editing_in_the_middle() {
        let mut c = Calculator::default();
        c.set_text("π+√9".into());
        c.selection = (1, 1);
        c.insert("×2");
        assert_eq!(c.text, "π×2+√9");
        c.press(Back);
        assert_eq!(c.text, "π×+√9");
        c.selection = (0, 3);
        c.insert("1");
        assert_eq!(c.text, "1√9");
    }

    #[test]
    fn errors_show() {
        let mut c = Calculator::default();
        press(&mut c, &[Insert("1"), Insert("÷"), Insert("0"), Equals]);
        assert_eq!(c.preview(), "Cannot divide by zero");
    }
}
