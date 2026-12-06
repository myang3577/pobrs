// The types of the IPC contract, shared by the client and its mock.
/* oxlint-disable eslint/max-lines */

import type {
  BreakdownComponent,
  CalcsInspectView,
  CalcsSkillTarget,
  FullDpsSkillRow,
} from "./calcs";
import type { GemOption, RankSupportGemsInput, SupportRankingResult } from "./gems";
import type { PassiveTreeAnnotations } from "../tree-annotations";

/** Supported Path of Exile game variants. */
type Game = "poe1" | "poe2";

/** Static metadata for a game engine target. */
interface GameInfo {
  readonly game: Game;
  readonly target_tree_version: string;
  readonly upstream_repo: string;
}

/** Identifying metadata of an imported build. */
interface BuildSummary {
  readonly game: Game;
  readonly class_name: string | null;
  readonly ascend_class_name: string | null;
  readonly level: number;
  readonly target_version: string | null;
}

/** Snapshot of unified application state. */
interface AppStatus {
  readonly active_game: Game;
  readonly poe1: GameInfo;
  readonly poe2: GameInfo;
  readonly loaded_games: readonly Game[];
  readonly active_build: BuildSummary | null;
  /** The data directory that an earlier launch loaded successfully, if any. */
  readonly poe1_data_dir: string | null;
  readonly poe2_data_dir: string | null;
  /** Remembered data directories that did not load at startup. */
  readonly restore_errors: readonly RestoreError[];
}

/** A remembered data directory that failed to load at startup. */
interface RestoreError {
  readonly game: Game;
  readonly dir: string;
  readonly message: string;
}

/** Numeric stats. Non-finite values arrive as `null`, as JSON has no form for them. */
type StatMap = Readonly<Record<string, number | null>>;

/** The kind of a stat that is not finite. The IPC names it, as JSON has no form for it. */
type NonFiniteKind = "-inf" | "inf" | "nan";

/** Kind of numeric modifier in a stat breakdown, matching Rust `ModType`. */
type BreakdownModType = "BASE" | "FLAG" | "INC" | "LIST" | "MAX" | "MIN" | "MORE" | "OVERRIDE";

/** One evaluated modifier contributor or inherent base value in a stat breakdown. */
interface BreakdownEntry {
  readonly mod_name: string;
  readonly mod_type: BreakdownModType;
  readonly value: number;
  readonly source: string;
  readonly primary: boolean;
}

/** Modifier contributors and calculated totals for one output stat. */
interface StatBreakdown {
  readonly stat_key: string;
  readonly final_value: number;
  readonly base_total: number;
  readonly inc_total: number;
  readonly more_mult: number;
  readonly post_scaling_total: number;
  readonly override_value: number | null;
  readonly entries: readonly BreakdownEntry[];
  /** Inputs and intermediate values of a composite stat formula. */
  readonly components?: readonly BreakdownComponent[];
}

interface GemView {
  readonly name_spec: string;
  readonly level: number | null;
  readonly quality: number | null;
  readonly enabled: boolean;
  readonly count: number;
  /** Selected 1-based skill part of a multi-part skill. `null` selects the first part. */
  readonly skill_part: number | null;
  /** Number of parts of the granted skill. Zero without parts or without loaded game data. */
  readonly part_count: number;
  /** Active mine count (`skillMineCount`). `null` when unset. */
  readonly skill_mine_count: number | null;
  /** Active stage count for multi-stage skills (`skillStageCount`). `null` uses max stages. */
  readonly skill_stage_count: number | null;
  /** Whether the gem is a support gem. */
  readonly is_support: boolean;
}

