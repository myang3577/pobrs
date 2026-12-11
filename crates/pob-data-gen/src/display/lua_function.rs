//! Functions of the display lists: small Lua functions of a stat value and the output.

use std::cell::Cell;

use serde::Deserialize;

use super::lua_parser::parse_function;
use super::lua_types::{Param, Types, check};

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

/// The source text of a function in the JSON.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LuaSource {
    function: String,
}

/// A condition on the value of a stat and the output.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "LuaSource")]
pub struct StatCondition(LuaFunction);

/// A text for the value of a stat and the output.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "LuaSource")]
pub struct StatText(LuaFunction);

/// A condition on the output.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "LuaSource")]
pub struct OutputCondition(LuaFunction);

impl TryFrom<LuaSource> for StatCondition {
    type Error = String;

    fn try_from(source: LuaSource) -> Result<Self, String> {
        LuaFunction::parse(&source.function, STAT_PARAMS).map(|(function, _)| Self(function))
    }
}

impl TryFrom<LuaSource> for StatText {
    type Error = String;

    fn try_from(source: LuaSource) -> Result<Self, String> {
        let (function, result) = LuaFunction::parse(&source.function, STAT_PARAMS)?;
        if !result.is_text() {
            return Err(format!("no text from {:?}", source.function));
        }
        Ok(Self(function))
    }
}

impl TryFrom<LuaSource> for OutputCondition {
    type Error = String;

    fn try_from(source: LuaSource) -> Result<Self, String> {
        LuaFunction::parse(&source.function, &[Param::Output]).map(|(function, _)| Self(function))
    }
}

impl StatCondition {
    /// Whether the condition holds for a stat with the value `value`.
    #[must_use]
    pub fn holds(&self, value: f64, output: &dyn LuaOutput) -> bool {
        self.0.call(value, output).is_truthy()
    }
}

impl StatText {
    /// The text for a stat with the value `value`.
    #[must_use]
    pub fn text(&self, value: f64, output: &dyn LuaOutput) -> Option<String> {
        self.0.call(value, output).into_text()
    }
}

impl OutputCondition {
    /// Whether the condition holds.
    #[must_use]
    pub fn holds(&self, output: &dyn LuaOutput) -> bool {
        self.0.call(0.0, output).is_truthy()
    }
}

/// The parameters of the functions of a stat.
const STAT_PARAMS: &[Param] = &[Param::Number, Param::Output];

/// A Lua function of upstream. It holds the statements that the display lists use.
#[derive(Debug, Clone, PartialEq)]
struct LuaFunction {
    statements: Vec<Statement>,
    params: &'static [Param],
}

impl LuaFunction {
    /// Reads the source text of a function. Returns the types of its result too.
    fn parse(source: &str, params: &'static [Param]) -> Result<(Self, Types), String> {
        let read = || {
            let statements = parse_function(source)?;
            let result = check(&statements, params)?;
            Ok((Self { statements, params }, result))
        };
        read().map_err(|err: String| format!("{err} in {source:?}"))
    }

    /// Runs the function. An error of Lua, such as a comparison with `nil`, gives `nil`.
    fn call(&self, value: f64, output: &dyn LuaOutput) -> LuaValue {
        let scope = Scope {
            params: self.params,
            value,
            output,
            failed: Cell::new(false),
        };
        let result = scope.run(&self.statements).unwrap_or(LuaValue::Nil);
        if scope.failed.get() {
            return LuaValue::Nil;
        }
        result
    }
}

struct Scope<'a> {
    params: &'a [Param],
    value: f64,
    output: &'a dyn LuaOutput,
    failed: Cell<bool>,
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
        self.failed.set(true);
        LuaValue::Nil
    }

    fn eval(&self, expr: &Expr) -> LuaValue {
        match expr {
            Expr::Value(value) => value.clone(),
            Expr::Param(index) => match self.params.get(*index) {
                Some(Param::Number) => LuaValue::Number(self.value),
                // A table is true in a condition.
                Some(Param::Output) => LuaValue::Bool(true),
                None => LuaValue::Nil,
            },
            Expr::Field(_, name) => self.output.get(name),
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
        Ok(LuaFunction::parse(source, STAT_PARAMS)?
            .0
            .call(value, &output))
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
            assert!(LuaFunction::parse(source, STAT_PARAMS).is_err(), "{source}");
        }
    }

    #[test]
    fn rejects_an_operation_that_it_cannot_run_as_lua() {
        for expression in [
            // Lua makes text from the number.
            "\"Cost \" .. v",
            "\"Cost \" .. (o.ManaCost or 0)",
            "\"Cost \" .. (v > 1 and o.ManaCost)",
            // Lua makes a number from the text.
            "o.ReqStrItem.source + 1",
            "-\"1\"",
            // Lua puts text in order.
            "\"a\" < \"b\"",
            "o.ReqStrItem.source > 1",
            "o == v",
            "o + 1",
            "v.field",
            "v > nil",
        ] {
            let source = format!("function(v,o) return {expression} end");
            assert!(
                LuaFunction::parse(&source, STAT_PARAMS).is_err(),
                "{source}"
            );
        }
        assert!(LuaFunction::parse("function(v,o,x) return x end", STAT_PARAMS).is_err());
        assert!(LuaFunction::parse("function(o) return o.Life end", STAT_PARAMS).is_err());
        assert!(LuaFunction::parse("function(o) return o.Life end", &[Param::Output]).is_ok());
    }

    #[test]
    fn a_text_function_gives_text() {
        let text = |result: &str| {
            let function = format!("function(v,o) return {result} end");
            StatText::try_from(LuaSource { function })
        };
        assert!(text("v > 1 and \"High\" or nil").is_ok());
        assert!(text("v").is_err());
        assert!(text("o.ManaCost").is_err());
        assert!(text("v > 1").is_err());
    }

    #[test]
    fn rejects_a_function_that_is_too_deep_or_too_long() {
        let nested = |depth: usize| {
            let (open, close) = ("(".repeat(depth), ")".repeat(depth));
            LuaFunction::parse(
                &format!("function(v) return {open}v{close} end"),
                STAT_PARAMS,
            )
        };
        assert!(nested(10).is_ok());
        assert!(nested(100_000).is_err());
        let negated = format!("function(v) return {} v end", "not ".repeat(100_000));
        assert!(LuaFunction::parse(&negated, STAT_PARAMS).is_err());
        let chain = format!("function(v) return v{} end", " + v".repeat(100_000));
        assert!(LuaFunction::parse(&chain, STAT_PARAMS).is_err());
        let blocks = format!("function(v) {}", "if v then ".repeat(100_000));
        assert!(LuaFunction::parse(&blocks, STAT_PARAMS).is_err());
    }
}
