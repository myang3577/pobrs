//! The quests: their steps and their rewards.

use std::collections::{BTreeMap, HashMap};

use pob_core::Game;

use super::super::{fact, lines};
use super::{add_new, is_unused};
use crate::extract::skills::dat::{Dat, Row};
use crate::reference::{ReferenceArt, ReferenceEntry, ReferenceTable};

/// Hints of a fight, settings, lists of reward books, and the notes of a quest in the next act.
const INTERNAL: [&str; 9] = [
    "LocalQuest",
    "ConfirmStagedSubmittedHideout",
    "EndgameArbiterOfDivinityUseTowersQuest",
    "EndgameBreachAtlasSkillBooks",
    "EndgameTimeBossStandInHourglass",
    "EndgameUniqueMaps",
    "RitualGroupLeague",
    "a2q8a3",
    "a10q3a11",
];

/// The quests, in the order of the campaign.
pub(super) fn quests(game: Game, dat: &Dat) -> Result<Vec<ReferenceEntry>, String> {
    let mut steps = steps(dat)?;
    let mut rewards = rewards(game, dat)?;
    let mut entries: Vec<(usize, ReferenceEntry)> = Vec::new();
    for quest in dat.rows("Quest")? {
        let (id, name) = (quest.str("Id")?, quest.str("Name")?);
        let is_internal = INTERNAL.iter().any(|part| id.contains(part));
        let tables = [steps.remove(&quest.index()), rewards.remove(&quest.index())];
        let tables: Vec<_> = tables.into_iter().flatten().collect();
        if is_internal || is_unused(&name) || tables.is_empty() {
            continue;
        }
        let quest_type = quest.link("Type", "QuestType")?;
        let quest_type = quest_type.map_or(Ok(String::new()), |row| row.str("Id"))?;
        let (place, kind) = kind(game, quest.int("Act")?, &quest_type);
        let is_optional = quest_type == "Optional";
        let icon = quest.str("Icon")?;
        entries.push((
            place,
            ReferenceEntry {
                id,
                name,
                kind,
                text: Vec::new(),
                facts: is_optional
                    .then(|| fact("Optional", "Yes"))
                    .into_iter()
                    .collect(),
                tables,
                art: (!icon.is_empty()).then_some(ReferenceArt::File(icon)),
            },
        ));
    }
    entries.sort_by_key(|(place, _)| *place);
    Ok(entries.into_iter().map(|(_, entry)| entry).collect())
}

/// The place and the name of the kind of a quest. The quests outside the campaign have an act that
/// no area has.
pub(super) fn kind(game: Game, act: i32, quest_type: &str) -> (usize, String) {
    let last_act = match game {
        Game::Poe1 => 10,
        Game::Poe2 => 6,
    };
    match (usize::try_from(act), quest_type) {
        (_, "MasterMission" | "MasterQuest" | "Hideout") => (100, "Masters and Leagues".to_owned()),
        (Ok(act @ 1..), _) if act <= last_act => (act, format!("Act {act}")),
        (Ok(1..), _) => (99, "Endgame".to_owned()),
        _ => (101, "Other Quests".to_owned()),
    }
}

/// The steps of each quest, in the order of the game. A player can do some of them in another
/// order, or can skip them.
fn steps(dat: &Dat) -> Result<HashMap<usize, ReferenceTable>, String> {
    let mut states: HashMap<usize, Vec<(i32, [String; 2])>> = HashMap::new();
    for state in dat.rows("QuestStates")? {
        let Some(quest) = state.link("Quest", "Quest")? else {
            continue;
        };
        let text = |column| Ok::<_, String>(lines(&fill(&state.str(column)?)).join("\n"));
        let row = [text("Message")?, text("Text")?];
        let states = states.entry(quest.index()).or_default();
        states.push((state.int("Order")?, row));
    }
    let tables = states.into_iter().filter_map(|(quest, mut states)| {
        // The game counts down to the end of the quest.
        states.sort_by_key(|(order, _)| -order);
        let rows = step_rows(states.into_iter().map(|(_, row)| row));
        (!rows.is_empty()).then(|| {
            let table = ReferenceTable {
                title: "Steps".to_owned(),
                columns: ["Step", "Quest log"].map(str::to_owned).to_vec(),
                rows,
            };
            (quest, table)
        })
    });
    Ok(tables.collect())
}

