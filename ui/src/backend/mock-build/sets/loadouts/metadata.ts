// Fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/sort-keys, unicorn/no-null */

// Indexes and 1-based set IDs read clearer as literals; short ternaries keep helpers flat.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  BuildView,
  ItemSetSummary,
  NamedSetSummary,
  SetKind,
  TreeSpecSummary,
} from "../../../types";

type SetFields = Pick<
  BuildView,
  | "active_config_set"
  | "active_item_set"
  | "active_skill_set"
  | "active_spec"
  | "config_sets"
  | "item_sets"
  | "loadouts"
  | "skill_sets"
  | "tree_specs"
  | "weapon_set"
  | "weapon_set_count"
>;

const DEFAULT_SET: readonly NamedSetSummary[] = [{ id: 1, title: "Default" }];
const DEFAULT_SPEC: readonly TreeSpecSummary[] = [{ id: 1, title: "Default", older_version: null }];
const DEFAULT_ITEM_SET: readonly ItemSetSummary[] = [{ id: 1, slots: [], title: "Default" }];

/** The sets of a new build: one of each kind. */
const BLANK_SETS: SetFields = {
  tree_specs: DEFAULT_SPEC,
  active_spec: 1,
  item_sets: DEFAULT_ITEM_SET,
  active_item_set: 1,
  weapon_set: 1,
  weapon_set_count: 2,
  skill_sets: DEFAULT_SET,
  active_skill_set: 1,
  config_sets: DEFAULT_SET,
  active_config_set: 1,
  loadouts: [
    {
      class_label: "Marauder",
      config_set: 1,
      item_set: 1,
      name: "Default",
      points_used: 0,
      skill_set: 1,
      tagged: false,
      tree_spec: 1,
    },
  ],
};

/** The sets of the demo build: two of each kind. */
const DEMO_SETS: SetFields = {
  ...BLANK_SETS,
  tree_specs: [...DEFAULT_SPEC, { id: 2, title: "Tree 2", older_version: null }],
  item_sets: [...DEFAULT_ITEM_SET, { id: 2, slots: [], title: "Set 2" }],
  skill_sets: [...DEFAULT_SET, { id: 2, title: "Set 2" }],
  config_sets: [...DEFAULT_SET, { id: 2, title: "Set 2" }],
};

/** The set with the title, or the only set. */
function loadoutMember(sets: readonly NamedSetSummary[], title: string): number | undefined {
  const [first, ...rest] = sets;
  if (rest.length === 0) {
    return first?.id;
  }
  return sets.find((set) => set.title === title)?.id;
}

/**
 * The loadouts of a build. The demo backend has only the rule for equal titles; the Rust
 * `named_loadouts` also has the rule for tags.
 */
function loadoutsOf(
  build: SetFields &
    Partial<Pick<BuildView, "allocated_nodes" | "ascend_class_name" | "class_name">>,
): BuildView["loadouts"] {
  const classLabel = build.ascend_class_name ?? build.class_name ?? "";
  const points = build.allocated_nodes?.length ?? 0;
  return build.tree_specs.flatMap(({ id, title }) => {
    const item = loadoutMember(build.item_sets, title);
    const skill = loadoutMember(build.skill_sets, title);
    const config = loadoutMember(build.config_sets, title);
    if (item === undefined || skill === undefined || config === undefined) {
      return [];
    }
    return [
      {
        class_label: classLabel,
        config_set: config,
        item_set: item,
        name: title,
        points_used: points,
        skill_set: skill,
        tagged: false,
        tree_spec: id,
      },
    ];
  });
}

interface SetMeta {
  readonly listKey: "config_sets" | "item_sets" | "skill_sets" | "tree_specs";
  readonly activeKey: "active_config_set" | "active_item_set" | "active_skill_set" | "active_spec";
  readonly label: string;
  readonly positional: boolean;
}

const SET_META: Readonly<Record<SetKind, SetMeta>> = {
  tree_spec: {
    listKey: "tree_specs",
    activeKey: "active_spec",
    label: "tree spec",
    positional: true,
  },
  item_set: {
    listKey: "item_sets",
    activeKey: "active_item_set",
    label: "item set",
    positional: false,
  },
  skill_set: {
    listKey: "skill_sets",
    activeKey: "active_skill_set",
    label: "skill set",
    positional: false,
  },
  config_set: {
    listKey: "config_sets",
    activeKey: "active_config_set",
    label: "config set",
    positional: false,
  },
};

function requireSet(kind: string, sets: readonly NamedSetSummary[], id: number): NamedSetSummary {
  const found = sets.find((set) => set.id === id);
  if (found === undefined) {
    throw new Error(`${kind} ${id} not found in the active build`);
  }
  return found;
}

function trimmedTitle(title: string | null): string | null {
  const trimmed = title?.trim();
  if (trimmed === undefined || trimmed === "") {
    return null;
  }
  return trimmed;
}

function nextId(sets: readonly NamedSetSummary[], positional: boolean): number {
  if (positional) {
    return sets.length + 1;
  }
  let highest = 0;
  for (const set of sets) {
    if (set.id > highest) {
      highest = set.id;
    }
  }
  return highest + 1;
}

function resolveIdPostDelete(
  filtered: readonly NamedSetSummary[],
  ids: {
    readonly currentActive: number;
    readonly deletedId: number;
    readonly deletedIndex: number;
  },
): number {
  if (ids.currentActive === ids.deletedId) {
    return filtered[Math.max(0, ids.deletedIndex - 1)]?.id ?? 1;
  }
  if (!filtered.some((set) => set.id === ids.currentActive)) {
    return filtered[0]?.id ?? 1;
  }
  return ids.currentActive;
}

/** `set` at another position. A tree spec keeps its tree version. */
function withPosition<Entry extends NamedSetSummary>(set: Entry, id: number): Entry {
  return { ...set, id };
}

function resolvePostDelete(
  meta: SetMeta,
  filtered: readonly NamedSetSummary[],
  ids: {
    readonly currentActive: number;
    readonly deletedId: number;
    readonly deletedIndex: number;
  },
): { readonly nextSets: readonly NamedSetSummary[]; readonly nextActive: number } {
  if (meta.positional) {
    let nextActive = ids.currentActive;
    if (ids.currentActive === ids.deletedId) {
      nextActive = Math.max(1, ids.deletedId - 1);
    } else if (ids.currentActive > ids.deletedId) {
      nextActive = ids.currentActive - 1;
    }
    const nextSets = filtered.map((set, index) => withPosition(set, index + 1));
    return { nextActive, nextSets };
  }
  return { nextActive: resolveIdPostDelete(filtered, ids), nextSets: filtered };
}

/**
 * A new set. A tree spec of the mock uses the target tree, and one without a title is `Default`.
 */
function newSet(
  kind: SetKind,
  id: number,
  title: string | null,
): NamedSetSummary | TreeSpecSummary | ItemSetSummary {
  if (kind === "tree_spec") {
    return { id, older_version: null, title: title ?? "Default" };
  }
  let defaultTitle = "Default";
  if (id !== 1) {
    defaultTitle = `Set ${id}`;
  }
  const summary = { id, title: title ?? defaultTitle };
  if (kind === "item_set") {
    return { ...summary, slots: [] };
  }
  return summary;
}

export {
  BLANK_SETS,
  DEMO_SETS,
  SET_META,
  loadoutsOf,
  newSet,
  nextId,
  requireSet,
  resolvePostDelete,
  trimmedTitle,
};
