//! `PoE` 1 generated unique builders for Watcher's Eye, Sublime Vision, Vorana's March, and Bound
//! by Destiny (`Uniques/Special/WatchersEye` and `Uniques/Special/BoundByDestiny`).

use std::collections::BTreeMap;
use std::fmt::Display;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use super::mods::ModEntry;

#[cfg(test)]
mod tests;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WatchersEyeLegacyConfig {
    mods: BTreeMap<String, WatchersEyeLegacyRule>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WatchersEyeLegacyRule {
    version: Option<String>,
    legacy_range: Option<String>,
    rename: Option<String>,
    #[serde(default)]
    exclude: bool,
}

fn parse_legacy_config(text: &str, path: &Path) -> Result<WatchersEyeLegacyConfig, String> {
    let config: WatchersEyeLegacyConfig =
        toml::from_str(text).map_err(|err| format!("invalid TOML in {}: {err}", path.display()))?;
    for (mod_id, rule) in &config.mods {
        if let Err(err) = rule.validate() {
            return Err(format!("{}: mod '{mod_id}': {err}", path.display()));
        }
    }
    Ok(config)
}

impl WatchersEyeLegacyRule {
    fn validate(&self) -> Result<(), &'static str> {
        let has_legacy = self.version.is_some() || self.legacy_range.is_some();
        match (self.exclude, has_legacy, self.rename.is_some()) {
            (true, false, false) | (false, true, false) | (false, false, true) => (),
            (true, _, _) => return Err("exclude cannot be combined with other fields"),
            (false, true, true) => {
                return Err("rename cannot be combined with version or legacy_range");
            }
            (false, false, false) => {
                return Err("expected exclude, version, legacy_range, or rename");
            }
        }
        if [&self.version, &self.legacy_range, &self.rename]
            .into_iter()
            .flatten()
            .any(|value| value.trim().is_empty() || value.contains(['\n', '\r']))
        {
            return Err("version, legacy_range, and rename must each contain one nonempty line");
        }
        Ok(())
    }
}

#[derive(Default)]
struct ItemVariants {
    headers: Vec<String>,
    modifiers: Vec<String>,
}

impl ItemVariants {
    fn push(&mut self, header: String, lines: impl IntoIterator<Item = impl Display>) {
        self.headers.push(header);
        let index = self.headers.len();
        self.modifiers.extend(
            lines
                .into_iter()
                .map(|line| format!("{{variant:{index}}}{line}")),
        );
    }

