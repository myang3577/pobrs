// Fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/sort-keys, unicorn/no-null */

// Indexes and 1-based set IDs read clearer as literals; short ternaries keep helpers flat.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

// WeakMap and Map helpers hold per-set snapshots for in-memory mock builds.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, SetKind } from "../../types";

interface TreeSpecSnapshot {
  readonly allocated_nodes: readonly number[];
  readonly allocation_counts: BuildView["allocation_counts"];
  readonly jewel_sockets: BuildView["jewel_sockets"];
  readonly mastery_effects: BuildView["mastery_effects"];
  readonly weapon_set1_nodes: readonly number[];
  readonly weapon_set2_nodes: readonly number[];
}

interface ItemSetSnapshot {
  readonly items: BuildView["items"];
  readonly use_second_weapon_set: boolean;
}

interface SkillSetSnapshot {
  readonly main_socket_group: number;
  readonly skills: BuildView["skills"];
}

interface ConfigSetSnapshot {
  readonly config: BuildView["config"];
  readonly custom_mod_blocks: BuildView["custom_mod_blocks"];
}

type SetSnapshot =
  | { readonly kind: "tree_spec"; readonly data: TreeSpecSnapshot }
  | { readonly kind: "item_set"; readonly data: ItemSetSnapshot }
  | { readonly kind: "skill_set"; readonly data: SkillSetSnapshot }
  | { readonly kind: "config_set"; readonly data: ConfigSetSnapshot };

interface SetSnapshots {
  readonly tree_spec: Readonly<Record<number, TreeSpecSnapshot>>;
  readonly item_set: Readonly<Record<number, ItemSetSnapshot>>;
  readonly skill_set: Readonly<Record<number, SkillSetSnapshot>>;
  readonly config_set: Readonly<Record<number, ConfigSetSnapshot>>;
}

const EMPTY_SNAPSHOTS: SetSnapshots = {
  tree_spec: {},
  item_set: {},
  skill_set: {},
  config_set: {},
};

const SET_SNAPSHOTS = new WeakMap<BuildView, SetSnapshots>();

function getSetSnapshots(build: BuildView): SetSnapshots {
  return SET_SNAPSHOTS.get(build) ?? EMPTY_SNAPSHOTS;
}

function attachSetSnapshots(build: BuildView, snapshots: SetSnapshots): BuildView {
  SET_SNAPSHOTS.set(build, snapshots);
  return build;
}

function copySetSnapshots(from: BuildView, to: BuildView): BuildView {
  const existing = SET_SNAPSHOTS.get(from);
  if (existing !== undefined && !SET_SNAPSHOTS.has(to)) {
    SET_SNAPSHOTS.set(to, existing);
  }
  return to;
}

function emptyTreeSpec(): TreeSpecSnapshot {
  return {
    allocated_nodes: [1],
    allocation_counts: { ascendancy: 0, points: 0, total: 1 },
    jewel_sockets: [],
    mastery_effects: {},
    weapon_set1_nodes: [],
    weapon_set2_nodes: [],
  };
}

function emptySnapshotOf(kind: SetKind): SetSnapshot {
  if (kind === "tree_spec") {
    return { data: emptyTreeSpec(), kind };
  }
  if (kind === "item_set") {
    return { data: { items: [], use_second_weapon_set: false }, kind };
  }
  if (kind === "skill_set") {
    return { data: { main_socket_group: 1, skills: [] }, kind };
  }
  return { data: { config: [], custom_mod_blocks: [] }, kind };
}

function captureSnapshot(build: BuildView, kind: SetKind): SetSnapshot {
  if (kind === "tree_spec") {
    return {
      data: {
        allocated_nodes: build.allocated_nodes,
        allocation_counts: build.allocation_counts,
        jewel_sockets: build.jewel_sockets,
        mastery_effects: build.mastery_effects,
        weapon_set1_nodes: build.weapon_set1_nodes,
        weapon_set2_nodes: build.weapon_set2_nodes,
      },
      kind,
    };
  }
  if (kind === "item_set") {
    return {
      data: { items: build.items, use_second_weapon_set: build.use_second_weapon_set },
      kind,
    };
  }
  if (kind === "skill_set") {
    return { data: { main_socket_group: build.main_socket_group, skills: build.skills }, kind };
  }
  return { data: { config: build.config, custom_mod_blocks: build.custom_mod_blocks }, kind };
}

function isEmptySnapshot(snapshot: SetSnapshot): boolean {
  return JSON.stringify(snapshot.data) === JSON.stringify(emptySnapshotOf(snapshot.kind).data);
}

function readSnapshot(snapshots: SetSnapshots, kind: SetKind, id: number): SetSnapshot {
  if (kind === "tree_spec") {
    return snapshots.tree_spec[id] === undefined
      ? emptySnapshotOf(kind)
      : { data: snapshots.tree_spec[id], kind };
  }
  if (kind === "item_set") {
    return snapshots.item_set[id] === undefined
      ? emptySnapshotOf(kind)
      : { data: snapshots.item_set[id], kind };
  }
  if (kind === "skill_set") {
    return snapshots.skill_set[id] === undefined
      ? emptySnapshotOf(kind)
      : { data: snapshots.skill_set[id], kind };
  }
  return snapshots.config_set[id] === undefined
    ? emptySnapshotOf(kind)
    : { data: snapshots.config_set[id], kind };
}