interface SkillGroupView {
  readonly enabled: boolean;
  readonly include_in_full_dps: boolean;
  readonly slot: string | null;
  readonly label: string | null;
  /** Imbued support gem name. Only PoE 1 groups with a slot have one. */
  readonly imbued_support: string | null;
  /** Source of a generated group, for example `Item:10:Name`. Null for user groups. */
  readonly source: string | null;
  /** Socket-group skill count override (`groupCount`). `null` uses per-gem count. */
  readonly group_count: number | null;
  /** 1-based index of the main active skill in the group. */
  readonly main_active_skill: number;
  /** Ordered display names of enabled active skills in `main_active_skill` index order. */
  readonly active_skills: readonly string[];
  /** Index in `gems` of the gem that grants each entry of `active_skills`. */
  readonly active_skill_gems: readonly number[];
  /** Number of parts of each entry of `active_skills`. */
  readonly active_skill_part_counts?: readonly number[];
  readonly gems: readonly GemView[];
  /** Flat Spirit reserved (`PoE` 2 only; `null` for `PoE` 1 or unevaluated builds). */
  readonly spirit_reserved_flat: number | null;
  /** Percent Spirit reserved (`PoE` 2 only; `null` for `PoE` 1 or unevaluated builds). */
  readonly spirit_reserved_percent: number | null;
  /** Whether this group reserves Spirit (`PoE` 2 only; `null` for `PoE` 1 or unevaluated). */
  readonly spirit_reservation_active: boolean | null;
}

/** A base item that the item creator offers. `default_slot` is null for items without a slot. */
interface BaseItemOption {
  readonly name: string;
  readonly item_type: string;
  readonly sub_type: string | null;
  readonly req_level: number;
  readonly default_slot: string | null;
}

/** A unique item that the unique browser offers. `raw` is the item text, ready to equip. */
interface UniqueItemOption {
  readonly name: string;
  readonly base_name: string;
  readonly item_type: string;
  readonly default_slot: string | null;
  readonly raw: string;
}

/** Modifier lines that one `PoE` 2 rune or soul core grants in one item type slot. */
interface RuneSlotOption {
  readonly slot: string;
  readonly kind: string;
  readonly lines: readonly string[];
  readonly bonded: readonly string[];
}

/** A `PoE` 2 rune or soul core available for socketing. */
interface RuneOption {
  readonly name: string;
  readonly slots: readonly RuneSlotOption[];
}

/** A named item variant option with its 1-based saved selection ID. */
interface VariantOption {
  readonly id: number;
  readonly label: string;
}

/** Effective roll of an active item modifier with a numeric range. */
interface ItemRollableMod {
  readonly line_id: number;
  readonly text: string;
  readonly range: number;
  readonly uses_legacy_mod_range: boolean;
  readonly range_from_value: boolean;
}

/** Variant, mod roll, and `PoE` 2 rune socket metadata for one build item. */
interface ItemControlsMeta {
  readonly variant_options: readonly VariantOption[];
  readonly selected_variant: number | null;
  readonly uses_variant_groups: boolean;
  readonly has_alt_variants: boolean;
  readonly has_base_variants: boolean;
  readonly rollable_mods: readonly ItemRollableMod[];
  readonly rune_sockets: number;
  readonly runes: readonly (string | null)[];
  readonly compatible_runes: readonly string[];
}

interface ItemView {
  readonly id: number;
  readonly active: boolean;
  readonly raw: string;
  readonly slot: string;
  readonly title: string;
}

/** Any item in the build, equipped in an active slot or stored in the unequipped pool. */
interface BuildItemView {
  readonly id: number;
  readonly title: string;
  readonly raw: string;
  /** Equipped slot name in the active item set, or `null` when unequipped. */
  readonly equipped_slot: string | null;
  /** IDs of all item sets that reference this item in any slot. */
  readonly used_in_sets: readonly number[];
  /** Whether the item is a jewel that can be socketed into a passive tree socket. */
  readonly is_jewel: boolean;
  /** Variant, mod roll, and `PoE` 2 rune socket metadata for this item. */
  readonly controls: ItemControlsMeta;
}

type ConfigKind = "bool" | "number" | "text";

interface ConfigView {
  readonly name: string;
  readonly kind: ConfigKind;
  readonly value: string;
}

/** A custom modifier block of the active config set. */
interface CustomModBlockView {
  readonly title: string;
  readonly enabled: boolean;
  readonly text: string;
}