    fn finish(self, header: &str, fixed_mods: Option<&str>) -> String {
        std::iter::once(header)
            .chain(self.headers.iter().map(String::as_str))
            .chain(fixed_mods)
            .chain(self.modifiers.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Builds Watcher's Eye, Sublime Vision, and Vorana's March from the extracted `WatchersEye` pool
/// and `watchers_eye_legacy.toml`.
pub(super) fn build_watchers_eye_group(
    legacy_path: &Path,
    pool: &BTreeMap<String, ModEntry>,
) -> Result<(String, String, String), String> {
    let legacy_text = fs::read_to_string(legacy_path)
        .map_err(|err| format!("failed to read {}: {err}", legacy_path.display()))?;
    let legacy_cfg = parse_legacy_config(&legacy_text, legacy_path)?;

    let mut watchers = ItemVariants::default();
    let mut sublime = ItemVariants::default();
    let mut vorana = ItemVariants::default();
    watchers.headers.push("Variant: None".to_owned());
    vorana.headers.push("Variant: None".to_owned());
    for (mod_id, entry) in pool {
        if mod_id.starts_with("SublimeVision") {
            let name = space_upper_and_digits(&mod_id.replace("SublimeVision", ""));
            sublime.push(format!("Variant:{name}"), &entry.lines);
        } else if mod_id.starts_with("SummonArbalist") {
            vorana.push(
                format!("Variant:{}", format_vorana_variant(mod_id)),
                &entry.lines,
            );
        } else {
            push_watchers_eye_variants(&mut watchers, mod_id, entry, legacy_cfg.mods.get(mod_id));
        }
    }

    Ok((watchers.finish(
        "Watcher's Eye\nPrismatic Jewel\nSource: Drops from unique{The Elder} or unique{The Elder} (Uber)\nHas Alt Variant: true\nHas Alt Variant Two: true\nSelected Variant: 5\nSelected Alt Variant: 30\nSelected Alt Variant Two: 1",
        Some("Limited to: 1\n(4-6)% increased maximum Energy Shield\n(4-6)% increased maximum Life\n(4-6)% increased maximum Mana"),
    ), sublime.finish(
        "Sublime Vision\nPrismatic Jewel\nShaper Item\nSource: Drops from unique{The Elder} (Uber Uber) or unique{The Shaper} (Uber)\nLimited to: 1",
        None,
    ), vorana.finish(
        "Vorana's March\nRunic Sabatons\nLeague: Expedition\nSource: Drops from unique{Olroth, Origin of the Fall} in normal{Expedition Logbook}\nHas Alt Variant: true\nHas Alt Variant Two: true\nHas Alt Variant Three: true\nSelected Variant: 24\nSelected Alt Variant: 10\nSelected Alt Variant Two: 11\nSelected Alt Variant Three: 13",
        Some("Requires Level 69, 46 Str, 46 Dex, 46 Int\nHas no Sockets\nTriggers Level 20 Summon Arbalists when Equipped\n25% increased Movement Speed"),
    )))
}

fn push_watchers_eye_variants(
    variants: &mut ItemVariants,
    mod_id: &str,
    entry: &ModEntry,
    rule: Option<&WatchersEyeLegacyRule>,
) {
    if rule.is_some_and(|rule| rule.exclude) {
        return;
    }
    let name =
        space_upper_and_digits(&insert_aura_colon(&abbreviate_mod_id(mod_id)).replace("New", ""))
            .replace('_', "")
            .replace("E S", "ES");
    let Some(rule) = rule else {
        variants.push(format!("Variant:{name}"), &entry.lines);
        return;
    };
    if let Some(rename) = &rule.rename {
        variants.push(format!("Variant: {rename}"), &entry.lines);
        return;
    }
    let header = rule.version.as_ref().map_or_else(
        || format!("Variant:{name}"),
        |version| format!("Variant:{name} (Pre {version})"),
    );
    if let Some(range) = &rule.legacy_range {
        variants.push(
            header,
            entry
                .lines
                .iter()
                .map(|line| replace_parens_greedy(line, range)),
        );
        if rule.version.is_some() {
            variants.push(format!("Variant:{name}"), &entry.lines);
        }
    } else {
        variants.push(header, &entry.lines);
    }
}

fn push_indexed_lines(out: &mut Vec<String>, variant_idx: usize, lines: &[String]) {
    for line in lines {
        out.push(format!("{{variant:{variant_idx}}}{line}"));
    }
}

/// Builds Bound by Destiny from the extracted `BoundByDestiny` pool.
pub(super) fn build_bound_by_destiny(pool: &BTreeMap<String, ModEntry>) -> Result<String, String> {
    let mut sorted: Vec<(&str, &str, &ModEntry)> = Vec::with_capacity(pool.len());
    for (mod_id, entry) in pool {
        let kind = entry
            .kind
            .as_deref()
            .ok_or_else(|| format!("BoundByDestiny mod '{mod_id}' missing type"))?;
        sorted.push((kind, mod_id.as_str(), entry));
    }
    sorted.sort_by(|(ka, ida, _), (kb, idb, _)| ka.cmp(kb).then_with(|| ida.cmp(idb)));

    let mut lines = vec![
        "Bound by Destiny\nPrismatic Jewel\nSource: Drops from unique{Incarnation of Neglect} or unique{Incarnation of Fear} or unique{Incarnation of Dread}\nLimited to: 1\nHas Alt Variant: true\nHas Alt Variant Two: true\nSelected Variant: 1\nSelected Alt Variant: 19\nSelected Alt Variant Two: 37".to_owned(),
    ];
    for &(kind, mod_id, _) in &sorted {
        let digits_len = kind.bytes().take_while(u8::is_ascii_digit).count();
        let prefix = format!("{} {}:", &kind[digits_len..], &kind[..digits_len]);
        let abbrev = abbreviate_mod_id(mod_id);
        let stripped = abbrev
            .split(kind)
            .next()
            .unwrap_or(&abbrev)
            .replace("New", "");
        let rest = space_upper_and_digits(&stripped)
            .replace('_', "")
            .replace("E S", "ES")
            .replace("Velocity", "Speed")
            .replace("Permyriad", "");
        lines.push(format!("Variant: {prefix}{rest}"));
    }
    for (idx, &(_, _, entry)) in sorted.iter().enumerate() {
        push_indexed_lines(&mut lines, idx + 1, &entry.lines);
    }
    Ok(lines.join("\n"))
}

fn abbreviate_mod_id(id: &str) -> String {
    id.replace("Increased", "Inc")
        .replace("Reduced", "Red.")
        .replace("Critical", "Crit")
        .replace("Physical", "Phys")
        .replace("Elemental", "Ele")
        .replace("Multiplier", "Mult")
        .replace("EnergyShield", "ES")
}

fn space_upper_and_digits(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        if ch.is_ascii_uppercase() || ch.is_ascii_digit() {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

/// Ports Lua `abbreviateModId(id):gsub("^[Purity Of ]*%u%l+", "%1:")`.
fn insert_aura_colon(abbreviated: &str) -> String {
    let bytes = abbreviated.as_bytes();
    let is_prefix_char = |b: u8| {
        matches!(
            b,
            b'P' | b'u' | b'r' | b'i' | b't' | b'y' | b' ' | b'O' | b'f'
        )
    };
    let max_prefix = bytes.iter().take_while(|&&b| is_prefix_char(b)).count();
    for prefix_len in (0..=max_prefix).rev() {
        if bytes.get(prefix_len).is_some_and(u8::is_ascii_uppercase)
            && bytes
                .get(prefix_len + 1)
                .is_some_and(u8::is_ascii_lowercase)
        {
            let mut end = prefix_len + 2;
            while bytes.get(end).is_some_and(u8::is_ascii_lowercase) {
                end += 1;
            }
            let mut out = String::with_capacity(abbreviated.len() + 1);
            out.push_str(&abbreviated[..end]);
            out.push(':');
            out.push_str(&abbreviated[end..]);
            return out;
        }
    }
    abbreviated.to_owned()
}

fn replace_parens_greedy(line: &str, replacement: &str) -> String {
    if let (Some(start), Some(end)) = (line.find('('), line.rfind(')'))
        && start < end
    {
        let mut out = String::with_capacity(line.len());
        out.push_str(&line[..start]);
        out.push_str(replacement);
        out.push_str(&line[end + 1..]);
        return out;
    }
    line.to_owned()
}

fn format_vorana_variant(mod_id: &str) -> String {
    let base = abbreviate_mod_id(mod_id).replace("SummonArbalist", "");
    let mut name = space_upper_and_digits(&base)
        .replace('_', "")
        .replace("Percent To ", "")
        .replace("Chance To ", "")
        .replace("Targets To ", "");
    for pat in [
        "for 4 seconds On Hit",
        "For 4 seconds On Hit",
        "for 4 Seconds On Hit",
        "For 4 Seconds On Hit",
        "for 4seconds On Hit",
        "For 4seconds On Hit",
        "for 4Seconds On Hit",
        "For 4Seconds On Hit",
    ] {
        name = name.replace(pat, "");
    }
    name.replace(" Percent", "").replace("Number Of ", "")
}
