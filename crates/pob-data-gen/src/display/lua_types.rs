//! Types of the functions in the display lists. An operation that the reader cannot run as Lua
//! runs it is an error, so an export with one fails.

use super::lua_function::{BinaryOp, Expr, LuaValue, Statement};

/// What the parameter of a function holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Param {
    /// The value of a stat.
    Number,
    /// The output table.
    Output,
}

/// Ends of the names of the outputs that are text. The other outputs are numbers or booleans.
const TEXT_OUTPUTS: [&str; 3] = [".source", ".sourceItem.name", ".sourceGem.nameSpec"];

/// The types that a value can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Types(u8);

impl Types {
    const NIL: Self = Self(1);
    const BOOL: Self = Self(2);
    const NUMBER: Self = Self(4);
    const TEXT: Self = Self(8);
    const TABLE: Self = Self(16);

    const fn or(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    const fn and(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    const fn has(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    /// Whether the value is text, unless the function has no value.
    pub(super) const fn is_text(self) -> bool {
        self.has(Self::TEXT) && !self.has(Self::NUMBER) && !self.has(Self::TABLE)
    }

    /// Whether the value is a number, unless an output has none.
    const fn is_number(self) -> bool {
        self.has(Self::NUMBER) && !self.has(Self::TEXT) && !self.has(Self::TABLE)
    }

    fn of_value(value: &LuaValue) -> Self {
        match value {
            LuaValue::Nil => Self::NIL,
            LuaValue::Bool(_) => Self::BOOL,
            LuaValue::Number(_) => Self::NUMBER,
            LuaValue::Text(_) => Self::TEXT,
        }
    }

    fn of_output(name: &str) -> Self {
        if TEXT_OUTPUTS.iter().any(|end| name.ends_with(end)) {
            Self::NIL.or(Self::TEXT)
        } else {
            Self::NIL.or(Self::BOOL).or(Self::NUMBER)
        }
    }
}

/// The types of the result of a function.
pub(super) fn check(statements: &[Statement], params: &[Param]) -> Result<Types, String> {
    let mut result = Types::NIL;
    for statement in statements {
        result = result.or(match statement {
            Statement::Return(expr) => types(expr, params)?,
            Statement::If(condition, body) => {
                types(condition, params)?;
                check(body, params)?
            }
        });
    }
    Ok(result)
}

fn types(expr: &Expr, params: &[Param]) -> Result<Types, String> {
    match expr {
        Expr::Value(value) => Ok(Types::of_value(value)),
        Expr::Param(index) => match params.get(*index) {
            Some(Param::Number) => Ok(Types::NUMBER),
            Some(Param::Output) => Ok(Types::TABLE),
            None => Err("a parameter without a value".to_owned()),
        },
        Expr::Field(index, name) => match params.get(*index) {
            Some(Param::Output) => Ok(Types::of_output(name)),
            _ => Err(format!(
                "the field {name} of a value that is not the output"
            )),
        },
        Expr::Not(expr) => types(expr, params).map(|_| Types::BOOL),
        Expr::Negate(expr) => {
            number(types(expr, params)?)?;
            Ok(Types::NUMBER)
        }
        Expr::Binary(op, left, right) => binary(*op, types(left, params)?, types(right, params)?),
    }
}

fn binary(op: BinaryOp, left: Types, right: Types) -> Result<Types, String> {
    match op {
        BinaryOp::Or => Ok(left.without(Types::NIL).or(right)),
        BinaryOp::And => Ok(left.and(Types::NIL.or(Types::BOOL)).or(right)),
        BinaryOp::Equal | BinaryOp::NotEqual => {
            if left.or(right).has(Types::TABLE) {
                return Err("a comparison of the output table".to_owned());
            }
            Ok(Types::BOOL)
        }
        BinaryOp::Concat if left.is_text() && right.is_text() => Ok(Types::TEXT),
        BinaryOp::Concat => Err("`..` of a value that is not text".to_owned()),
        BinaryOp::Less | BinaryOp::LessEqual | BinaryOp::Greater | BinaryOp::GreaterEqual => {
            number(left).and_then(|()| number(right))?;
            Ok(Types::BOOL)
        }
        BinaryOp::Add | BinaryOp::Subtract | BinaryOp::Multiply | BinaryOp::Divide => {
            number(left).and_then(|()| number(right))?;
            Ok(Types::NUMBER)
        }
    }
}

fn number(types: Types) -> Result<(), String> {
    if types.is_number() {
        return Ok(());
    }
    Err("arithmetic or an order of values that are not numbers".to_owned())
}