/** A config value sent to `set_config_input`. */
type ConfigValue =
  | { readonly type: "bool"; readonly value: boolean }
  | { readonly type: "number"; readonly value: number }
  | { readonly type: "text"; readonly value: string };

/** The active build as PoB XML and as a share code. */
interface ExportedBuild {
  readonly xml: string;
  readonly share_code: string;
}

/** Allocated passive and ascendancy point counts of the active spec. */
interface AllocationCounts {
  readonly points: number;
  readonly ascendancy: number;
  readonly total: number;
}

/** Which set collection a set-management operation targets. */
type SetKind = "config_set" | "item_set" | "skill_set" | "tree_spec";

/** One selectable tree spec, item set, skill set, or config set. */
interface NamedSetSummary {
  /** Set ID. For tree specs, the 1-based position. */
  readonly id: number;
  readonly title: string;
}

/** A jewel socket of the active tree spec and the jewel in it. */
interface TreeJewelSocketView {
  readonly node_id: number;
  readonly node_name: string;
  readonly item_id: number | null;
  readonly item_title: string | null;
}

/** A jewel item of the build. */
interface JewelItemView {
  readonly id: number;
  readonly title: string;
  readonly raw: string;
}

/** Everything the UI shows about the active build. */
interface BuildView {
  readonly game: Game;
  readonly class_name: string | null;
  readonly ascend_class_name: string | null;
  readonly level: number;
  readonly bandit: string | null;
  /** Major pantheon god ID. `null` or `"None"` when none is chosen. `PoE` 1 only. */
  readonly pantheon_major: string | null;
  /** Minor pantheon god ID. `null` or `"None"` when none is chosen. `PoE` 1 only. */
  readonly pantheon_minor: string | null;
  readonly main_socket_group: number;
  readonly evaluated: boolean;
  readonly warnings: readonly string[];
  readonly stats: StatMap;
  /** Stats that are `NaN` or infinite, with their kind. They are not in `stats`. */
  readonly non_finite_stats: Readonly<Record<string, NonFiniteKind>>;
  readonly flags: Readonly<Record<string, boolean>>;
  readonly strings: Readonly<Record<string, string>>;
  /** Calculated output stat keys that support modifier breakdowns for this game. */
  readonly supported_breakdown_stats: readonly string[];
  /** Contributions of the skills included in Full DPS. */
  readonly full_dps_skills: readonly FullDpsSkillRow[];
  readonly skills: readonly SkillGroupView[];
  readonly items: readonly ItemView[];
  /** All items in the build (equipped and unequipped), in build order. */
  readonly all_items: readonly BuildItemView[];
  readonly config: readonly ConfigView[];
  readonly custom_mod_blocks: readonly CustomModBlockView[];
  readonly notes: string;
  readonly allocated_nodes: readonly number[];
  readonly allocation_counts: AllocationCounts;
  readonly mastery_effects: Readonly<Record<string, number>>;
  /** Nodes allocated for weapon set 1 of the active tree spec. `PoE` 2 only. */
  readonly weapon_set1_nodes: readonly number[];
  /** Nodes allocated for weapon set 2 of the active tree spec. `PoE` 2 only. */
  readonly weapon_set2_nodes: readonly number[];
  /** Allocated jewel sockets of the active tree spec, sorted by node ID. */
  readonly jewel_sockets: readonly TreeJewelSocketView[];
  /** Jewel items of the build. */
  readonly jewel_items: readonly JewelItemView[];
  /** Positioned cluster jewel nodes and edges for `PoE` 1 builds (empty for `PoE` 2). */
  readonly cluster_graph: ClusterGraphView;
  readonly tree_annotations: PassiveTreeAnnotations;
  readonly tree_specs: readonly NamedSetSummary[];
  /** 1-based position of the active tree spec. */
  readonly active_spec: number;
  readonly item_sets: readonly NamedSetSummary[];
  readonly active_item_set: number;
  /** Whether the active item set uses the second (swap) weapon set. */
  readonly use_second_weapon_set: boolean;
  readonly skill_sets: readonly NamedSetSummary[];
  readonly active_skill_set: number;
  readonly config_sets: readonly NamedSetSummary[];
  readonly active_config_set: number;
  readonly active_build_name: string | null;
  readonly can_undo: boolean;
  readonly can_redo: boolean;
  readonly is_dirty: boolean;
  /** Passive tree version of the active spec. A change means the tree graph must reload. */
  readonly tree_version: string | null;
}

