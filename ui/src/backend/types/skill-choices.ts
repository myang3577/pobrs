// Choices of the main skill and the monster libraries of the Rust commands.

/** Where the minions come from that a skill can summon. */
type MinionSource = "beasts" | "item_sets" | "skill" | "spectres";

/** A minion or an item set that the user can select. */
interface MinionOption {
  readonly id: string;
  readonly name: string;
}

/** The choices of the minion of a skill. */
interface MinionChoices {
  readonly source: MinionSource;
  readonly options: readonly MinionOption[];
  /** `null` when there are no options. */
  readonly selected: string | null;
  /** Names of the skills of the minion. */
  readonly skills: readonly string[];
  /** Selected 1-based skill. */
  readonly skill: number;
  /** Labels of the stat sets of the skill. Empty without a choice. */
  readonly stat_sets: readonly string[];
  /** Selected 1-based stat set. */
  readonly stat_set: number;
}

/** The choices of a skill and their current values. */
interface SkillChoices {
  /** Names of the parts. Empty without a choice. */
  readonly parts: readonly string[];
  /** Selected 1-based part. */
  readonly part: number;
  /** `null` for a skill without stages. */
  readonly stages: number | null;
  /** Number of active mines, where 0 is not set. `null` for a skill without mines. */
  readonly mines: number | null;
  /** Labels of the stat sets (PoE 2). Empty without a choice. */
  readonly stat_sets: readonly string[];
  /** Selected 1-based stat set. */
  readonly stat_set: number;
  /** `null` for a skill without minions. */
  readonly minion: MinionChoices | null;
}

/** Choices to change. An absent field keeps its value, and `null` removes it. */
interface SkillChoicesUpdate {
  readonly skill_part?: number;
  readonly stages?: number | null;
  readonly mines?: number | null;
  readonly stat_set?: number;
  readonly minion?: string;
  readonly minion_item_set?: number;
  readonly minion_skill?: number;
  readonly minion_stat_set?: number;
}

/** The monsters that a build raises as spectres or tames as companions (PoE 2). */
type MonsterLibrary = "beasts" | "spectres";

type MonsterCategory = "Beast" | "Construct" | "Demon" | "Eldritch" | "Humanoid" | "Undead";

/** Base monster stats for one gem level in the Monster Library stats panel. */
interface MonsterLevelBase {
  readonly life: number;
  readonly armour: number;
  readonly evasion: number;
}

/** A monster that a library offers. */
interface MonsterOption {
  readonly id: string;
  readonly name: string;
  readonly category: MonsterCategory;
  readonly spawn_locations: readonly string[];
  readonly skill_names: readonly string[];
  readonly recommended: boolean;
  /** Whether players trade the corpse (PoE 1). */
  readonly itemised_corpse: boolean;
  readonly life: number;
  readonly energy_shield: number | null;
  readonly armour: number | null;
  readonly evasion: number | null;
  readonly damage: number;
  readonly attack_time: number;
  readonly base_movement_speed: number | null;
  readonly block_chance: number;
  readonly spell_block_chance: number;
  readonly fire_resist: number;
  readonly cold_resist: number;
  readonly lightning_resist: number;
  readonly chaos_resist: number;
  /** Reserved Spirit (PoE 2): flat for a spectre, in percent for a companion. */
  readonly reservation: number | null;
  readonly spectre_reservation: number | null;
  readonly companion_reservation: number | null;
}

/** Monsters offered by a library and the per-gem-level base tables for the stats panel. */
interface MonsterLibraryCatalog {
  readonly monsters: readonly MonsterOption[];
  readonly level_tables: readonly MonsterLevelBase[];
  readonly es_ratio: number;
}

export type {
  MinionChoices,
  MinionSource,
  MonsterCategory,
  MonsterLevelBase,
  MonsterLibrary,
  MonsterLibraryCatalog,
  MonsterOption,
  SkillChoices,
  SkillChoicesUpdate,
};
