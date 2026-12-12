//! Level and quality of the gem of the main skill (`CalcPerform.lua:4052-4100`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, ne};

/// `breakdown.GemLevel` and the sources that change the gem's level.
pub(in crate::calc) fn level(
    b: &mut Breakdowns,
    base: u32,
    (item, global): (f64, f64),
    support: i32,
    total: u32,
) {
    let support = f64::from(support);
    let mut lines = source_lines("level", base, item, global, support, 0.0);
    if ne(f64::from(total), f64::from(base) + item + global + support) {
        lines.push(format!("^8Limited to Level {total}"));
    }
    lines.push(format!("= {total}"));
    b.set("GemLevel", lines);
}

/// `breakdown.GemQuality` and the sources that change the gem's quality.
pub(in crate::calc) fn quality(
    b: &mut Breakdowns,
    base: u32,
    (item, global): (f64, f64),
    (support, socket): (i32, u32),
    total: u32,
) {
    let mut lines = source_lines(
        "quality",
        base,
        item,
        global,
        f64::from(support),
        f64::from(socket),
    );
    lines.push(format!("= {total}"));
    b.set("GemQuality", lines);
}

fn source_lines(
    property: &str,
    gem: u32,
    item: f64,
    global: f64,
    support: f64,
    socket: f64,
) -> Vec<String> {
    let mut lines = vec![format!("{gem} ^8({property} from gem)")];
    for (value, source) in [
        (item, "items"),
        (global, "global modifiers"),
        (support, "support"),
        (socket, "socket colour"),
    ] {
        if value != 0.0 {
            let sign = if value > 0.0 { "+" } else { "-" };
            lines.push(format!(
                "{sign} {} ^8({property} from {source})",
                d(value.abs())
            ));
        }
    }
    lines
}
