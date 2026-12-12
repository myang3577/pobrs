//! The Aura, Curse, Warcry, and Link boxes (the last branch of upstream `PartyTab:ParseBuffs`).

use std::collections::BTreeMap;

use super::formatted::{FormattedMod, TagValue, lua_number};

/// The box that a [`BuffList`] comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BuffKind {
    Aura,
    Curse,
    Warcry,
    Link,
}

/// One buff of a party member.
#[derive(Debug, Clone, PartialEq)]
pub struct PartyBuff {
    /// Effect in percent (`effectMult`), for example 150.
    pub effect_mult: f64,
    /// Whether the curse is a mark (`isMark`).
    pub is_mark: bool,
    /// Modifiers of the buff at 100% effect.
    pub mods: Vec<FormattedMod>,
}

/// The buffs of one modifier type, by name. Buffs whose name starts with `Vaal` are apart.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BuffGroup {
    /// Buffs by name.
    pub buffs: BTreeMap<String, PartyBuff>,
    /// Vaal buffs by name (the `Vaal` key of upstream).
    pub vaal: BTreeMap<String, PartyBuff>,
}

/// The buffs of a box, by modifier type: `Aura`, `AuraDebuff`, `Curse`, `Warcry`, `Link`,
/// `extraAura`, `otherEffects`, or the `effectType` of another `GlobalEffect` tag.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BuffList {
    /// Groups by modifier type.
    pub groups: BTreeMap<String, BuffGroup>,
    /// Curse limit of the party member (`limit`). Curse box only.
    pub limit: Option<f64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    CurseLimit,
    Name,
    Effect,
    IsMark,
    Stats,
}

const SKIP: &str = "SKIP";

/// State of the parser between lines.
struct Parser {
    kind: BuffKind,
    mode: Mode,
    name: String,
    effect: f64,
    is_mark: bool,
    mod_type: String,
    list: BuffList,
}

impl BuffList {
    /// Reads the text of a box.
    pub(super) fn parse(text: &str, kind: BuffKind) -> Self {
        let mut parser = Parser {
            kind,
            mode: if kind == BuffKind::Curse {
                Mode::CurseLimit
            } else {
                Mode::Name
            },
            name: String::new(),
            effect: 0.0,
            is_mark: false,
            mod_type: match kind {
                BuffKind::Link => "Link",
                BuffKind::Warcry => "Warcry",
                BuffKind::Aura | BuffKind::Curse => "Unknown",
            }
            .to_owned(),
            list: Self::default(),
        };
        for line in text.split('\n') {
            parser.line(line);
        }
        parser.list
    }

    /// The group of a modifier type.
    #[must_use]
    pub fn group(&self, mod_type: &str) -> Option<&BuffGroup> {
        self.groups.get(mod_type)
    }
}

impl Parser {
    fn line(&mut self, line: &str) {
        if line != "---" && line.contains("---") {
            // A comment, such as `--- Curse Limit ---`.
            return;
        }
        match self.mode {
            Mode::CurseLimit if !line.is_empty() => {
                self.list.limit = lua_number(line);
                self.mode = Mode::Name;
            }
            Mode::Name if !line.is_empty() => self.name_line(line),
            Mode::Effect => {
                self.effect = lua_number(line).unwrap_or(0.0);
                self.mode = if self.kind == BuffKind::Curse {
                    Mode::IsMark
                } else {
                    Mode::Stats
                };
            }
            Mode::IsMark => {
                self.is_mark = line == "true";
                self.mode = Mode::Stats;
            }
            _ if line == "---" => self.mode = Mode::Name,
            _ => {
                if line.contains('|') && self.name != SKIP && !line.contains("MinionModifier|LIST")
                {
                    self.stat(line);
                }
            }
        }
    }

    fn name_line(&mut self, line: &str) {
        self.name = line.replace("_Debuff", "");
        self.effect = 0.0;
        if line == "extraAura" || line == "otherEffects" {
            line.clone_into(&mut self.mod_type);
            self.mode = Mode::Stats;
        } else {
            self.mode = Mode::Effect;
            "Unknown".clone_into(&mut self.mod_type);
        }
    }

    /// Reads the name and effect of an `otherEffects` line, `name|effect|modifier`, and returns
    /// the modifier.
    fn other_effect<'l>(&mut self, line: &'l str) -> Option<&'l str> {
        let mut parts = line.splitn(3, '|');
        let (name, effect, rest) = (parts.next()?, parts.next()?, parts.next()?);
        name.clone_into(&mut self.name);
        self.effect = lua_number(effect).unwrap_or(0.0);
        Some(rest)
    }

    /// Takes the `effectType` of the `GlobalEffect` tags of `m` as the modifier type.
    fn adopt_effect_type(&mut self, m: &FormattedMod) {
        for tag in m.tags_of("GlobalEffect") {
            let locked = ["Link", "Warcry", "otherEffects"].contains(&self.mod_type.as_str());
            if let Some(effect_type) = tag.get("effectType").and_then(TagValue::as_text)
                && !locked
            {
                effect_type.clone_into(&mut self.mod_type);
            }
        }
    }

    fn stat(&mut self, line: &str) {
        let line = if self.mod_type == "otherEffects" {
            match self.other_effect(line) {
                Some(rest) => rest,
                None => return,
            }
        } else {
            line
        };
        let Some(mut m) = FormattedMod::parse(line) else {
            return;
        };
        self.adopt_effect_type(&m);
        party_source(&mut m);
        if self.kind == BuffKind::Link {
            link_to_party_members(&mut m);
        }
        let (name, effect, is_mark) = (self.name.clone(), self.effect, self.is_mark);
        let group = self.list.groups.entry(self.mod_type.clone()).or_default();
        let buffs = if name.starts_with("Vaal") {
            &mut group.vaal
        } else {
            &mut group.buffs
        };
        let buff = buffs.entry(name).or_insert_with(|| PartyBuff {
            effect_mult: effect,
            is_mark,
            mods: Vec::new(),
        });
        if buff.effect_mult < effect {
            // Upstream does not keep `isMark` here.
            *buff = PartyBuff {
                effect_mult: effect,
                is_mark: false,
                mods: Vec::new(),
            };
        } else if buff.effect_mult > effect {
            SKIP.clone_into(&mut self.name);
            return;
        }
        buff.mods.push(m);
    }
}

/// Makes the modifiers of the parent of a link the modifiers of the party members.
fn link_to_party_members(m: &mut FormattedMod) {
    m.name = m.name.replace("Parent", "PartyMember");
    for tag in &mut m.tags {
        if let Some(actor) = tag.get_mut("actor")
            && actor.is_text("parent")
        {
            *actor = TagValue::Text("partyMembers".to_owned());
        }
    }
}

/// Names the item of an item source as a party item: `Item:3:Name` becomes `Party - Name`.
fn party_source(m: &mut FormattedMod) {
    let Some(rest) = m
        .source
        .find("Item:")
        .map(|at| &m.source[at + "Item:".len()..])
    else {
        return;
    };
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if let Some(name) = rest[digits..].strip_prefix(':').filter(|_| digits > 0)
        && !name.is_empty()
    {
        m.source = format!("Party - {name}");
    }
}
