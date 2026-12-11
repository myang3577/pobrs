//! Parser of the small Lua functions in the display lists.

use std::iter::Peekable;
use std::vec::IntoIter;

use super::lua_function::{BinaryOp, Expr, LuaValue, Statement};

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Word(String),
    Number(f64),
    Text(String),
    Symbol(&'static str),
}

/// Symbols, with the longer ones first.
const SYMBOLS: &[&str] = &[
    "..", "==", "~=", "<=", ">=", "<", ">", "(", ")", ",", ".", "+", "-", "*", "/",
];

/// Operators by precedence, with the weakest first. All of them group to the left here, as `..`
/// gives the same text in either order.
const PRECEDENCE: &[&[(&str, BinaryOp)]] = &[
    &[("or", BinaryOp::Or)],
    &[("and", BinaryOp::And)],
    &[
        ("==", BinaryOp::Equal),
        ("~=", BinaryOp::NotEqual),
        ("<", BinaryOp::Less),
        ("<=", BinaryOp::LessEqual),
        (">", BinaryOp::Greater),
        (">=", BinaryOp::GreaterEqual),
    ],
    &[("..", BinaryOp::Concat)],
    &[("+", BinaryOp::Add), ("-", BinaryOp::Subtract)],
    &[("*", BinaryOp::Multiply), ("/", BinaryOp::Divide)],
];

/// Highest number of tokens of a function. It limits the depth of an expression too.
const MAX_TOKENS: usize = 256;

fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut rest = source.trim_start();
    while let Some(first) = rest.chars().next() {
        let (token, length) = if first.is_ascii_alphabetic() || first == '_' {
            let length = span(rest, |c| c.is_ascii_alphanumeric() || c == '_');
            (Token::Word(rest[..length].to_owned()), length)
        } else if first.is_ascii_digit() {
            let length = span(rest, |c| c.is_ascii_digit() || c == '.');
            let number = rest[..length]
                .parse()
                .map_err(|_| "invalid number".to_owned())?;
            (Token::Number(number), length)
        } else if first == '"' {
            let length = rest[1..].find('"').ok_or("open string")?;
            let text = &rest[1..=length];
            if text.contains('\\') {
                return Err("escape in a string".to_owned());
            }
            (Token::Text(text.to_owned()), length + 2)
        } else {
            let symbol = SYMBOLS
                .iter()
                .find(|symbol| rest.starts_with(**symbol))
                .ok_or_else(|| format!("unknown symbol {first:?}"))?;
            (Token::Symbol(symbol), symbol.len())
        };
        tokens.push(token);
        if tokens.len() > MAX_TOKENS {
            return Err(format!("more than {MAX_TOKENS} tokens"));
        }
        rest = rest[length..].trim_start();
    }
    Ok(tokens)
}

fn span(text: &str, accept: impl Fn(char) -> bool) -> usize {
    text.find(|c| !accept(c)).unwrap_or(text.len())
}

/// Reads `function(params) statements end`.
pub(super) fn parse_function(source: &str) -> Result<Vec<Statement>, String> {
    let mut parser = Parser {
        tokens: tokenize(source)?.into_iter().peekable(),
        params: Vec::new(),
    };
    parser.expect_word("function")?;
    parser.read_params()?;
    let statements = parser.block()?;
    if parser.tokens.next().is_some() {
        return Err("text after the function".to_owned());
    }
    Ok(statements)
}

struct Parser {
    tokens: Peekable<IntoIter<Token>>,
    params: Vec<String>,
}

impl Parser {
    fn accept_symbol(&mut self, symbol: &str) -> bool {
        self.tokens
            .next_if(|token| matches!(token, Token::Symbol(found) if *found == symbol))
            .is_some()
    }

    fn accept_word(&mut self, word: &str) -> bool {
        self.tokens
            .next_if(|token| matches!(token, Token::Word(found) if found == word))
            .is_some()
    }

    fn expect_symbol(&mut self, symbol: &str) -> Result<(), String> {
        if self.accept_symbol(symbol) {
            return Ok(());
        }
        Err(format!("no {symbol:?}"))
    }

    fn expect_word(&mut self, word: &str) -> Result<(), String> {
        if self.accept_word(word) {
            return Ok(());
        }
        Err(format!("no {word:?}"))
    }

    fn name(&mut self) -> Result<String, String> {
        match self.tokens.next() {
            Some(Token::Word(word)) => Ok(word),
            other => Err(format!("no name at {other:?}")),
        }
    }

    fn read_params(&mut self) -> Result<(), String> {
        self.expect_symbol("(")?;
        if self.accept_symbol(")") {
            return Ok(());
        }
        loop {
            let name = self.name()?;
            self.params.push(name);
            if !self.accept_symbol(",") {
                return self.expect_symbol(")");
            }
        }
    }

    /// Reads statements up to the `end` after them.
    fn block(&mut self) -> Result<Vec<Statement>, String> {
        let mut statements = Vec::new();
        while !self.accept_word("end") {
            if self.accept_word("if") {
                let condition = self.expr(0)?;
                self.expect_word("then")?;
                statements.push(Statement::If(condition, self.block()?));
            } else {
                self.expect_word("return")?;
                statements.push(Statement::Return(self.expr(0)?));
            }
        }
        Ok(statements)
    }

    fn expr(&mut self, level: usize) -> Result<Expr, String> {
        let Some(operators) = PRECEDENCE.get(level) else {
            return self.unary();
        };
        let mut left = self.expr(level + 1)?;
        while let Some(&(_, op)) = operators.iter().find(|(text, _)| self.next_is(text)) {
            self.tokens.next();
            let right = self.expr(level + 1)?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn next_is(&mut self, operator: &str) -> bool {
        match self.tokens.peek() {
            Some(Token::Symbol(symbol)) => *symbol == operator,
            Some(Token::Word(word)) => word == operator,
            _ => false,
        }
    }

    fn unary(&mut self) -> Result<Expr, String> {
        if self.accept_word("not") {
            return Ok(Expr::Not(Box::new(self.unary()?)));
        }
        if self.accept_symbol("-") {
            return Ok(Expr::Negate(Box::new(self.unary()?)));
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<Expr, String> {
        match self.tokens.next() {
            Some(Token::Number(number)) => Ok(Expr::Value(LuaValue::Number(number))),
            Some(Token::Text(text)) => Ok(Expr::Value(LuaValue::Text(text))),
            Some(Token::Symbol("(")) => {
                let expr = self.expr(0)?;
                self.expect_symbol(")")?;
                Ok(expr)
            }
            Some(Token::Word(word)) => self.variable(&word),
            other => Err(format!("no value at {other:?}")),
        }
    }

    fn variable(&mut self, word: &str) -> Result<Expr, String> {
        match word {
            "nil" => return Ok(Expr::Value(LuaValue::Nil)),
            "true" => return Ok(Expr::Value(LuaValue::Bool(true))),
            "false" => return Ok(Expr::Value(LuaValue::Bool(false))),
            _ => {}
        }
        let mut path = Vec::new();
        while self.accept_symbol(".") {
            path.push(self.name()?);
        }
        if word == "math" && path == ["huge"] {
            return Ok(Expr::Value(LuaValue::Number(f64::INFINITY)));
        }
        let index = self
            .params
            .iter()
            .position(|param| param == word)
            .ok_or_else(|| format!("unknown variable {word}"))?;
        Ok(if path.is_empty() {
            Expr::Param(index)
        } else {
            Expr::Field(index, path.join("."))
        })
    }
}