/** Result of `import_build`. */
interface BuildImportSummary {
  readonly game: Game;
  readonly class_name: string | null;
  readonly ascend_class_name: string | null;
  readonly level: number;
  readonly evaluated: boolean;
  readonly stats: StatMap;
  readonly warnings: readonly string[];
}

type TreeNodeKind = "normal" | "notable" | "keystone" | "mastery" | "socket" | "start";

/** A mastery effect offered by a mastery passive node. */
interface MasteryEffectView {
  readonly id: number;
  readonly stats: readonly string[];
}

interface TreeNodeView {
  readonly id: number;
  readonly name: string;
  readonly x: number;
  readonly y: number;
  readonly kind: TreeNodeKind;
  /** Whether the node belongs to an ascendancy. */
  readonly ascendancy: boolean;
  /** Name of the ascendancy of the node. Null for nodes of the main tree. */
  readonly ascendancy_name: string | null;
  readonly stats: readonly string[];
  readonly mastery_effects: readonly MasteryEffectView[];
}

/**
 * An edge that draws as an arc of the orbit circle around the group centre, as in upstream, and
 * not as a straight line. `from` is the lower node id of the edge.
 */
interface TreeArcView {
  readonly from: number;
  readonly to: number;
  readonly x: number;
  readonly y: number;
  readonly radius: number;
}

/** Passive tree allocation mode: `0` = main tree, `1` = weapon set 1, `2` = weapon set 2. */
// oxlint-disable-next-line eslint/no-magic-numbers
type AllocMode = 0 | 1 | 2;

/** Positioned cluster jewel subgraph nodes and straight edges for the active `PoE` 1 build. */
interface ClusterGraphView {
  readonly nodes: readonly TreeNodeView[];
  readonly edges: readonly (readonly [number, number])[];
}

/** Passive tree graph. Edges are `[from_id, to_id]` pairs. */
interface TreeGraphView {
  readonly version: string;
  readonly nodes: readonly TreeNodeView[];
  readonly edges: readonly (readonly [number, number])[];
  /** The edges that draw as orbit arcs. Absent when no edge does. */
  readonly arcs?: readonly TreeArcView[];
}

/** Stat delta for one headline stat when previewing a passive node toggle. */
interface StatDelta {
  readonly stat: string;
  readonly before: number;
  readonly after: number;
  readonly delta: number;
}

/** Non-mutating stat preview for toggling one passive node. */
interface NodeDiffPreview {
  readonly node_id: number;
  readonly allocated: boolean;
  readonly deltas: readonly StatDelta[];
  readonly removed_nodes: readonly number[];
}

/** Stat that the passive tree power heatmap compares. */
type PowerStat = "dps" | "combined_dps" | "full_dps" | "life" | "es" | "ehp";

/** Stat change of allocating one candidate node and the path to it. */
interface NodePowerEntry {
  readonly node_id: number;
  /** Finite change of the stat when the complete path is allocated. */
  readonly delta: number;
  /** Passive points that the path needs, including the candidate. */
  readonly points: number;
}

/** Power of every reachable notable and keystone. Nodes without a finite delta are absent. */
interface NodePowerResult {
  readonly stat: PowerStat;
  /** Finite stat of the build before any allocation, or `0` when it is missing. */
  readonly baseline_value: number;
  readonly entries: readonly NodePowerEntry[];
  readonly max_abs_delta: number;
}

/** Non-mutating stat preview for equipping an item into a slot. */
interface ItemDiffPreview {
  readonly slot: string;
  readonly deltas: readonly StatDelta[];
}

/** Parameters for `setBuildHeader`. */
interface SetBuildHeaderInput {
  readonly level: number;
  readonly className: string;
  readonly ascendancyName: string | null;
  readonly bandit: string | null;
}

