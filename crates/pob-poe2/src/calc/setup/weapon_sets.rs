//! The weapon set of each skill group, which decides the weapons, passives, and modifiers of its
//! skills (`SkillsTab.lua:1379-1540`, `CalcSetup.lua:2532-2562`).

use std::borrow::Cow;
use std::cell::OnceCell;

use pob_core::CalcMode;
use pob_core::build_xml::{BuildDocument, ItemSet, SkillGroup, SkillWeaponSets};
use serde::{Deserialize, Serialize};

use super::{Env, active_item_set, apply_group_gems, build_env};
use crate::calc::skill::{self, MainSkill};
use crate::calc::{Performed, Poe2GameData, offence, perform};

/// Source of the group of a weapon's default attack.
pub(in crate::calc) const DEFAULT_ATTACK_SOURCE: &str = "Default Attack";

/// One of the two weapon sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WeaponSet {
    First,
    Second,
}

impl WeaponSet {
    const ALL: [Self; 2] = [Self::First, Self::Second];

    /// The set that the active item set of `doc` uses.
    fn of_items(doc: &BuildDocument) -> Self {
        if active_item_set(doc).is_some_and(|set| set.use_second_weapon_set) {
            Self::Second
        } else {
            Self::First
        }
    }

    const fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }

    const fn index(self) -> usize {
        match self {
            Self::First => 0,
            Self::Second => 1,
        }
    }

    const fn choice(self) -> SkillWeaponSets {
        match self {
            Self::First => SkillWeaponSets::Set1,
            Self::Second => SkillWeaponSets::Set2,
        }
    }
}

/// Reason that the user cannot choose the weapon sets of a skill group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FixedWeaponSets {
    /// An item in a weapon slot grants the skill.
    Item,
    /// The skill is the default attack of a weapon.
    DefaultAttack,
    /// The skill reserves Spirit in both sets.
    ReservesInAllSets,
}

/// The weapon sets of a skill group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupWeaponSets {
    /// The sets that the group uses.
    pub sets: SkillWeaponSets,
    /// Whether the main skill of the group can use the weapons of set 1.
    pub set1_valid: bool,
    /// Whether the main skill of the group can use the weapons of set 2.
    pub set2_valid: bool,
    /// Reason that the user cannot choose the sets.
    pub fixed: Option<FixedWeaponSets>,
}

/// The set of the weapon that grants the skill of `group`.
fn granting_weapon_set(group: &SkillGroup) -> Option<WeaponSet> {
    let source = group.source.as_deref()?;
    if !source.starts_with("Item:") && source != DEFAULT_ATTACK_SOURCE {
        return None;
    }
    match group.slot.as_deref()? {
        "Weapon 1" | "Weapon 2" => Some(WeaponSet::First),
        "Weapon 1 Swap" | "Weapon 2 Swap" => Some(WeaponSet::Second),
        _ => None,
    }
}

/// The sets that `group` uses, without the automatic choice.
fn stored_choice(group: &SkillGroup) -> SkillWeaponSets {
    granting_weapon_set(group).map_or(group.weapon_sets, WeaponSet::choice)
}

/// The set that a choice selects. `items` is the set that the items use.
const fn selected(choice: SkillWeaponSets, items: WeaponSet) -> WeaponSet {
    match choice {
        SkillWeaponSets::Both => items,
        SkillWeaponSets::Set1 => WeaponSet::First,
        SkillWeaponSets::Set2 => WeaponSet::Second,
    }
}

/// Whether the skills of `group` use the weapon set that the items of `doc` use.
pub(in crate::calc) fn in_use(doc: &BuildDocument, group: &SkillGroup) -> bool {
    let items = WeaponSet::of_items(doc);
    selected(stored_choice(group), items) == items
}

/// Whether the skills of `group` affect skills of the other weapon set. A default attack without
/// other gems does not.
fn affects_other_set(group: &SkillGroup) -> bool {
    group.enabled
        && (group.source.as_deref() != Some(DEFAULT_ATTACK_SOURCE)
            || group.gems.len() > 1
            || group.include_in_full_dps)
}

fn groups(doc: &BuildDocument) -> &[SkillGroup] {
    skill::active_skill_set(doc).map_or(&[], |set| set.groups.as_slice())
}

/// Makes the items of `doc` use `set`.
fn use_set(doc: &mut BuildDocument, set: WeaponSet) {
    let active = doc.active_item_set;
    if doc.item_sets.is_empty() {
        doc.item_sets.push(ItemSet {
            id: active,
            ..ItemSet::default()
        });
    }
    let index = doc.item_sets.iter().position(|set| set.id == active);
    if let Some(items) = doc.item_sets.get_mut(index.unwrap_or(0)) {
        items.use_second_weapon_set = set == WeaponSet::Second;
    }
}

