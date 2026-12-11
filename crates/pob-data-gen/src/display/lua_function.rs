//! Functions of the display lists: small Lua functions of a stat value and the output.

use std::cell::RefCell;

use serde::Deserialize;

use super::lua_parser::parse_function;

/// A Lua value.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaValue {
    /// `nil`.
    Nil,
    /// A boolean.
    Bool(bool),
    /// A number.
    Number(f64),
    /// A string.
    Text(String),
}

impl LuaValue {
    /// Returns whether a condition with this value is true.
    #[must_use]
    pub const fn is_truthy(&self) -> bool {
        !matches!(self, Self::Nil | Self::Bool(false))
    }

    /// Returns the text of a string.
    #[must_use]
    pub fn into_text(self) -> Option<String> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }
}

/// The calculation output that a function reads.
pub trait LuaOutput {
    /// Returns the output `name`. A name in an output table has a point, such as
    /// `MainHand.Accuracy`.
    fn get(&self, name: &str) -> LuaValue;
}

/// An argument of a function.
#[derive(Debug, Clone)]
pub enum LuaArg {
    /// A value.
    Value(LuaValue),
    /// The output table.
    Output,
}

/// Operators with two operands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BinaryOp {
    Or,
    And,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Concat,
    Add,
    Subtract,
    Multiply,
    Divide,
}

/// An expression.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Expr {
    Value(LuaValue),
    /// The parameter with this index.
    Param(usize),
    /// A field of the output table in the parameter with this index.
    Field(usize, String),
    Not(Box<Expr>),
    Negate(Box<Expr>),
    Binary(BinaryOp, Box<Expr>, Box<Expr>),
}

/// A statement.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Statement {
    Return(Expr),
    If(Expr, Vec<Statement>),
}

/// A Lua function of upstream. It holds the statements that the display lists use.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "LuaSource")]
pub struct LuaFunction {
    statements: Vec<Statement>,
}

/// The source text of a function in the JSON.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LuaSource {
    function: String,
}

impl TryFrom<LuaSource> for LuaFunction {
    type Error = String;

    fn try_from(source: LuaSource) -> Result<Self, Self::Error> {
        Self::parse(&source.function)
    }
}

impl LuaFunction {
    /// Reads the source text of a function.
    ///
    /// # Errors
    ///
    /// Returns a message if the function has syntax that this module does not know.
    pub fn parse(source: &str) -> Result<Self, String> {
        parse_function(source)
            .map(|statements| Self { statements })
            .map_err(|err| format!("{err} in {source:?}"))
    }

    /// Runs the function. An error of Lua, such as a comparison with `nil`, gives `nil`.
    #[must_use]
    pub fn call(&self, args: &[LuaArg], output: &dyn LuaOutput) -> LuaValue {
        let scope = Scope {
            args,
            output,
            failed: RefCell::new(false),
        };
        let value = scope.run(&self.statements).unwrap_or(LuaValue::Nil);
        if scope.failed.into_inner() {
            return LuaValue::Nil;
        }
        value
    }

    /// Runs the function with a stat value and the output.
    #[must_use]
    pub fn call_stat(&self, value: f64, output: &dyn LuaOutput) -> LuaValue {
        let args = [LuaArg::Value(LuaValue::Number(value)), LuaArg::Output];
        self.call(&args, output)
    }
}

struct Scope<'a> {
    args: &'a [LuaArg],
    output: &'a dyn LuaOutput,
    failed: RefCell<bool>,
}

impl Scope<'_> {
    fn run(&self, statements: &[Statement]) -> Option<LuaValue> {
        for statement in statements {
            match statement {
                Statement::Return(expr) => return Some(self.eval(expr)),
                Statement::If(condition, body) => {
                    if self.eval(condition).is_truthy()
                        && let Some(value) = self.run(body)
                    {
                        return Some(value);
                    }
                }
            }
        }
        None
    }

    fn fail(&self) -> LuaValue {
        self.failed.replace(true);
        LuaValue::Nil
    }

    fn eval(&self, expr: &Expr) -> LuaValue {
        match expr {
            Expr::Value(value) => value.clone(),
            Expr::Param(index) => match self.args.get(*index) {
                Some(LuaArg::Value(value)) => value.clone(),
                // A table is true in a condition.
                Some(LuaArg::Output) => LuaValue::Bool(true),
                None => LuaValue::Nil,
            },
            Expr::Field(index, name) => match self.args.get(*index) {
                Some(LuaArg::Output) => self.output.get(name),
                _ => self.fail(),
            },
            Expr::Not(expr) => LuaValue::Bool(!self.eval(expr).is_truthy()),
            Expr::Negate(expr) => match self.eval(expr) {
                LuaValue::Number(value) => LuaValue::Number(-value),
                _ => self.fail(),
            },
            Expr::Binary(op, left, right) => self.binary(*op, left, right),
        }
    }

    fn binary(&self, op: BinaryOp, left: &Expr, right: &Expr) -> LuaValue {
        let left = self.eval(left);
        match op {
            BinaryOp::Or if left.is_truthy() => return left,
            BinaryOp::And if !left.is_truthy() => return left,
            _ => {}
        }
        let right = self.eval(right);
        match (op, left, right) {
            (BinaryOp::Or | BinaryOp::And, _, right) => right,
            (BinaryOp::Equal, left, right) => LuaValue::Bool(left == right),
            (BinaryOp::NotEqual, left, right) => LuaValue::Bool(left != right),
            (BinaryOp::Concat, LuaValue::Text(left), LuaValue::Text(right)) => {
                LuaValue::Text(left + &right)
            }
            (op, LuaValue::Number(left), LuaValue::Number(right)) => {
                numeric(op, left, right).unwrap_or_else(|| self.fail())
            }
            _ => self.fail(),
        }
    }
}