/** Parameters for `setCharacterChoices`. Omitted fields stay unchanged; `"None"` or `""` clears. */
interface SetCharacterChoicesInput {
  readonly bandit?: string;
  readonly pantheonMajor?: string;
  readonly pantheonMinor?: string;
}

/** Parameters for `addGem`. */
interface AddGemInput {
  readonly groupIndex: number;
  readonly nameSpec: string;
  /** Gem id of the picked `GemOption`. An active and a support gem can share a name. */
  readonly gemId?: string;
  /** Skill id of the picked `GemOption`. Used when `gemId` is missing or unknown. */
  readonly skillId?: string;
  readonly level: number;
  readonly quality: number;
}

/** Parameters for `updateGem`. At least one editable field must be provided. */
interface UpdateGemInput {
  readonly groupIndex: number;
  readonly gemIndex: number;
  readonly level?: number;
  readonly quality?: number;
  readonly count?: number;
  readonly skillMineCount?: number | null;
  readonly skillStageCount?: number | null;
}

/** Parameters for `duplicateSet`. */
interface DuplicateSetInput {
  readonly kind: SetKind;
  readonly setId: number;
  readonly title: string | null;
  readonly activate: boolean;
}

/** Parameters for `updateSkillGroup`. At least one editable field must be provided. */
interface UpdateSkillGroupInput {
  readonly groupIndex: number;
  readonly label?: string | null;
  readonly slot?: string | null;
  readonly groupCount?: number | null;
  readonly mainActiveSkill?: number;
}

/** Request for a native OS directory or XML file picker dialog. */
interface PickRequest {
  readonly kind: "directory" | "open-xml" | "save-xml";
  readonly title: string;
}

