//! The Lua arithmetic of upstream `data.misc`: numbers, `+`, `-`, `*`, `/`, unary `-`,
//! parentheses, and the game constants `data.<table>["<key>"]` of `Data/Misc.lua`. It evaluates
//! in the order of Lua, so the result has the same bits as upstream's.

use std::iter::Peekable;
use std::str::Chars;

/// Evaluates `text`. `constant` returns the value of `data.<table>["<key>"]`.
pub(super) fn evaluate(
    text: &str,
    constant: &dyn Fn(&str, &str) -> Result<f64, String>,
) -> Result<f64, String> {
    let mut parser = Parser {
        chars: text.chars().peekable(),
        constant,
    };
    let value = parser.sum()?;
    parser.skip_space();
    match parser.chars.next() {
        None => Ok(value),
        Some(ch) => Err(format!("unexpected '{ch}' in '{text}'")),
    }
    .map_err(|err| format!("{err} (in '{text}')"))
}

struct Parser<'a> {
    chars: Peekable<Chars<'a>>,
    constant: &'a dyn Fn(&str, &str) -> Result<f64, String>,
}

impl Parser<'_> {
    fn skip_space(&mut self) {
        while self.chars.next_if(|ch| ch.is_whitespace()).is_some() {}
    }

    fn peek(&mut self) -> Option<char> {
        self.skip_space();
        self.chars.peek().copied()
    }

    fn expect(&mut self, expected: char) -> Result<(), String> {
        match self.peek() {
            Some(ch) if ch == expected => {
                self.chars.next();
                Ok(())
            }
            other => Err(format!("expected '{expected}', found {other:?}")),
        }
    }

    fn sum(&mut self) -> Result<f64, String> {
        let mut value = self.product()?;
        while let Some(op @ ('+' | '-')) = self.peek() {
            self.chars.next();
            let right = self.product()?;
            value = if op == '+' {
                value + right
            } else {
                value - right
            };
        }
        Ok(value)
    }

    fn product(&mut self) -> Result<f64, String> {
        let mut value = self.unary()?;
        while let Some(op @ ('*' | '/')) = self.peek() {
            self.chars.next();
            let right = self.unary()?;
            value = if op == '*' {
                value * right
            } else {
                value / right
            };
        }
        Ok(value)
    }

    fn unary(&mut self) -> Result<f64, String> {
        if self.peek() == Some('-') {
            self.chars.next();
            return Ok(-self.unary()?);
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some('(') => {
                self.chars.next();
                let value = self.sum()?;
                self.expect(')')?;
                Ok(value)
            }
            Some(ch) if ch.is_ascii_digit() || ch == '.' => self.number(),
            Some(ch) if ch.is_ascii_alphabetic() => self.game_constant(),
            other => Err(format!("expected a value, found {other:?}")),
        }
    }

    fn take_while(&mut self, keep: impl Fn(char) -> bool) -> String {
        let mut text = String::new();
        while let Some(ch) = self.chars.next_if(|&ch| keep(ch)) {
            text.push(ch);
        }
        text
    }

    fn number(&mut self) -> Result<f64, String> {
        let text = self.take_while(|ch| ch.is_ascii_digit() || ch == '.');
        text.parse()
            .map_err(|err| format!("invalid number '{text}': {err}"))
    }

    /// `data.<table>["<key>"]`.
    fn game_constant(&mut self) -> Result<f64, String> {
        let path = self.take_while(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.');
        let table = path
            .strip_prefix("data.")
            .filter(|table| !table.is_empty() && !table.contains('.'))
            .ok_or_else(|| format!("expected data.<table>, found '{path}'"))?
            .to_owned();
        self.expect('[')?;
        self.expect('"')?;
        let key = self.take_while(|ch| ch != '"');
        self.expect('"')?;
        self.expect(']')?;
        (self.constant)(&table, &key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn constant(table: &str, key: &str) -> Result<f64, String> {
        match (table, key) {
            ("characterConstants", "mana_regeneration_rate_per_minute_%") => Ok(105.0),
            ("monsterConstants", "stun_base_duration_override_ms") => Ok(350.0),
            ("playerMinionIntrinsicStats", "stun_base_duration_override_ms") => Ok(-150.0),
            _ => Err(format!("unknown constant {table}[{key}]")),
        }
    }

    #[test]
    fn evaluates_upstream_misc_expressions_in_lua_order() -> Result<(), String> {
        assert_eq!(evaluate("1 / 0.033", &constant)?, 1.0 / 0.033);
        assert_eq!(
            evaluate(
                r#"data.characterConstants["mana_regeneration_rate_per_minute_%"] / 60 / 100"#,
                &constant
            )?,
            105.0 / 60.0 / 100.0
        );
        assert_eq!(
            evaluate(
                r#"(data.monsterConstants["stun_base_duration_override_ms"] + data.playerMinionIntrinsicStats["stun_base_duration_override_ms"]) / 1000"#,
                &constant
            )?,
            0.2
        );
        assert_eq!(
            evaluate(
                r#"-data.characterConstants["mana_regeneration_rate_per_minute_%"]"#,
                &constant
            )?,
            -105.0
        );
        assert_eq!(evaluate("2 - 3 * 4", &constant)?, -10.0);
        Ok(())
    }

    #[test]
    fn rejects_unknown_constants_and_trailing_text() {
        assert!(evaluate(r#"data.gameConstants["Missing"]"#, &constant).is_err());
        assert!(evaluate("data.misc.DotDpsCap", &constant).is_err());
        assert!(evaluate("1 / 2)", &constant).is_err());
    }
}
