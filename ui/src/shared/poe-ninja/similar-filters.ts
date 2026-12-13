import type { BuildView, Game, GemView, TreeGraphView } from "../../backend/types";
import { clampOneBased, mainSkillGroup } from "../skill-choices/main-skill";
import { poeNinjaSupportName, uniqueItemName } from "./ninja-names";
import type { PoeNinjaSearch } from "./builds-url";

/** Filters of a poe.ninja builds search that match a build. */
interface SimilarBuildFilters {
  /** The ascendancy, else the class. Empty when the build has neither. */
  readonly classes: readonly string[];
  /** The main active skill of the main socket group. `undefined` when the build has none. */
  readonly mainSkill: string | undefined;
  /** The other active skill gems of the enabled groups. */
  readonly skills: readonly string[];
  /** The support gems of the enabled groups, as poe.ninja names them. */
  readonly supports: readonly string[];
  /** The allocated keystones of the active tree spec. */
  readonly keystones: readonly string[];
  /** The equipped unique items and the socketed unique jewels. */
  readonly uniques: readonly string[];
}

// The XML of a build without an ascendancy has `ascendClassName="None"`.
const NO_ASCENDANCY = "None";

// `main_socket_group` and `main_active_skill` are 1-based.
const ONE_BASED = 1;

// Synthetic explosion group that PoB generates for on-kill explosions (`EnemyExplode`).
const EXPLODE_SOURCE = "Explode";

/** `names` without repeats, in first-seen order. */
function unique(names: readonly string[]): readonly string[] {
  return [...new Set(names)];
}

function classFilter(build: BuildView): readonly string[] {
  const ascendancy = build.ascend_class_name;
  if (ascendancy !== null && ascendancy !== NO_ASCENDANCY) {
    return [ascendancy];
  }
  if (build.class_name === null) {
    return [];
  }
  return [build.class_name];
}

/** Trimmed gem name, or `undefined` when blank. */
function gemName(gem: GemView | undefined): string | undefined {
  const name = gem?.name_spec.trim();
  if (name === undefined || name === "") {
    return undefined;
  }
  return name;
}

function mainSkillName(build: BuildView): string | undefined {
  const main = mainSkillGroup(build);
  if (main === undefined || main.group.source === EXPLODE_SOURCE) {
    return undefined;
  }
  const active = clampOneBased(main.group.main_active_skill, main.group.active_skill_gems.length);
  if (active === undefined) {
    return undefined;
  }
  const gemIndex = main.group.active_skill_gems[active - ONE_BASED];
  if (gemIndex === undefined) {
    return undefined;
  }
  return gemName(main.group.gems[gemIndex]);
}

/** The enabled gems of the enabled non-explode groups, in build order. */
function enabledGems(build: BuildView): readonly GemView[] {
  return build.skills
    .filter((group) => group.enabled && group.source !== EXPLODE_SOURCE)
    .flatMap((group) => group.gems.filter((gem) => gem.enabled));
}

function namedGems(gems: readonly GemView[], isSupport: boolean): readonly string[] {
  const names: string[] = [];
  for (const gem of gems) {
    if (gem.is_support === isSupport) {
      const name = gemName(gem);
      if (name !== undefined) {
        names.push(name);
      }
    }
  }
  return names;
}

function keystoneNames(build: BuildView, tree: TreeGraphView): readonly string[] {
  const allocated = new Set(build.allocated_nodes);
  const timeless = new Map(
    build.tree_annotations.timeless_nodes.map((node) => [node.node_id, node.display_name]),
  );
  return unique(
    [...tree.nodes, ...build.cluster_graph.nodes]
      .filter((node) => node.kind === "keystone" && allocated.has(node.id))
      .map((node) => timeless.get(node.id) ?? node.name),
  );
}

function uniqueNames(build: BuildView): readonly string[] {
  const socketed = new Set(build.jewel_sockets.map((socket) => socket.item_id));
  const jewels = build.jewel_items.filter((jewel) => socketed.has(jewel.id));
  return unique([...build.items, ...jewels].flatMap((item) => uniqueItemName(item.raw) ?? []));
}

/** The candidate filters of a search for builds like `build`. `tree` is its passive tree. */
function similarBuildFilters(build: BuildView, tree: TreeGraphView): SimilarBuildFilters {
  const mainSkill = mainSkillName(build);
  const gems = enabledGems(build);
  const actives = namedGems(gems, false);
  const supports = namedGems(gems, true).map((name) => poeNinjaSupportName(build.game, name));
  return {
    classes: classFilter(build),
    keystones: keystoneNames(build, tree),
    mainSkill,
    skills: unique(actives).filter((name) => name !== mainSkill),
    supports: unique(supports),
    uniques: uniqueNames(build),
  };
}

/** The filters that a search uses before the user changes them: the class and the main skill. */
function defaultSimilarSelection(filters: SimilarBuildFilters): SimilarBuildFilters {
  return { ...filters, keystones: [], skills: [], supports: [], uniques: [] };
}

/** The poe.ninja search of the selected filters `selection`. */
function similarBuildsSearch(
  game: Game,
  league: string,
  selection: SimilarBuildFilters,
): PoeNinjaSearch {
  const skills = [selection.mainSkill, ...selection.skills, ...selection.supports];
  return {
    classes: selection.classes,
    game,
    items: selection.uniques,
    keystones: selection.keystones,
    league,
    skills: unique(skills.filter((name) => name !== undefined)),
  };
}

export { defaultSimilarSelection, similarBuildFilters, similarBuildsSearch };
export type { SimilarBuildFilters };