/** Typed client for the Tauri commands. */
interface IpcClient {
  /** `true` for the in-memory demo backend, which does not run the Rust engine. */
  readonly isMock: boolean;
  getAppStatus: () => Promise<AppStatus>;
  switchGame: (game: Game) => Promise<AppStatus>;
  importBuild: (input: string) => Promise<BuildImportSummary>;
  loadGameData: (game: Game, dir: string) => Promise<AppStatus>;
  getBuildView: () => Promise<BuildView | undefined>;
  /**
   * Modifier breakdown for one calculated output stat, or `undefined` when unavailable. A
   * `target` calculates the stat with another main skill without changing the build.
   */
  getStatBreakdown: (stat: string, target?: CalcsSkillTarget) => Promise<StatBreakdown | undefined>;
  /** Calculates the build with the main skill of `target` without changing the build. */
  inspectCalcs: (target: CalcsSkillTarget) => Promise<CalcsInspectView>;
  getTreeViewportData: (game: Game) => Promise<TreeGraphView | undefined>;
  /** The visible base items of the game, sorted by type, required level, and name. */
  listBaseItems: (game: Game) => Promise<readonly BaseItemOption[]>;
  /** The unique items of the game, sorted by name. Empty when its data is not loaded. */
  listUniques: (game: Game) => Promise<readonly UniqueItemOption[]>;
  /** The `PoE` 2 runes and soul cores, sorted by name. Empty for `PoE` 1 or unloaded data. */
  listRunes: (game: Game) => Promise<readonly RuneOption[]>;
  /** The gems of the game, sorted by name. Empty when its data is not loaded. */
  listGems: (game: Game) => Promise<readonly GemOption[]>;
  /** The edit commands return the updated build view, calculated again. */
  togglePassiveNode: (nodeId: number, weaponSet: AllocMode) => Promise<BuildView>;
  previewNodeToggle: (nodeId: number, weaponSet: AllocMode) => Promise<NodeDiffPreview>;
  /** Allocates all nodes in the active spec. Allocated nodes stay. */
  allocatePassiveNodes: (nodeIds: readonly number[], weaponSet: AllocMode) => Promise<BuildView>;
  /** Sets or clears the active mastery effect of an allocated mastery node. */
  setMasteryEffect: (nodeId: number, effectId: number | null) => Promise<BuildView>;
  /** Sockets a jewel item into an allocated jewel socket, or empties the socket with `null`. */
  setTreeJewel: (nodeId: number, itemId: number | null) => Promise<BuildView>;
  /** The combined stat change of allocating all nodes. The last ID is the target. */
  previewNodesAllocation: (
    nodeIds: readonly number[],
    weaponSet: AllocMode,
  ) => Promise<NodeDiffPreview>;
  /** The stat change of allocating each reachable notable and keystone with its path. */
  computeNodePower: (stat: PowerStat, weaponSet: AllocMode) => Promise<NodePowerResult>;
  /** The stat change of adding each compatible support gem to a skill group. */
  rankSupportGems: (input: RankSupportGemsInput) => Promise<SupportRankingResult>;
  /** Replaces the active build with a clean level 1 build of the game. */
  newBuild: (game: Game) => Promise<BuildView>;
  setBuildHeader: (input: SetBuildHeaderInput) => Promise<BuildView>;
  /** Sets the `PoE` 1 bandit and pantheon gods in one undoable edit. */
  setCharacterChoices: (input: SetCharacterChoicesInput) => Promise<BuildView>;
  setMainSocketGroup: (mainSocketGroup: number) => Promise<BuildView>;
  /** Selects the active tree spec by its 1-based position. */
  setActiveSpec: (specIndex: number) => Promise<BuildView>;
  setActiveItemSet: (setId: number) => Promise<BuildView>;
  /** Selects the first or second weapon set of the active item set. */
  setWeaponSwap: (useSecondWeaponSet: boolean) => Promise<BuildView>;
  setActiveSkillSet: (setId: number) => Promise<BuildView>;
  setActiveConfigSet: (setId: number) => Promise<BuildView>;
  createSet: (kind: SetKind, title: string | null, activate: boolean) => Promise<BuildView>;
  duplicateSet: (input: DuplicateSetInput) => Promise<BuildView>;
  renameSet: (kind: SetKind, setId: number, title: string) => Promise<BuildView>;
  deleteSet: (kind: SetKind, setId: number) => Promise<BuildView>;
  equipCustomItem: (slot: string, rawText: string) => Promise<BuildView>;
  updateItemText: (slot: string, rawText: string) => Promise<BuildView>;
  unequipSlot: (slot: string) => Promise<BuildView>;
  /** Non-mutating headline stat diff preview for equipping `rawText` into `slot`. */
  previewEquipItem: (slot: string, rawText: string) => Promise<ItemDiffPreview>;
  /** Non-mutating headline stat diff preview for updating the equipped item in `slot` in place. */
  previewUpdateItemText: (slot: string, rawText: string) => Promise<ItemDiffPreview>;
  /** Adds an unequipped item or tree jewel to the build item pool. */
  addItem: (rawText: string) => Promise<BuildView>;
  /** Updates the raw text of any build item by ID in place. */
  updateItemById: (itemId: number, rawText: string) => Promise<BuildView>;
  /** Deletes a build item by ID, clearing any slot or jewel socket references. */
  deleteItem: (itemId: number) => Promise<BuildView>;
  /** Sockets a `PoE` 2 rune into `socketIndex` of `itemId`, or clears the socket with `null`. */
  setItemRune: (itemId: number, socketIndex: number, runeName: string | null) => Promise<BuildView>;
  /** Sets the primary variant selection (1-based ID) of `itemId`. */
  setItemVariant: (itemId: number, variant: number) => Promise<BuildView>;
  /** Sets the roll value in `[0, 1]` for active rollable modifier `lineId` of `itemId`. */
  setItemModRange: (itemId: number, lineId: number, value: number) => Promise<BuildView>;
  addSkillGroup: (label: string | null, slot: string | null) => Promise<BuildView>;
  removeSkillGroup: (groupIndex: number) => Promise<BuildView>;
  addGem: (input: AddGemInput) => Promise<BuildView>;
  removeGem: (groupIndex: number, gemIndex: number) => Promise<BuildView>;
  updateGem: (input: UpdateGemInput) => Promise<BuildView>;
  updateSkillGroup: (input: UpdateSkillGroupInput) => Promise<BuildView>;
  /** Selects the 1-based skill part of a multi-part skill gem. */
  setGemSkillPart: (groupIndex: number, gemIndex: number, skillPart: number) => Promise<BuildView>;
  setSkillGroupFullDps: (groupIndex: number, includeInFullDps: boolean) => Promise<BuildView>;
  /** Sets or clears (`null`) the imbued support of a slotted PoE 1 skill group. */
  setImbuedSupport: (groupIndex: number, imbuedSupport: string | null) => Promise<BuildView>;
  toggleSkillGroup: (groupIndex: number) => Promise<BuildView>;
  toggleGem: (groupIndex: number, gemIndex: number) => Promise<BuildView>;
  toggleFlask: (slot: string) => Promise<BuildView>;
  setConfigInput: (name: string, value: ConfigValue) => Promise<BuildView>;
  removeConfigInput: (name: string) => Promise<BuildView>;
  setCustomModBlocks: (blocks: readonly CustomModBlockView[]) => Promise<BuildView>;
  updateNotes: (notes: string) => Promise<BuildView>;
  exportBuild: () => Promise<ExportedBuild>;
  /** Restores the build from before the last edit. */
  undoBuild: () => Promise<BuildView>;
  /** Applies the last undone edit again. */
  redoBuild: () => Promise<BuildView>;
  /** Names of the saved builds in alphabetical order. */
  listSavedBuilds: () => Promise<readonly string[]>;
  /** Saves the active build under the name. Returns the names of all saved builds. */
  saveBuild: (name: string) => Promise<readonly string[]>;
  /** Makes a saved build the active build. It clears the undo history. */
  loadSavedBuild: (name: string) => Promise<BuildView>;
  /** Evaluates a saved build for comparison without modifying the active build or history. */
  evaluateSavedBuild: (name: string) => Promise<BuildView>;
  /** Deletes a saved build. Returns the names of the remaining saved builds. */
  deleteSavedBuild: (name: string) => Promise<readonly string[]>;
  /** Opens a native OS picker dialog. Returns `undefined` when the user cancels. */
  pickPath: (request: PickRequest) => Promise<string | undefined>;
  /** Imports a build from an XML or share-code file on disk. */
  importBuildFile: (path: string) => Promise<BuildImportSummary>;
  /** Writes the active build XML to a file on disk without marking it as a saved build. */
  exportBuildFile: (path: string) => Promise<void>;
}