/// The choices that the main group of a build has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::calc) enum MainGroupChoices {
    /// The main choices.
    Main,
    /// The choices of the Calcs tab. Upstream chooses the weapon sets of all groups with their main
    /// choices, and then calculates the Calcs tab with these sets (`CalcsTab.lua:509-516`).
    Calcs,
}

/// Environments of a build with each weapon set.
struct SetEnvs<'a> {
    doc: &'a BuildDocument,
    game: Poe2GameData<'a>,
    mode: CalcMode,
    choices: MainGroupChoices,
    envs: [OnceCell<Env<'static>>; 2],
}

impl<'a> SetEnvs<'a> {
    fn new(
        doc: &'a BuildDocument,
        game: Poe2GameData<'a>,
        mode: CalcMode,
        choices: MainGroupChoices,
    ) -> Self {
        Self {
            doc,
            game,
            mode,
            choices,
            envs: [OnceCell::new(), OnceCell::new()],
        }
    }

    /// The environments of a build whose skill groups changed to the groups of `doc`. `envs` are
    /// the environments of the build for each weapon set that it has, which count the gems of
    /// `doc` again.
    fn with_envs(
        doc: &'a BuildDocument,
        game: Poe2GameData<'a>,
        (mode, choices): (CalcMode, MainGroupChoices),
        envs: [Option<Env<'static>>; 2],
    ) -> Self {
        let envs = envs.map(|env| {
            let cell = OnceCell::new();
            if let Some(mut env) = env {
                apply_group_gems(&mut env, doc, game.data);
                cell.set(env).ok();
            }
            cell
        });
        Self {
            doc,
            game,
            mode,
            choices,
            envs,
        }
    }

    fn into_envs(self) -> [Option<Env<'static>>; 2] {
        self.envs.map(OnceCell::into_inner)
    }

    fn build(&self, set: WeaponSet) -> Env<'static> {
        let mut doc = Cow::Borrowed(self.doc);
        if WeaponSet::of_items(self.doc) != set {
            use_set(doc.to_mut(), set);
        }
        build_env(&doc, self.game, self.mode)
    }

    fn get(&self, set: WeaponSet) -> &Env<'static> {
        self.envs[set.index()].get_or_init(|| self.build(set))
    }

    fn take(&mut self, set: WeaponSet) -> Env<'static> {
        self.envs[set.index()]
            .take()
            .unwrap_or_else(|| self.build(set))
    }

    /// The group at `index` with the main choices, with which upstream chooses its weapon sets.
    fn main_choices<'g>(&self, index: usize, group: &'g SkillGroup) -> Cow<'g, SkillGroup> {
        if self.choices == MainGroupChoices::Calcs
            && skill::main_group_index(self.doc) == Some(index)
        {
            let mut group = group.clone();
            group.swap_calcs_choices();
            Cow::Owned(group)
        } else {
            Cow::Borrowed(group)
        }
    }

    /// Whether the weapons of `set` can use the main skill of `group`.
    fn can_use(&self, group: &SkillGroup, set: WeaponSet) -> bool {
        skill::group_main_skill(group, self.game.data).is_none_or(|main| {
            let env = self.get(set);
            !offence::weapon_disabled(main.skill, &self.setup(&main, env), env)
        })
    }

    fn setup(&self, main: &MainSkill<'_>, env: &Env<'_>) -> skill::SkillSetup {
        let game = self.game;
        skill::build(
            main,
            game.data,
            game.constants,
            0.0,
            env.gemling_quality(),
            &env.db,
        )
    }

    fn reserves_in_all_sets(&self, group: &SkillGroup) -> bool {
        let env = self.get(WeaponSet::of_items(self.doc));
        skill::group_active_skills(group, self.game.data).any(|main| {
            main.skill.skill_types.iter().any(|t| t == "HasReservation")
                && reserves_in_all_sets(&self.setup(&main, env))
        })
    }

    /// The weapon sets of the group `group` at `index`. When only one set can use its main skill,
    /// the group uses that set (`SkillsTab.lua:1458-1495`).
    fn status(&self, index: usize, group: &SkillGroup) -> GroupWeaponSets {
        let group = &*self.main_choices(index, group);
        let granted = granting_weapon_set(group);
        let fixed = if granted.is_some() {
            let is_default = group.source.as_deref() == Some(DEFAULT_ATTACK_SOURCE);
            Some(if is_default {
                FixedWeaponSets::DefaultAttack
            } else {
                FixedWeaponSets::Item
            })
        } else {
            (group.enabled && self.reserves_in_all_sets(group))
                .then_some(FixedWeaponSets::ReservesInAllSets)
        };
        let [set1_valid, set2_valid] = match (granted, fixed) {
            (Some(granted), _) => WeaponSet::ALL.map(|set| set == granted),
            (None, Some(_)) => [true, true],
            (None, None) => WeaponSet::ALL.map(|set| self.can_use(group, set)),
        };
        let sets = match fixed {
            Some(FixedWeaponSets::ReservesInAllSets) => SkillWeaponSets::Both,
            None if group.enabled && !(set1_valid && set2_valid) => {
                SkillWeaponSets::from_flags(set1_valid, set2_valid)
            }
            _ => stored_choice(group),
        };
        GroupWeaponSets {
            sets,
            set1_valid,
            set2_valid,
            fixed,
        }
    }
}

