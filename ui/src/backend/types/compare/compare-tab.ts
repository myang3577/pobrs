// The compared builds, the edits, the power report, and the commands of the Compare tab.

import type { AllocMode, BuildView } from "../index";
import type { BuildDiff, ItemDiffPreview, LoadoutSelection } from "./index";
import type { CalcsInspectView, CalcsSkillTarget } from "../calcs";
import type { ConfigValue } from "../config";
import type { GroupGemStates } from "../skills/group-states";
import type { SkillChoicesUpdate } from "../skill-choices";

/** The compared builds of the Compare tab and the calculated view of the shown one. */
interface CompareView<Build> {
  /** Names in the order of the "Compare with" list. */
  readonly labels: readonly string[];
  /** 0-based position of the shown build. `null` when there is no compared build. */
  readonly active: number | null;
  /** The shown build. `null` when there is no compared build. */
  readonly build: Build | null;
  /** What the shown build changes relative to the active build, without stats. */
  readonly diff: BuildDiff | null;
}

/** Where an item of a compared build is: an equipment slot or a tree jewel socket. */
type ComparedItemPlace = { readonly slot: string } | { readonly socket: number };

/** Changes that the compare power report tests, one check box each. */
interface ComparePowerCategories {
  readonly tree: boolean;
  readonly items: boolean;
  readonly skill_gems: boolean;
  readonly support_gems: boolean;
  readonly config: boolean;
}

type ComparePowerCategory = "config" | "item" | "skill_gem" | "support_gem" | "tree";

/** A change from the compared build and its effect on the active build. */
interface ComparePowerRow {
  readonly category: ComparePowerCategory;
  /** Name as upstream shows it. An item has its slot after the name. */
  readonly name: string;
  /** Change of the stat when the active build takes the change. */
  readonly impact: number;
  /** `impact` as a percentage of the stat of the active build. */
  readonly percent: number;
  /** Points to reach a passive node. */
  readonly points: number | null;
  readonly per_point: number | null;
  readonly node_id: number | null;
  /** Item ID in the compared build of an item row. */
  readonly item_id: number | null;
  /** Rarity of an item, for example `UNIQUE`. */
  readonly rarity: string | null;
}

/** The compare power report of one stat. */
interface ComparePowerReport {
  /** Output name of the stat, as `data.powerStatList` has it. */
  readonly stat: string;
  readonly rows: readonly ComparePowerRow[];
}

/** The compared builds with the shown build as a build view. */
type ComparedBuilds = CompareView<BuildView>;

/** An edit of a compared build. The same edits of the active build have their own commands. */
type ComparedEdit =
  | {
      readonly kind: "calcs_skill";
      readonly group_index: number;
      readonly active_skill: number | null;
      readonly choices: SkillChoicesUpdate;
    }
  | {
      readonly kind: "character_choices";
      /** `null` keeps the choice. */
      readonly bandit: string | null;
      readonly pantheon_major: string | null;
      readonly pantheon_minor: string | null;
    }
  | { readonly kind: "config"; readonly name: string; readonly value: ConfigValue }
  | {
      readonly kind: "convert_tree_spec";
      readonly version: string;
      readonly keep_original: boolean;
    }
  | {
      readonly kind: "main_active_skill";
      readonly group_index: number;
      readonly active_skill: number;
    }
  | { readonly kind: "main_skill"; readonly choices: SkillChoicesUpdate }
  | { readonly kind: "main_socket_group"; readonly group: number }
  | { readonly kind: "remove_config"; readonly name: string }
  | { readonly kind: "sets"; readonly selection: LoadoutSelection }
  | { readonly kind: "toggle_node"; readonly node_id: number; readonly weapon_set: AllocMode }
  | {
      readonly kind: "allocate_nodes";
      readonly node_ids: readonly number[];
      readonly weapon_set: AllocMode;
    }
  | {
      readonly kind: "set_mastery_effect";
      readonly node_id: number;
      readonly effect_id: number | null;
    };

/** The commands of the Compare tab of upstream `CompareTab.lua`. */
interface CompareCommands {
  readonly getCompareView: () => Promise<ComparedBuilds>;
  /** Adds build XML or a build code, named `label`, and shows it. */
  readonly addComparedBuild: (input: string, label: string) => Promise<ComparedBuilds>;
  /** Adds the saved build `name` and shows it. */
  readonly addComparedSavedBuild: (name: string) => Promise<ComparedBuilds>;
  readonly removeComparedBuild: (index: number) => Promise<ComparedBuilds>;
  readonly selectComparedBuild: (index: number) => Promise<ComparedBuilds>;
  readonly editComparedBuild: (index: number, edit: ComparedEdit) => Promise<ComparedBuilds>;
  /** Calculates a compared build with the main skill of `target`. */
  readonly inspectComparedCalcs: (
    index: number,
    target: CalcsSkillTarget,
    cell?: string,
  ) => Promise<CalcsInspectView>;
  /**
   * The IDs of the first cells of the Calcs rows that show the same value for the active build
   * with `primary` and the compared build with `compared`, but whose modifiers or stat breakdowns
   * differ.
   */
  readonly compareCalcsDifferences: (
    index: number,
    primary: CalcsSkillTarget,
    compared: CalcsSkillTarget,
  ) => Promise<readonly string[]>;
  /**
   * The stat changes of the active build when it equips the item at `place` of a compared build.
   * A jewel changes the items only.
   */
  readonly previewComparedItem: (
    index: number,
    place: ComparedItemPlace,
  ) => Promise<ItemDiffPreview>;
  /** The gem states and skill effects of a skill group of a compared build. */
  readonly comparedGroupGemStates: (index: number, groupIndex: number) => Promise<GroupGemStates>;
  /** Copies the active tree spec of a compared build to the active build. */
  readonly copyComparedSpec: (index: number, activate: boolean) => Promise<BuildView>;
  /** Copies an item of a compared build to the active build. `equip` also equips it. */
  readonly copyComparedItem: (
    index: number,
    place: ComparedItemPlace,
    equip: boolean,
  ) => Promise<BuildView>;
  /** Copies the config inputs of a compared build to the active build. */
  readonly copyComparedConfig: (index: number) => Promise<BuildView>;
  readonly comparePowerReport: (
    index: number,
    stat: string,
    categories: ComparePowerCategories,
  ) => Promise<ComparePowerReport>;
}

export type {
  CompareCommands,
  ComparedBuilds,
  ComparedEdit,
  ComparedItemPlace,
  ComparePowerCategories,
  ComparePowerCategory,
  ComparePowerReport,
  ComparePowerRow,
};
