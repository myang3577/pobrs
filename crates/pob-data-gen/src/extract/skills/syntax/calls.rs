//! The skill constructors used by the template statements.

use super::table::{Table, Value, integer};

pub(super) fn call(name: &str, args: Vec<Value>) -> Result<Value, String> {
    let mut args = args.into_iter();
    let mut next = || args.next().unwrap_or(Value::Nil);
    let (name, kind, value, flags, keywords) = match name {
        "bit.bor" => return bit_combine(args, 0, |bits, arg| bits | arg),
        "bit.band" => return bit_combine(args, u32::MAX, |bits, arg| bits & arg),
        "mod" => (next(), next(), next(), next(), next()),
        "flag" => (next(), "FLAG".into(), true.into(), 0.into(), 0.into()),
        "skill" => (
            "SkillData".into(),
            "LIST".into(),
            Table::fields([("key", next()), ("value", next())]).into(),
            0.into(),
            0.into(),
        ),
        _ => return Err(format!("unsupported call {name}")),
    };
    name.text()?;
    Ok(modifier(name, kind, value, &flags, &keywords, args))
}

fn modifier(
    name: Value,
    kind: Value,
    value: Value,
    flags: &Value,
    keywords: &Value,
    args: impl Iterator<Item = Value>,
) -> Value {
    // Lua's ipairs stops at the first nil even when later arguments contain tags.
    let tags = [flags, keywords]
        .into_iter()
        .filter(|value| !keywords.is_nil() && matches!(value, Value::Table(_)))
        .cloned()
        .chain(
            args.take_while(|value| !value.is_nil())
                .filter(|value| matches!(value, Value::Table(_))),
        );
    let mut result = Table::sequence(tags);
    result.set("name", name);
    result.set("type", kind);
    result.set("value", value);
    result.set("flags", Value::Number(flags.number().unwrap_or(0.0)));
    result.set(
        "keywordFlags",
        Value::Number(keywords.number().unwrap_or(0.0)),
    );
    result.into()
}

fn bit_combine(
    args: impl Iterator<Item = Value>,
    mut bits: u32,
    combine: impl Fn(u32, u32) -> u32,
) -> Result<Value, String> {
    for arg in args {
        let bytes = integer(arg.number()?)?.to_le_bytes();
        bits = combine(
            bits,
            u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        );
    }
    Ok(Value::Number(f64::from(i32::from_le_bytes(
        bits.to_le_bytes(),
    ))))
}