fn numeric(op: BinaryOp, left: f64, right: f64) -> Option<LuaValue> {
    Some(match op {
        BinaryOp::Less => LuaValue::Bool(left < right),
        BinaryOp::LessEqual => LuaValue::Bool(left <= right),
        BinaryOp::Greater => LuaValue::Bool(left > right),
        BinaryOp::GreaterEqual => LuaValue::Bool(left >= right),
        BinaryOp::Add => LuaValue::Number(left + right),
        BinaryOp::Subtract => LuaValue::Number(left - right),
        BinaryOp::Multiply => LuaValue::Number(left * right),
        BinaryOp::Divide => LuaValue::Number(left / right),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    struct Output(BTreeMap<&'static str, LuaValue>);

    impl LuaOutput for Output {
        fn get(&self, name: &str) -> LuaValue {
            self.0.get(name).cloned().unwrap_or(LuaValue::Nil)
        }
    }

    fn run(source: &str, value: f64) -> Result<LuaValue, String> {
        let output = Output(BTreeMap::from([
            ("Life", LuaValue::Number(100.0)),
            ("ChaosInoculation", LuaValue::Bool(true)),
            ("ReqStrItem.source", LuaValue::Text("Gem".to_owned())),
            (
                "ReqStrItem.sourceGem.nameSpec",
                LuaValue::Text("Cleave".to_owned()),
            ),
        ]));
        Ok(LuaFunction::parse(source)?.call_stat(value, &output))
    }

    #[test]
    fn runs_conditions_of_upstream() -> Result<(), String> {
        for (source, value, want) in [
            ("function(v,o) return v > 0 end", 1.0, true),
            ("function(v,o) return v < o.Life end", 100.0, false),
            (
                "function(v,o) return (o.TriggerTime or 0) == 0 end",
                1.0,
                true,
            ),
            (
                "function(v,o) return not o.ChaosInoculation end",
                1.0,
                false,
            ),
            ("function() return true end", 0.0, true),
            (
                "function(v,o) return v ~= o.Life and (v ~= o.A or v ~= o.B) end",
                1.0,
                true,
            ),
            (
                "function(v,o) if o.Life then return o.Life > 100 end end",
                1.0,
                false,
            ),
            (
                "function(v,o) return v ~= ((o.Life or 0) + (o.TotalDot or 0)) end",
                100.0,
                false,
            ),
            ("function(v) return v == math.huge end", f64::INFINITY, true),
        ] {
            assert_eq!(run(source, value)?.is_truthy(), want, "{source}");
        }
        Ok(())
    }

    #[test]
    fn gives_the_text_of_a_warning() -> Result<(), String> {
        let source = "function(v,o) return \"You do not meet the requirement of \" .. \
            (o.ReqStrItem.source == \"Item\" and o.ReqStrItem.sourceItem.name or \
            o.ReqStrItem.source == \"Gem\" and o.ReqStrItem.sourceGem.nameSpec) end";
        let want = "You do not meet the requirement of Cleave";
        assert_eq!(run(source, 1.0)?.into_text().as_deref(), Some(want));
        let warn = "function(v) return v >= 10 and \"too much\" end";
        assert_eq!(run(warn, 9.0)?, LuaValue::Bool(false));
        assert_eq!(run(warn, 10.0)?.into_text().as_deref(), Some("too much"));
        Ok(())
    }

    #[test]
    fn an_error_of_lua_gives_nil() -> Result<(), String> {
        assert_eq!(
            run("function(v,o) return not (o.Missing > 0) end", 1.0)?,
            LuaValue::Nil
        );
        Ok(())
    }

    #[test]
    fn rejects_unknown_syntax() {
        for source in [
            "function(v) return call(v) end",
            "function(v) local x = v return x end",
            "function(v) return v",
            "function(v) return v end end",
        ] {
            assert!(LuaFunction::parse(source).is_err(), "{source}");
        }
    }
}
