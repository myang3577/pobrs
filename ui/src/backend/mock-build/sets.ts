// Fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/sort-keys, unicorn/no-null */

// Indexes and 1-based set IDs read clearer as literals; short ternaries keep set helpers flat.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

// The mock implements the async IpcClient interface without waiting.
/* oxlint-disable typescript/require-await */

import type { BuildView, DuplicateSetInput, IpcClient, NamedSetSummary, SetKind } from "../types";

type SetFields = Pick<
  BuildView,
  | "active_config_set"
  | "active_item_set"
  | "active_skill_set"
  | "active_spec"
  | "config_sets"
  | "item_sets"
  | "skill_sets"
  | "tree_specs"
  | "use_second_weapon_set"
>;

const DEFAULT_SET: readonly NamedSetSummary[] = [{ id: 1, title: "Default" }];

/** The sets of a new build: one of each kind. */
const BLANK_SETS: SetFields = {
  tree_specs: DEFAULT_SET,
  active_spec: 1,
  item_sets: DEFAULT_SET,
  active_item_set: 1,
  use_second_weapon_set: false,
  skill_sets: DEFAULT_SET,
  active_skill_set: 1,
  config_sets: DEFAULT_SET,
  active_config_set: 1,
};

/** The sets of the demo build: two of each kind. */
const DEMO_SETS: SetFields = {
  ...BLANK_SETS,
  tree_specs: [...DEFAULT_SET, { id: 2, title: "Tree 2" }],
  item_sets: [...DEFAULT_SET, { id: 2, title: "Set 2" }],
  skill_sets: [...DEFAULT_SET, { id: 2, title: "Set 2" }],
  config_sets: [...DEFAULT_SET, { id: 2, title: "Set 2" }],
};

interface SetMeta {
  readonly listKey: "config_sets" | "item_sets" | "skill_sets" | "tree_specs";
  readonly activeKey: "active_config_set" | "active_item_set" | "active_skill_set" | "active_spec";
  readonly label: string;
  readonly prefix: string;
  readonly positional: boolean;
}

