//! The weapon set of each skill group, which decides the weapons, passives, and modifiers of its
//! skills (`SkillsTab.lua:1379-1540`, `CalcSetup.lua:2532-2562`).

use std::borrow::Cow;
use std::cell::OnceCell;

use pob_core::CalcMode;
use pob_core::build_xml::{BuildDocument, SkillGroup, SkillWeaponSets};
use pob_data_gen::constants::CharacterClass;
use pob_data_gen::tree::TreeClass;

use super::{Env, active_item_set, apply_group_gems, build_env_for_set, resolve_character};
use crate::calc::items::weapon_slot_set;
use crate::calc::skill::{self, MainSkill};
use crate::calc::{CalcError, Performed, Poe2GameData, offense, perform};

/// Source of the group of a weapon's default attack.
pub(in crate::calc) const DEFAULT_ATTACK_SOURCE: &str = "Default Attack";

/// One of the three weapon sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::calc) enum WeaponSet {
    First,
    Second,
    Third,
}

impl WeaponSet {
    const ALL: [Self; 3] = [Self::First, Self::Second, Self::Third];

    const fn from_number(number: u32) -> Self {
        match number {
            2 => Self::Second,
            3 => Self::Third,
            _ => Self::First,
        }
    }

    /// The set that the active item set of `doc` uses.
    fn of_items(doc: &BuildDocument) -> Self {
        Self::from_number(active_item_set(doc).map_or(1, |set| set.weapon_set))
    }

    pub(in crate::calc) const fn number(self) -> u32 {
        match self {
            Self::First => 1,
            Self::Second => 2,
            Self::Third => 3,
        }
    }

    pub(in crate::calc) const fn index(self) -> usize {
        match self {
            Self::First => 0,
            Self::Second => 1,
            Self::Third => 2,
        }
    }

    const fn choice(self) -> SkillWeaponSets {
        SkillWeaponSets::only(self.number())
    }
}

/// Reason that the user cannot choose the weapon sets of a skill group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixedWeaponSets {
    /// An item in a weapon slot grants the skill.
    Item,
    /// The skill is the default attack of a weapon.
    DefaultAttack,
    /// The skill reserves Spirit in all sets.
    ReservesInAllSets,
}

/// The weapon sets of a skill group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupWeaponSets {
    /// The sets that the group uses.
    pub sets: SkillWeaponSets,
    /// Number of available weapon sets (`2`, or `3` with `AdditionalWeaponSet` or set 3 active).
    pub count: u32,
    /// Whether the main skill of the group can use the weapons of each set (`[set1, set2, set3]`).
    pub valid: [bool; 3],
    /// Reason that the user cannot choose the sets.
    pub fixed: Option<FixedWeaponSets>,
}

/// The set of the weapon that grants the skill of `group`.
fn granting_weapon_set(group: &SkillGroup) -> Option<WeaponSet> {
    let source = group.source.as_deref()?;
    if !source.starts_with("Item:") && source != DEFAULT_ATTACK_SOURCE {
        return None;
    }
    weapon_slot_set(group.slot.as_deref()?).map(WeaponSet::from_number)
}

/// The sets that `group` uses, without the automatic choice.
fn stored_choice(group: &SkillGroup) -> SkillWeaponSets {
    granting_weapon_set(group).map_or(group.weapon_sets, WeaponSet::choice)
}

/// The set that a choice selects. `items` is the set that the items use.
const fn selected(choice: SkillWeaponSets, items: WeaponSet) -> WeaponSet {
    WeaponSet::from_number(choice.active_set(items.number()))
}

/// The weapon set that `group` uses with `doc`.
pub(in crate::calc) fn group_set(doc: &BuildDocument, group: &SkillGroup) -> WeaponSet {
    selected(stored_choice(group), WeaponSet::of_items(doc))
}

/// Whether the skills of `group` use `active_set`.
pub(in crate::calc) fn in_use(doc: &BuildDocument, group: &SkillGroup, active_set: u32) -> bool {
    group_set(doc, group).number() == active_set
}