/// Whether the skill reserves Spirit also when its group uses the other weapon set.
pub(in crate::calc) fn reserves_in_all_sets(setup: &skill::SkillSetup) -> bool {
    setup
        .data
        .get("reservesInAllWeaponSets")
        .is_some_and(|value| *value != 0.0)
}

/// The weapon sets of the skill groups of the active skill set.
#[must_use]
pub fn skill_group_weapon_sets(
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
) -> Vec<GroupWeaponSets> {
    let known = skill::with_known_gems(doc, game.data);
    let doc = known.as_ref().unwrap_or(doc);
    let envs = SetEnvs::new(doc, game, CalcMode::Effective, MainGroupChoices::Main);
    let statuses = groups(doc).iter().enumerate();
    statuses
        .map(|(index, group)| envs.status(index, group))
        .collect()
}

/// Whether the Skills tab lists the skills of each group of the active skill set. A group lists
/// them when it uses the weapon set of the main group. A group of the other set lists them only
/// when the calculation builds the other set, which a bare default attack does not cause
/// (`CalcSetup.lua:2480-2484` and `:2535-2546`).
#[must_use]
pub fn skill_groups_listed(doc: &BuildDocument) -> Vec<bool> {
    let items = WeaponSet::of_items(doc);
    let groups = groups(doc);
    let main = skill::main_group_index(doc).and_then(|index| groups.get(index));
    let set = main.map_or(items, |group| selected(stored_choice(group), items));
    let uses_set = |group: &SkillGroup| selected(stored_choice(group), items) == set;
    let other_set = (groups.iter()).any(|group| affects_other_set(group) && !uses_set(group));
    groups
        .iter()
        .map(|group| other_set || uses_set(group))
        .collect()
}

/// Returns `doc` with one weapon set for each skill group and with the items of the set that the
/// main group uses, and the environment of that set.
pub(in crate::calc) fn resolve<'a>(
    doc: &'a BuildDocument,
    game: Poe2GameData<'a>,
    mode: CalcMode,
) -> (Cow<'a, BuildDocument>, Env<'static>) {
    resolve_with(doc, SetEnvs::new(doc, game, mode, MainGroupChoices::Main)).0
}

/// [`resolve`] for `doc`, whose main group has `choices`, with the skill groups that `grant`
/// gives with the environment of `doc`. `None` from `grant` keeps the groups. The groups change
/// only the gem counts of the environments, so the environments of `doc` stay.
pub(in crate::calc) fn resolve_granted<'a>(
    doc: &'a BuildDocument,
    game: Poe2GameData<'a>,
    (mode, choices): (CalcMode, MainGroupChoices),
    grant: impl FnOnce(&BuildDocument, &Env<'_>) -> Option<BuildDocument>,
) -> (Cow<'a, BuildDocument>, Env<'static>) {
    let envs = SetEnvs::new(doc, game, mode, choices);
    let ((resolved, mut env), envs) = resolve_with(doc, envs);
    let Some(granted) = grant(doc, &env) else {
        return (resolved, env);
    };
    let set = WeaponSet::of_items(&resolved);
    let mut built = envs.into_envs();
    if let Some(other) = env.other_set.take() {
        built[set.other().index()] = Some(*other);
    }
    built[set.index()] = Some(env);
    let envs = SetEnvs::with_envs(&granted, game, (mode, choices), built);
    let ((resolved, env), envs) = resolve_with(&granted, envs);
    let resolved = match resolved {
        Cow::Owned(resolved) => Some(resolved),
        Cow::Borrowed(_) => None,
    };
    drop(envs);
    (Cow::Owned(resolved.unwrap_or(granted)), env)
}

