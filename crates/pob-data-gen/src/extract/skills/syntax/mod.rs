//! Reads the Lua table-constructor subset used by upstream skill templates.

mod calls;
mod lexer;
mod literal;
mod table;

use std::collections::{BTreeMap, BTreeSet};

use super::rules::GlobalTables;

use self::lexer::{Token, tokenize};
use self::literal::{is_string, number, string};
pub(super) use self::table::{Key, Table, Value, integer};

pub(super) struct Parser<'a, 'g> {
    tokens: Vec<Token<'a>>,
    index: usize,
    line: usize,
    globals: &'g GlobalTables,
    embedded: Vec<Token<'a>>,
    local_functions: BTreeSet<&'a str>,
}

impl<'a, 'g> Parser<'a, 'g> {
    pub(super) fn new(
        text: &'a str,
        line: usize,
        globals: &'g GlobalTables,
    ) -> Result<Self, String> {
        Ok(Self {
            tokens: tokenize(text, line)?,
            index: 0,
            line,
            globals,
            embedded: Vec::new(),
            local_functions: BTreeSet::new(),
        })
    }

    /// The line of the last token read. After an error, this is the token that caused it.
    pub(super) const fn line(&self) -> usize {
        self.line
    }

    pub(super) fn peek(&self) -> &'a str {
        self.tokens[self.index].text
    }

    pub(super) fn take(&mut self) -> &'a str {
        let token = self.tokens[self.index];
        self.line = token.line;
        self.index += usize::from(!token.text.is_empty());
        token.text
    }

    pub(super) fn accept(&mut self, expected: &str) -> bool {
        if self.peek() == expected {
            self.take();
            true
        } else {
            false
        }
    }

    pub(super) fn expect(&mut self, expected: &str) -> Result<(), String> {
        if self.accept(expected) {
            Ok(())
        } else {
            Err(format!("expected {expected:?}, got {:?}", self.take()))
        }
    }

    pub(super) fn named_field(
        &mut self,
        skills: Option<&BTreeMap<String, Table>>,
    ) -> Result<(Key, Value), String> {
        let key = if self.accept("[") {
            let key = self.value()?.try_into()?;
            self.expect("]")?;
            key
        } else {
            self.name()?.into()
        };
        self.expect("=")?;
        let value = if self.accept("function") {
            self.skip_function()?;
            Value::Function
        } else if self.local_functions.contains(self.peek()) {
            self.take();
            Value::Function
        } else if let Some(skills) = skills
            && self.accept("skills")
        {
            self.expect(".")?;
            let skill = self.name()?;
            self.expect(".")?;
            let field = self.name()?;
            skills
                .get(skill)
                .ok_or_else(|| format!("unknown skill {skill}"))?
                .get(field)
                .clone()
        } else {
            self.value()?
        };
        Ok((key, value))
    }

    pub(super) fn embedded_directives(&mut self) -> impl Iterator<Item = (&'a str, usize)> {
        std::mem::take(&mut self.embedded)
            .into_iter()
            .map(|token| (token.text, token.line))
    }

    pub(super) fn separator(&mut self) -> bool {
        self.accept(",") || self.accept(";")
    }

    pub(super) fn value(&mut self) -> Result<Value, String> {
        let mut value = self.term()?;
        while matches!(self.peek(), "*" | "/") {
            let operator = self.take();
            let left = value.number()?;
            let right = self.term()?.number()?;
            let result = if operator == "*" {
                left * right
            } else {
                left / right
            };
            if !result.is_finite() {
                return Err("non-finite numeric expression".to_owned());
            }
            value = Value::Number(result);
        }
        Ok(value)
    }

    fn term(&mut self) -> Result<Value, String> {
        let token = self.take();
        match token {
            "nil" => Ok(Value::Nil),
            "true" => Ok(true.into()),
            "false" => Ok(false.into()),
            "{" => self.table().map(Value::from),
            "-" => Ok(Value::Number(-number(self.take())?.number()?)),
            _ if is_string(token) => string(token),
            _ if token.starts_with(|ch: char| ch.is_ascii_digit() || ch == '.') => number(token),
            _ if is_name(token) => self.reference(token),
            _ => Err(format!("expected a table value, got {token:?}")),
        }
    }

    fn table(&mut self) -> Result<Table, String> {
        let mut table = Table::default();
        let mut index = 1;
        while !self.accept("}") {
            // Upstream consumes #baseMod lines even within an authored table.
            if self.peek().starts_with("#baseMod ") {
                self.embedded.push(self.tokens[self.index]);
                self.take();
                continue;
            }
            let named = self.peek() == "["
                || is_name(self.peek()) && self.tokens[self.index + 1].text == "=";
            if named {
                let (key, value) = self.named_field(None)?;
                table.set(key, value);
            } else {
                table.set(index, self.value()?);
                index += 1;
            }
            if !self.separator() {
                self.expect("}")?;
                break;
            }
        }
        Ok(table)
    }

    fn name(&mut self) -> Result<&'a str, String> {
        let token = self.take();
        if is_name(token) {
            Ok(token)
        } else {
            Err(format!("expected a name, got {token:?}"))
        }
    }

    fn reference(&mut self, name: &str) -> Result<Value, String> {
        if self.accept("(") {
            return self.call(name);
        }
        let member = if self.accept(".") {
            self.name()?.to_owned()
        } else if self.accept("[") {
            let member = self.take();
            if !is_string(member) {
                return Err(format!("expected string key for {name}, got {member:?}"));
            }
            let member = string(member)?.text()?.to_owned();
            self.expect("]")?;
            member
        } else {
            return Err(format!("unknown value {name}"));
        };
        if name == "bit" && matches!(member.as_str(), "bor" | "band") {
            self.expect("(")?;
            return self.call(&format!("bit.{member}"));
        }
        self.globals.reference(name, &member)
    }

    fn call(&mut self, name: &str) -> Result<Value, String> {
        let mut args = Vec::new();
        if !self.accept(")") {
            loop {
                args.push(self.value()?);
                if self.accept(")") {
                    break;
                }
                self.expect(",")?;
            }
        }
        calls::call(name, args)
    }

    /// Ignore the callback body. Track blocks so a nested end cannot close the function field.
    fn skip_function(&mut self) -> Result<(), String> {
        self.expect("(")?;
        if !self.accept(")") {
            loop {
                self.name()?;
                if self.accept(")") {
                    break;
                }
                self.expect(",")?;
            }
        }
        let mut blocks = vec!["end"];
        while let Some(end) = blocks.last().copied() {
            match self.take() {
                "" => return Err("unterminated function field".to_owned()),
                "function" | "if" | "do" => blocks.push("end"),
                "repeat" => blocks.push("until"),
                token if token == end => {
                    blocks.pop();
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub(super) fn local_function(&mut self) -> Result<(), String> {
        self.expect("function")?;
        let name = self.name()?;
        self.skip_function()?;
        self.local_functions.insert(name);
        Ok(())
    }
}

fn is_name(text: &str) -> bool {
    text.starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '_')
}