/// Disables the sets in `1..=count` that a group cannot use. Valid sets keep their state, unless
/// that would leave none enabled (`SkillsTab:ApplySocketGroupWeaponSetValidity`).
fn apply_validity(stored: SkillWeaponSets, valid: [bool; 3], count: u32) -> SkillWeaponSets {
    let limit = usize::try_from(count).unwrap_or(2).min(3);
    let current = stored.as_array();
    let any_valid = valid[..limit].iter().any(|&ok| ok);
    let any_valid_enabled = (0..limit).any(|index| valid[index] && current[index]);
    let mut next = current;
    for index in 0..limit {
        next[index] = !any_valid || (valid[index] && (current[index] || !any_valid_enabled));
    }
    SkillWeaponSets::from_flags(next[0], next[1], next[2])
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
    character: (&'a TreeClass, &'a CharacterClass),
    mode: CalcMode,
    choices: MainGroupChoices,
    exclude_granted_node: Option<u32>,
    envs: [OnceCell<Env<'static>>; 3],
}

impl<'a> SetEnvs<'a> {
    fn new(
        doc: &'a BuildDocument,
        game: Poe2GameData<'a>,
        character: (&'a TreeClass, &'a CharacterClass),
        mode: CalcMode,
        choices: MainGroupChoices,
        exclude_granted_node: Option<u32>,
    ) -> Self {
        Self {
            doc,
            game,
            character,
            mode,
            choices,
            exclude_granted_node,
            envs: [OnceCell::new(), OnceCell::new(), OnceCell::new()],
        }
    }

    /// The environments of a build whose skill groups changed to the groups of `doc`. `envs` are
    /// the environments of the build for each weapon set that it has, which count the gems of
    /// `doc` again.
    fn with_envs(
        doc: &'a BuildDocument,
        game: Poe2GameData<'a>,
        character: (&'a TreeClass, &'a CharacterClass),
        (mode, choices, exclude_granted_node): (CalcMode, MainGroupChoices, Option<u32>),
        envs: [Option<Env<'static>>; 3],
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
            character,
            mode,
            choices,
            exclude_granted_node,
            envs,
        }
    }

    fn into_envs(self) -> [Option<Env<'static>>; 3] {
        self.envs.map(OnceCell::into_inner)
    }

    /// Number of weapon sets available to the build (`ItemsTab:GetWeaponSetCount`).
    fn available_count(&self) -> u32 {
        let items = WeaponSet::of_items(self.doc);
        let base = self.game.constants.character.base_number_of_weapon_sets;
        if items == WeaponSet::Third {
            items.number()
        } else {
            (base + u32::from(self.get(items).has_flag("AdditionalWeaponSet")))
                .min(WeaponSet::Third.number())
        }
    }

    fn build(&self, set: WeaponSet) -> Env<'static> {
        build_env_for_set(
            self.doc,
            self.game,
            self.character,
            self.mode,
            set.number(),
            self.exclude_granted_node,
        )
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
            offense::weapon_disable_reason(main.skill, &self.setup(&main, env), env).is_none()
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

    /// The weapon sets of the group `group` at `index`. Sets that cannot use its main skill are
    /// disabled (`SkillsTab:ApplySocketGroupWeaponSetValidity`).
    fn status(&self, index: usize, group: &SkillGroup) -> GroupWeaponSets {
        let count = self.available_count();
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
        let valid = match (granted, fixed) {
            (Some(granted), _) => WeaponSet::ALL.map(|set| set == granted),
            (None, Some(_)) => [true, true, true],
            (None, None) => {
                WeaponSet::ALL.map(|set| set.number() > count || self.can_use(group, set))
            }
        };
        let sets = match fixed {
            Some(FixedWeaponSets::ReservesInAllSets) => SkillWeaponSets::ALL,
            None if group.enabled => apply_validity(stored_choice(group), valid, count),
            _ => stored_choice(group),
        };
        GroupWeaponSets {
            sets,
            count,
            valid,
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
///
/// # Errors
///
/// Returns an error when `doc` is not a `PoE` 2 build or its class cannot be found in the passive
/// tree and character table.
pub fn skill_group_weapon_sets(
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
) -> Result<Vec<GroupWeaponSets>, CalcError> {
    let character = resolve_character(doc, game.tree, game.constants)?;
    let known = skill::with_known_gems(doc, game.data);
    let doc = known.as_ref().unwrap_or(doc);
    let envs = SetEnvs::new(
        doc,
        game,
        character,
        CalcMode::Effective,
        MainGroupChoices::Main,
        None,
    );
    let statuses = groups(doc).iter().enumerate();
    Ok(statuses
        .map(|(index, group)| envs.status(index, group))
        .collect())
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
    let main_set = main.map_or(items, |group| selected(stored_choice(group), items));
    let mut active_sets = [false; 3];
    active_sets[main_set.index()] = true;
    for group in groups {
        if affects_other_set(group) {
            let group_set = selected(stored_choice(group), items);
            active_sets[group_set.index()] = true;
        }
    }
    groups
        .iter()
        .map(|group| active_sets[selected(stored_choice(group), items).index()])
        .collect()
}

/// Returns `doc` with one weapon set for each skill group and with the items of the set that the
/// main group uses, and the environment of that set.
pub(in crate::calc) fn resolve<'a>(
    doc: &'a BuildDocument,
    game: Poe2GameData<'a>,
    character: (&'a TreeClass, &'a CharacterClass),
    mode: CalcMode,
) -> (Cow<'a, BuildDocument>, Env<'static>) {
    resolve_with(
        doc,
        SetEnvs::new(doc, game, character, mode, MainGroupChoices::Main, None),
    )
    .0
}

/// [`resolve`] for `doc`, whose main group has `choices`, with the skill groups that `grant`
/// gives with the environment of `doc`. `None` from `grant` keeps the groups. The groups change
/// only the gem counts of the environments, so the environments of `doc` stay.
pub(in crate::calc) fn resolve_granted<'a>(
    doc: &'a BuildDocument,
    game: Poe2GameData<'a>,
    character: (&'a TreeClass, &'a CharacterClass),
    (mode, choices, exclude_granted_node): (CalcMode, MainGroupChoices, Option<u32>),
    grant: impl FnOnce(&BuildDocument, &Env<'_>) -> Option<BuildDocument>,
) -> (Cow<'a, BuildDocument>, Env<'static>) {
    let envs = SetEnvs::new(doc, game, character, mode, choices, exclude_granted_node);
    let ((resolved, mut env), envs) = resolve_with(doc, envs);
    let Some(granted) = grant(doc, &env) else {
        return (resolved, env);
    };
    let set = WeaponSet::from_number(env.weapon_set);
    let mut built = envs.into_envs();
    for other in WeaponSet::ALL {
        if let Some(other_env) = env.other_sets[other.index()].take() {
            built[other.index()] = Some(*other_env);
        }
    }
    built[set.index()] = Some(env);
    let envs = SetEnvs::with_envs(
        &granted,
        game,
        character,
        (mode, choices, exclude_granted_node),
        built,
    );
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
    let count = envs.available_count();
    // The other set matters only when a group uses it, or when a group cannot use this one.
    let settled = set.number() <= count
        && groups(doc)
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
    if let Some(skills) = skill::active_skill_set_mut(&mut resolved) {
        for (group, choice) in skills.groups.iter_mut().zip(choices) {
            group.weapon_sets = selected(choice, items).choice();
        }
    }
    let mut env = envs.take(set);
    for other in WeaponSet::ALL {
        if other != set && other.number() <= count && set_affects(&resolved, other) {
            env.other_sets[other.index()] = Some(Box::new(envs.take(other)));
        }
    }
    ((Cow::Owned(resolved), env), envs)
}

/// Whether the passives of the requested set (`1`, `2`, or `3`) give a flag that item placement
/// needs.
pub(in crate::calc) fn passives_have_flag_in_set(
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    weapon_set: u32,
    name: &str,
) -> bool {
    let set = WeaponSet::from_number(weapon_set);
    super::passives_have_flag_for_set(doc, game, set.number(), name)
}

fn set_affects(doc: &BuildDocument, target: WeaponSet) -> bool {
    groups(doc)
        .iter()
        .any(|group| affects_other_set(group) && group_set(doc, group) == target)
}

/// Returns the build `doc`, which [`resolve`] gives, with the skill at `skill_index` of the group
/// at `group_index` as its main skill, and the environment of the weapon set of that group.
pub(in crate::calc) fn with_main_skill(
    doc: &BuildDocument,
    (group_index, skill_index): (usize, usize),
    game: Poe2GameData<'_>,
    character: (&TreeClass, &CharacterClass),
    mode: CalcMode,
    exclude_granted_node: Option<u32>,
) -> (BuildDocument, Env<'static>) {
    let mut main = doc.clone();
    let items = WeaponSet::of_items(doc);
    let number = |index: usize| u32::try_from(index + 1).unwrap_or(1);
    main.meta.main_socket_group = number(group_index);
    let mut set = items;
    if let Some(group) =
        skill::active_skill_set_mut(&mut main).and_then(|set| set.groups.get_mut(group_index))
    {
        group.main_active_skill = number(skill_index);
        set = selected(stored_choice(group), items);
    }
    let mut envs = SetEnvs::new(
        &main,
        game,
        character,
        mode,
        MainGroupChoices::Main,
        exclude_granted_node,
    );
    let count = envs.available_count();
    let mut env = envs.take(set);
    for other in WeaponSet::ALL {
        if other != set && other.number() <= count && set_affects(&main, other) {
            env.other_sets[other.index()] = Some(Box::new(envs.take(other)));
        }
    }
    (main, env)
}

/// Calculates the skills of the weapon set that the main skill does not use.
#[derive(Clone, Copy)]
pub(in crate::calc) struct OtherWeaponSet<'a> {
    /// The build that [`resolve`] gives.
    pub(in crate::calc) doc: &'a BuildDocument,
    pub(in crate::calc) game: Poe2GameData<'a>,
    pub(in crate::calc) character: (&'a TreeClass, &'a CharacterClass),
    pub(in crate::calc) mode: CalcMode,
    pub(in crate::calc) exclude_granted_node: Option<u32>,
}

impl OtherWeaponSet<'_> {
    /// Calculates the build with a skill as its main skill, in the weapon set of that skill
    /// (`getSocketGroupOverride`).
    pub(in crate::calc) fn perform(
        &self,
        group_index: usize,
        skill_index: usize,
    ) -> Performed<'static> {
        let (doc, env) = with_main_skill(
            self.doc,
            (group_index, skill_index),
            self.game,
            self.character,
            self.mode,
            self.exclude_granted_node,
        );
        let Performed { doc, env, output } = perform(&doc, env, self.game, (None, false));
        Performed {
            doc: Cow::Owned(doc.into_owned()),
            env,
            output,
        }
    }
}