export type {
  AddGemInput,
  AllocMode,
  AllocationCounts,
  AppStatus,
  BaseItemOption,
  BreakdownEntry,
  BreakdownModType,
  BuildImportSummary,
  BuildItemView,
  BuildSummary,
  BuildView,
  ClusterGraphView,
  ConfigKind,
  ConfigValue,
  ConfigView,
  CustomModBlockView,
  DuplicateSetInput,
  ExportedBuild,
  Game,
  GameInfo,
  GemView,
  IpcClient,
  ItemControlsMeta,
  ItemDiffPreview,
  ItemRollableMod,
  ItemView,
  JewelItemView,
  MasteryEffectView,
  NamedSetSummary,
  NodeDiffPreview,
  NodePowerEntry,
  NodePowerResult,
  NonFiniteKind,
  PickRequest,
  PowerStat,
  SetBuildHeaderInput,
  RestoreError,
  RuneOption,
  RuneSlotOption,
  SetCharacterChoicesInput,
  SetKind,
  SkillGroupView,
  StatBreakdown,
  StatDelta,
  StatMap,
  TreeArcView,
  TreeGraphView,
  TreeJewelSocketView,
  TreeNodeKind,
  TreeNodeView,
  UniqueItemOption,
  UpdateGemInput,
  UpdateSkillGroupInput,
  VariantOption,
};
export type {
  BreakdownComponent,
  BreakdownUnit,
  CalcsInspectView,
  CalcsSkillTarget,
  FullDpsSkillRow,
} from "./calcs";
export type {
  GemColor,
  GemOption,
  RankSupportGemsInput,
  SupportRankEntry,
  SupportRankStat,
  SupportRankingResult,
} from "./gems";