/// The text of a quest state without the values that the game fills in: the passive skill points of
/// a reward, or a number.
pub(super) fn fill(text: &str) -> String {
    let mut text = text.to_owned();
    for word in ["with", "for", "gain", "gained", "received"] {
        text = text.replace(&format!("{word} {{0}}"), &format!("{word} a reward"));
    }
    for index in 0..4 {
        text = text.replace(&format!("{{{index}}}"), "#");
    }
    text
}

/// The rows of the steps with a goal and a text. The game has a state for each order in which a
/// player can do things, and many repeat a goal.
pub(super) fn step_rows(states: impl Iterator<Item = [String; 2]>) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    for [goal, text] in states {
        let is_known = rows.iter().any(|row| row[0] == goal);
        if !is_unused(&goal) && !text.is_empty() && !is_known {
            rows.push(vec![goal, text]);
        }
    }
    rows
}

/// The `GameMode` of a reward that only Ruthless has.
const RUTHLESS: i32 = 2;

/// A reward and the classes that can choose it, all classes when empty.
type Reward = (String, Vec<String>);

/// The rewards of each quest.
fn rewards(game: Game, dat: &Dat) -> Result<HashMap<usize, ReferenceTable>, String> {
    let mut rewards: BTreeMap<usize, Vec<Reward>> = BTreeMap::new();
    for row in dat.rows("QuestRewards")? {
        let Some((quest, (item, classes))) = quest_reward(game, row)? else {
            continue;
        };
        let rewards = rewards.entry(quest).or_default();
        let known = rewards.iter_mut().find(|(known, _)| *known == item);
        match known {
            // The reward is for all classes.
            Some((_, known)) if known.is_empty() || classes.is_empty() => known.clear(),
            Some((_, known)) => classes.into_iter().for_each(|class| add_new(known, class)),
            None => rewards.push((item, classes)),
        }
    }
    let tables = rewards.into_iter();
    Ok(tables
        .map(|(quest, rewards)| (quest, reward_table(rewards)))
        .collect())
}

/// The quest of the reward in `row`, and the reward.
fn quest_reward(game: Game, row: Row<'_>) -> Result<Option<(usize, Reward)>, String> {
    // `Ruthless` has its own rewards.
    if game == Game::Poe1 && row.int("GameMode")? == RUTHLESS {
        return Ok(None);
    }
    let Some(offer) = row.link("Id", "QuestRewardOffers")? else {
        return Ok(None);
    };
    let quest = offer.link("Quest", "Quest")?;
    let (Some(quest), Some(item)) = (quest, row.link("Reward", "BaseItemTypes")?) else {
        return Ok(None);
    };
    let item = reward(row, &item.str("Name")?)?;
    if is_unused(&item) {
        return Ok(None);
    }
    let classes = match game {
        Game::Poe1 => row.links("Characters", "Characters")?,
        Game::Poe2 => Vec::new(),
    };
    let classes = classes.iter().map(|class| class.str("Name"));
    Ok(Some((
        quest.index(),
        (item, classes.collect::<Result<_, _>>()?),
    )))
}

/// The table of the rewards of a quest, with the classes when a reward is for some of them.
fn reward_table(rewards: Vec<Reward>) -> ReferenceTable {
    let has_classes = rewards.iter().any(|(_, classes)| !classes.is_empty());
    let columns = if has_classes { 2 } else { 1 };
    let rows = rewards.into_iter().map(|(item, classes)| {
        let classes = match classes.len() {
            // `PoE` 1 has seven classes.
            0 | 7 => "All".to_owned(),
            _ => classes.join(", "),
        };
        [item, classes].into_iter().take(columns).collect()
    });
    let labels = ["Reward", "Classes"].into_iter().take(columns);
    ReferenceTable {
        title: "Rewards".to_owned(),
        rows: rows.collect(),
        columns: labels.map(str::to_owned).collect(),
    }
}

/// The name of the item `name` with its number and its rarity.
fn reward(row: Row<'_>, name: &str) -> Result<String, String> {
    let rarity = row.link("RewardRarity", "Rarity")?;
    let rarity = rarity.map_or(Ok(String::new()), |rarity| rarity.str("Id"))?;
    let stack = row.int("RewardStack")?;
    Ok(match (stack, rarity.as_str()) {
        (2.., _) => format!("{stack}x {name}"),
        (_, "" | "Normal") => name.to_owned(),
        (_, rarity) => format!("{rarity} {name}"),
    })
}