const SET_META: Readonly<Record<SetKind, SetMeta>> = {
  tree_spec: {
    listKey: "tree_specs",
    activeKey: "active_spec",
    label: "tree spec",
    prefix: "Tree",
    positional: true,
  },
  item_set: {
    listKey: "item_sets",
    activeKey: "active_item_set",
    label: "item set",
    prefix: "Set",
    positional: false,
  },
  skill_set: {
    listKey: "skill_sets",
    activeKey: "active_skill_set",
    label: "skill set",
    prefix: "Set",
    positional: false,
  },
  config_set: {
    listKey: "config_sets",
    activeKey: "active_config_set",
    label: "config set",
    prefix: "Set",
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

function withUpdatedSet(
  build: BuildView,
  kind: SetKind,
  update: { readonly nextSets: readonly NamedSetSummary[]; readonly nextActive: number },
): BuildView {
  const meta = SET_META[kind];
  const updated: BuildView = {
    ...build,
    [meta.listKey]: update.nextSets,
    [meta.activeKey]: update.nextActive,
  };
  if (kind === "item_set" && update.nextActive !== build.active_item_set) {
    return { ...updated, use_second_weapon_set: false };
  }
  return updated;
}

function createSet(
  build: BuildView,
  args: { readonly kind: SetKind; readonly title: string | null; readonly activate: boolean },
): BuildView {
  const meta = SET_META[args.kind];
  const sets = build[meta.listKey];
  const id = nextId(sets, meta.positional);
  const fallback = id === 1 ? "Default" : `${meta.prefix} ${id}`;
  const title = trimmedTitle(args.title) ?? fallback;
  const nextActive = args.activate ? id : build[meta.activeKey];
  return withUpdatedSet(build, args.kind, { nextActive, nextSets: [...sets, { id, title }] });
}

function duplicateSet(build: BuildView, input: DuplicateSetInput): BuildView {
  const meta = SET_META[input.kind];
  const sets = build[meta.listKey];
  const existing = requireSet(meta.label, sets, input.setId);
  const id = nextId(sets, meta.positional);
  const title = trimmedTitle(input.title) ?? `${existing.title} (Copy)`;
  const nextActive = input.activate ? id : build[meta.activeKey];
  return withUpdatedSet(build, input.kind, { nextActive, nextSets: [...sets, { id, title }] });
}

function replaceTitle(
  sets: readonly NamedSetSummary[],
  setId: number,
  title: string,
): readonly NamedSetSummary[] {
  const result: NamedSetSummary[] = [];
  for (const set of sets) {
    result.push(set.id === setId ? { id: set.id, title } : set);
  }
  return result;
}

function renameSet(
  build: BuildView,
  args: { readonly kind: SetKind; readonly setId: number; readonly title: string },
): BuildView {
  const trimmed = trimmedTitle(args.title);
  if (trimmed === null) {
    throw new Error("set title is empty");
  }
  const meta = SET_META[args.kind];
  const sets = build[meta.listKey];
  requireSet(meta.label, sets, args.setId);
  return withUpdatedSet(build, args.kind, {
    nextActive: build[meta.activeKey],
    nextSets: replaceTitle(sets, args.setId, trimmed),
  });
}

function reindexSpecs(filtered: readonly NamedSetSummary[]): readonly NamedSetSummary[] {
  const reindexed: NamedSetSummary[] = [];
  for (const [index, set] of filtered.entries()) {
    reindexed.push({ id: index + 1, title: set.title });
  }
  return reindexed;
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
    return { nextActive, nextSets: reindexSpecs(filtered) };
  }
  return { nextActive: resolveIdPostDelete(filtered, ids), nextSets: filtered };
}

function deleteSet(build: BuildView, kind: SetKind, setId: number): BuildView {
  const meta = SET_META[kind];
  const sets = build[meta.listKey];
  requireSet(meta.label, sets, setId);
  if (sets.length <= 1) {
    throw new Error(`cannot delete the last ${meta.label}`);
  }
  const deletedIndex = sets.findIndex((set) => set.id === setId);
  const filtered = sets.filter((set) => set.id !== setId);
  return withUpdatedSet(
    build,
    kind,
    resolvePostDelete(meta, filtered, {
      currentActive: build[meta.activeKey],
      deletedId: setId,
      deletedIndex,
    }),
  );
}

function setActiveByKind(build: BuildView, kind: SetKind, id: number): BuildView {
  const meta = SET_META[kind];
  requireSet(meta.label, build[meta.listKey], id);
  return withUpdatedSet(build, kind, { nextActive: id, nextSets: build[meta.listKey] });
}

type SetMockCommands = Pick<
  IpcClient,
  | "createSet"
  | "deleteSet"
  | "duplicateSet"
  | "renameSet"
  | "setActiveConfigSet"
  | "setActiveItemSet"
  | "setActiveSkillSet"
  | "setActiveSpec"
  | "setWeaponSwap"
>;

function createSetMockCommands(
  edit: (fn: (build: BuildView) => BuildView) => BuildView,
): SetMockCommands {
  return {
    createSet: async (kind, title, activate) =>
      edit((build) => createSet(build, { activate, kind, title })),
    deleteSet: async (kind, setId) => edit((build) => deleteSet(build, kind, setId)),
    duplicateSet: async (input) => edit((build) => duplicateSet(build, input)),
    renameSet: async (kind, setId, title) =>
      edit((build) => renameSet(build, { kind, setId, title })),
    setActiveConfigSet: async (setId) =>
      edit((build) => setActiveByKind(build, "config_set", setId)),
    setActiveItemSet: async (setId) => edit((build) => setActiveByKind(build, "item_set", setId)),
    setActiveSkillSet: async (setId) => edit((build) => setActiveByKind(build, "skill_set", setId)),
    setActiveSpec: async (specIndex) =>
      edit((build) => setActiveByKind(build, "tree_spec", specIndex)),
    setWeaponSwap: async (useSecond) =>
      edit((build) => ({ ...build, use_second_weapon_set: useSecond })),
  };
}

export { BLANK_SETS, DEMO_SETS, createSetMockCommands };