/// [`resolve`] with the environments `envs` of `doc`. Also returns the environments that the
/// result does not take.
fn resolve_with<'a>(
    doc: &'a BuildDocument,
    mut envs: SetEnvs<'a>,
) -> ((Cow<'a, BuildDocument>, Env<'static>), SetEnvs<'a>) {
    let items = WeaponSet::of_items(doc);
    let main_index = skill::main_group_index(doc);
    let main_set = |choices: &[SkillWeaponSets]| {
        main_index
            .and_then(|index| choices.get(index))
            .map_or(items, |choice| selected(*choice, items))
    };
    let stored: Vec<_> = groups(doc).iter().map(stored_choice).collect();
    let set = main_set(&stored);
    // The other set matters only when a group uses it, or when a group cannot use this one.
    let settled = groups(doc)
        .iter()
        .zip(&stored)
        .enumerate()
        .all(|(index, (group, choice))| {
            !affects_other_set(group)
                || selected(*choice, items) == set
                    && (granting_weapon_set(group).is_some()
                        || envs.can_use(&envs.main_choices(index, group), set))
        });
    if settled && set == items {
        let env = envs.take(set);
        return ((Cow::Borrowed(doc), env), envs);
    }
    let choices: Vec<_> = if settled {
        stored
    } else {
        groups(doc)
            .iter()
            .enumerate()
            .map(|(index, group)| envs.status(index, group).sets)
            .collect()
    };
    let set = main_set(&choices);
    let mut resolved = doc.clone();
    use_set(&mut resolved, set);
    if let Some(skills) = skill::active_skill_set_mut(&mut resolved) {
        for (group, choice) in skills.groups.iter_mut().zip(choices) {
            group.weapon_sets = selected(choice, items).choice();
        }
    }
    let mut env = envs.take(set);
    if other_set_affects(&resolved) {
        env.other_set = Some(Box::new(envs.take(set.other())));
    }
    ((Cow::Owned(resolved), env), envs)
}

/// Whether the passives of the requested set give a flag that item placement needs.
pub(in crate::calc) fn passives_have_flag_in_set(
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    second: bool,
    name: &str,
) -> bool {
    let set = if second {
        WeaponSet::Second
    } else {
        WeaponSet::First
    };
    let mut doc = Cow::Borrowed(doc);
    if WeaponSet::of_items(&doc) != set {
        use_set(doc.to_mut(), set);
    }
    super::passives_have_flag(&doc, game, name)
}

fn other_set_affects(doc: &BuildDocument) -> bool {
    groups(doc)
        .iter()
        .any(|group| affects_other_set(group) && !in_use(doc, group))
}

/// Returns the build `doc`, which [`resolve`] gives, with the skill at `skill_index` of the group
/// at `group_index` as its main skill, and the environment of the weapon set of that group.
pub(in crate::calc) fn with_main_skill(
    doc: &BuildDocument,
    (group_index, skill_index): (usize, usize),
    game: Poe2GameData<'_>,
    mode: CalcMode,
) -> (BuildDocument, Env<'static>) {
    let mut main = doc.clone();
    let items = WeaponSet::of_items(doc);
    let number = |index: usize| u32::try_from(index + 1).unwrap_or(1);
    main.meta.main_socket_group = number(group_index);
    if let Some(group) =
        skill::active_skill_set_mut(&mut main).and_then(|set| set.groups.get_mut(group_index))
    {
        group.main_active_skill = number(skill_index);
        let set = selected(stored_choice(group), items);
        use_set(&mut main, set);
    }
    let mut envs = SetEnvs::new(&main, game, mode, MainGroupChoices::Main);
    let set = WeaponSet::of_items(&main);
    let mut env = envs.take(set);
    if other_set_affects(&main) {
        env.other_set = Some(Box::new(envs.take(set.other())));
    }
    (main, env)
}

/// Calculates the skills of the weapon set that the main skill does not use.
#[derive(Clone, Copy)]
pub(in crate::calc) struct OtherWeaponSet<'a> {
    /// The build that [`resolve`] gives.
    pub(in crate::calc) doc: &'a BuildDocument,
    pub(in crate::calc) game: Poe2GameData<'a>,
    pub(in crate::calc) mode: CalcMode,
}

impl OtherWeaponSet<'_> {
    /// Calculates the build with a skill as its main skill, in the weapon set of that skill
    /// (`getSocketGroupOverride`).
    pub(in crate::calc) fn perform(
        &self,
        group_index: usize,
        skill_index: usize,
    ) -> Performed<'static> {
        let (doc, env) =
            with_main_skill(self.doc, (group_index, skill_index), self.game, self.mode);
        let Performed { doc, env, output } = perform(&doc, env, self.game, (None, false));
        Performed {
            doc: Cow::Owned(doc.into_owned()),
            env,
            output,
        }
    }
}