function updateRecord<TEntry>(
  map: Readonly<Record<number, TEntry>>,
  id: number,
  entry?: TEntry,
): Readonly<Record<number, TEntry>> {
  const next: Record<number, TEntry> = { ...map };
  if (entry === undefined) {
    Reflect.deleteProperty(next, id);
  } else {
    next[id] = entry;
  }
  return next;
}

function storeSnapshot(snapshots: SetSnapshots, id: number, snapshot: SetSnapshot): SetSnapshots {
  const omit = isEmptySnapshot(snapshot);
  if (snapshot.kind === "tree_spec") {
    return {
      ...snapshots,
      tree_spec: updateRecord(snapshots.tree_spec, id, omit ? undefined : snapshot.data),
    };
  }
  if (snapshot.kind === "item_set") {
    return {
      ...snapshots,
      item_set: updateRecord(snapshots.item_set, id, omit ? undefined : snapshot.data),
    };
  }
  if (snapshot.kind === "skill_set") {
    return {
      ...snapshots,
      skill_set: updateRecord(snapshots.skill_set, id, omit ? undefined : snapshot.data),
    };
  }
  return {
    ...snapshots,
    config_set: updateRecord(snapshots.config_set, id, omit ? undefined : snapshot.data),
  };
}

function dropSnapshot(snapshots: SetSnapshots, kind: SetKind, id: number): SetSnapshots {
  if (kind === "tree_spec") {
    return { ...snapshots, tree_spec: updateRecord(snapshots.tree_spec, id) };
  }
  if (kind === "item_set") {
    return { ...snapshots, item_set: updateRecord(snapshots.item_set, id) };
  }
  if (kind === "skill_set") {
    return { ...snapshots, skill_set: updateRecord(snapshots.skill_set, id) };
  }
  return { ...snapshots, config_set: updateRecord(snapshots.config_set, id) };
}

function reindexTreeSnapshots(snapshots: SetSnapshots, deletedId: number): SetSnapshots {
  const next: Record<number, TreeSpecSnapshot> = {};
  for (const [key, value] of Object.entries(snapshots.tree_spec)) {
    const numeric = Number(key);
    if (numeric < deletedId) {
      next[numeric] = value;
    } else if (numeric > deletedId) {
      next[numeric - 1] = value;
    }
  }
  return { ...snapshots, tree_spec: next };
}

function recordPoolMembership(
  setsById: Map<number, number[]>,
  poolIds: ReadonlySet<number>,
  entry: { readonly list: BuildView["items"]; readonly setId: number },
): void {
  for (const item of entry.list) {
    if (poolIds.has(item.id)) {
      const ids = setsById.get(item.id) ?? [];
      if (!ids.includes(entry.setId)) {
        ids.push(entry.setId);
      }
      setsById.set(item.id, ids);
    }
  }
}

function syncItemsPool(
  build: BuildView,
  active: { readonly items: BuildView["items"]; readonly setId: number },
  inactive: Readonly<Record<number, ItemSetSnapshot>>,
): { readonly all_items: BuildView["all_items"]; readonly items: BuildView["items"] } {
  const poolIds = new Set(build.all_items.map((item) => item.id));
  const items = active.items.filter((item) => poolIds.has(item.id));
  const slotById = new Map(items.map((item) => [item.id, item.slot]));
  const setsById = new Map<number, number[]>();
  recordPoolMembership(setsById, poolIds, { list: items, setId: active.setId });
  for (const [idText, snapshot] of Object.entries(inactive)) {
    recordPoolMembership(setsById, poolIds, { list: snapshot.items, setId: Number(idText) });
  }
  const all_items = build.all_items.map((item) => ({
    ...item,
    equipped_slot: slotById.get(item.id) ?? null,
    used_in_sets: (setsById.get(item.id) ?? []).toSorted((left, right) => left - right),
  }));
  return { all_items, items };
}

function applySnapshot(
  build: BuildView,
  snapshot: SetSnapshot,
  context: { readonly nextActive: number; readonly snapshots: SetSnapshots },
): BuildView {
  if (snapshot.kind === "tree_spec") {
    return { ...build, ...snapshot.data };
  }
  if (snapshot.kind === "item_set") {
    const synced = syncItemsPool(
      build,
      { items: snapshot.data.items, setId: context.nextActive },
      context.snapshots.item_set,
    );
    return { ...build, ...synced, use_second_weapon_set: snapshot.data.use_second_weapon_set };
  }
  if (snapshot.kind === "skill_set") {
    return { ...build, ...snapshot.data };
  }
  return { ...build, ...snapshot.data };
}

export {
  applySnapshot,
  attachSetSnapshots,
  captureSnapshot,
  copySetSnapshots,
  dropSnapshot,
  emptySnapshotOf,
  getSetSnapshots,
  readSnapshot,
  reindexTreeSnapshots,
  storeSnapshot,
  syncItemsPool,
};
export type { SetSnapshot, SetSnapshots };
