// Fixtures mirror the JSON that the Rust commands return, including null and field order.

// Indexes and 1-based set IDs read clearer as literals; short ternaries keep set helpers flat.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

// The mock implements the async IpcClient interface without waiting.
/* oxlint-disable typescript/require-await */

import type {
  BuildView,
  DuplicateSetInput,
  IpcClient,
  LoadoutSelection,
  NamedSetSummary,
  SetKind,
} from "../../types";
import { SET_META, newSet, nextId, requireSet, resolvePostDelete, trimmedTitle } from "./metadata";
import type { SetSnapshot, SetSnapshots } from "./snapshots";
import {
  applySnapshot,
  attachSetSnapshots,
  captureSnapshot,
  dropSnapshot,
  emptySnapshotOf,
  getSetSnapshots,
  readSnapshot,
  reindexTreeSnapshots,
  storeSnapshot,
} from "./snapshots";
import { syncItemsPool, syncTreeSpecUsage } from "./pool-sync";

function commitSetUpdate(
  build: BuildView,
  kind: SetKind,
  update: {
    readonly nextSets: readonly NamedSetSummary[];
    readonly nextActive: number;
    readonly snapshots: SetSnapshots;
    readonly activateSnapshot?: SetSnapshot;
  },
): BuildView {
  const meta = SET_META[kind];
  let updated: BuildView = {
    ...build,
    [meta.listKey]: update.nextSets,
    [meta.activeKey]: update.nextActive,
  };
  if (update.activateSnapshot !== undefined) {
    updated = applySnapshot(updated, update.activateSnapshot);
  }
  if (kind === "item_set") {
    // Every item set change can add or remove pool references, so `used_in_sets` must follow.
    updated = syncItemsPool(updated, update.nextActive, update.snapshots.item_set);
  }
  if (kind === "tree_spec") {
    updated = syncTreeSpecUsage(updated, update.nextActive, update.snapshots.tree_spec);
  }
  return attachSetSnapshots(updated, update.snapshots);
}

function createSet(
  build: BuildView,
  args: { readonly kind: SetKind; readonly title: string | null; readonly activate: boolean },
): BuildView {
  const meta = SET_META[args.kind];
  const sets = build[meta.listKey];
  const id = nextId(sets, meta.positional);
  const nextSets = [...sets, newSet(args.kind, id, trimmedTitle(args.title))];
  const currentActive = build[meta.activeKey];
  const snapshots = getSetSnapshots(build);
  if (!args.activate) {
    return commitSetUpdate(build, args.kind, { nextActive: currentActive, nextSets, snapshots });
  }
  return commitSetUpdate(build, args.kind, {
    activateSnapshot: emptySnapshotOf(args.kind),
    nextActive: id,
    nextSets,
    snapshots: storeSnapshot(snapshots, currentActive, captureSnapshot(build, args.kind)),
  });
}

function duplicateSet(build: BuildView, input: DuplicateSetInput): BuildView {
  const meta = SET_META[input.kind];
  const sets = build[meta.listKey];
  const existing = requireSet(meta.label, sets, input.setId);
  const id = nextId(sets, meta.positional);
  const nextSets = [
    ...sets,
    { ...existing, id, title: trimmedTitle(input.title) ?? `${existing.title} (Copy)` },
  ];
  const currentActive = build[meta.activeKey];
  const snapshots = getSetSnapshots(build);
  const sourceSnap =
    input.setId === currentActive
      ? captureSnapshot(build, input.kind)
      : readSnapshot(snapshots, input.kind, input.setId);
  return input.activate
    ? commitSetUpdate(build, input.kind, {
        activateSnapshot: sourceSnap,
        nextActive: id,
        nextSets,
        snapshots: storeSnapshot(snapshots, currentActive, captureSnapshot(build, input.kind)),
      })
    : commitSetUpdate(build, input.kind, {
        nextActive: currentActive,
        nextSets,
        snapshots: storeSnapshot(snapshots, id, sourceSnap),
      });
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
  // A tree spec keeps its tree version. The set lists are short.
  // oxlint-disable-next-line oxc/no-map-spread
  const nextSets = sets.map((set) => (set.id === args.setId ? { ...set, title: trimmed } : set));
  return commitSetUpdate(build, args.kind, {
    nextActive: build[meta.activeKey],
    nextSets,
    snapshots: getSetSnapshots(build),
  });
}

function pruneDeletedSnapshot(build: BuildView, kind: SetKind, setId: number): SetSnapshots {
  const prev = getSetSnapshots(build);
  return SET_META[kind].positional
    ? reindexTreeSnapshots(prev, setId)
    : dropSnapshot(prev, kind, setId);
}

function deleteSet(build: BuildView, kind: SetKind, setId: number): BuildView {
  const meta = SET_META[kind];
  const sets = build[meta.listKey];
  requireSet(meta.label, sets, setId);
  if (sets.length <= 1) {
    throw new Error(`cannot delete the last ${meta.label}`);
  }
  const currentActive = build[meta.activeKey];
  const { nextActive, nextSets } = resolvePostDelete(
    meta,
    sets.filter((set) => set.id !== setId),
    { currentActive, deletedId: setId, deletedIndex: sets.findIndex((set) => set.id === setId) },
  );
  const pruned = pruneDeletedSnapshot(build, kind, setId);
  return currentActive === setId
    ? commitSetUpdate(build, kind, {
        activateSnapshot: readSnapshot(pruned, kind, nextActive),
        nextActive,
        nextSets,
        snapshots: dropSnapshot(pruned, kind, nextActive),
      })
    : commitSetUpdate(build, kind, { nextActive, nextSets, snapshots: pruned });
}

function setActiveByKind(build: BuildView, kind: SetKind, id: number): BuildView {
  const meta = SET_META[kind];
  const sets = build[meta.listKey];
  requireSet(meta.label, sets, id);
  const currentActive = build[meta.activeKey];
  if (id === currentActive) {
    return build;
  }
  const saved = storeSnapshot(getSetSnapshots(build), currentActive, captureSnapshot(build, kind));
  return commitSetUpdate(build, kind, {
    activateSnapshot: readSnapshot(saved, kind, id),
    nextActive: id,
    nextSets: sets,
    snapshots: dropSnapshot(saved, kind, id),
  });
}

const LOADOUT_KINDS: readonly (readonly [SetKind, keyof LoadoutSelection])[] = [
  ["tree_spec", "tree_spec"],
  ["item_set", "item_set"],
  ["skill_set", "skill_set"],
  ["config_set", "config_set"],
];

/** Selects all sets of a loadout. Every set is checked before any set changes. */
function switchLoadout(build: BuildView, selection: LoadoutSelection): BuildView {
  const picks = LOADOUT_KINDS.flatMap(([kind, key]) => {
    const id = selection[key];
    return id === null ? [] : [{ id, kind }];
  });
  for (const { id, kind } of picks) {
    requireSet(SET_META[kind].label, build[SET_META[kind].listKey], id);
  }
  let next = build;
  for (const { id, kind } of picks) {
    next = setActiveByKind(next, kind, id);
  }
  return next;
}

/** Moves a tree spec. The specs have positions as IDs, so their snapshots move with them. */
function moveTreeSpec(build: BuildView, from: number, to: number): BuildView {
  const order = build.tree_specs.map((spec) => spec.id);
  requireSet("tree spec", build.tree_specs, from);
  requireSet("tree spec", build.tree_specs, to);
  order.splice(to - 1, 0, ...order.splice(from - 1, 1));
  const snapshots = getSetSnapshots(build);
  const moved = order.flatMap((id, index) => {
    const snapshot = snapshots.tree_spec[id];
    return snapshot === undefined ? [] : [[index + 1, snapshot] as const];
  });
  return commitSetUpdate(build, "tree_spec", {
    nextActive: order.indexOf(build.active_spec) + 1,
    nextSets: order.flatMap((id, index) => {
      const spec = build.tree_specs[id - 1];
      return spec === undefined ? [] : [{ ...spec, id: index + 1 }];
    }),
    snapshots: { ...snapshots, tree_spec: Object.fromEntries(moved) },
  });
}

/** Moves a set between two 1-based positions. Sets with IDs keep their IDs and snapshots. */
function moveSet(
  build: BuildView,
  kind: SetKind,
  [from, to]: readonly [number, number],
): BuildView {
  const meta = SET_META[kind];
  if (meta.positional) {
    return moveTreeSpec(build, from, to);
  }
  const sets = [...build[meta.listKey]];
  if (sets[from - 1] === undefined || sets[to - 1] === undefined) {
    throw new Error(`${meta.label} at position ${from} or ${to} not found in the active build`);
  }
  sets.splice(to - 1, 0, ...sets.splice(from - 1, 1));
  return { ...build, [meta.listKey]: sets };
}

type SetMockCommands = Pick<
  IpcClient,
  | "createSet"
  | "deleteSet"
  | "duplicateSet"
  | "moveSet"
  | "renameSet"
  | "setActiveConfigSet"
  | "setActiveItemSet"
  | "setActiveSkillSet"
  | "setActiveSpec"
  | "setWeaponSet"
  | "switchLoadout"
>;

function createSetMockCommands(
  edit: (fn: (build: BuildView) => BuildView) => BuildView,
): SetMockCommands {
  return {
    createSet: async (kind, title, activate) =>
      edit((build) => createSet(build, { activate, kind, title })),
    deleteSet: async (kind, setId) => edit((build) => deleteSet(build, kind, setId)),
    duplicateSet: async (input) => edit((build) => duplicateSet(build, input)),
    moveSet: async (kind, from, to) => edit((build) => moveSet(build, kind, [from, to])),
    renameSet: async (kind, setId, title) =>
      edit((build) => renameSet(build, { kind, setId, title })),
    setActiveConfigSet: async (setId) =>
      edit((build) => setActiveByKind(build, "config_set", setId)),
    setActiveItemSet: async (setId) => edit((build) => setActiveByKind(build, "item_set", setId)),
    setActiveSkillSet: async (setId) => edit((build) => setActiveByKind(build, "skill_set", setId)),
    setActiveSpec: async (specIndex) =>
      edit((build) => setActiveByKind(build, "tree_spec", specIndex)),
    setWeaponSet: async (weaponSet) =>
      edit((build) => ({
        ...build,
        weapon_set: weaponSet,
        weapon_set_count:
          build.game === "poe2" && (weaponSet === 3 || build.weapon_set_count === 3) ? 3 : 2,
      })),
    switchLoadout: async (selection) => edit((build) => switchLoadout(build, selection)),
  };
}

export { createSet, createSetMockCommands };
export { diffBuilds, mockCompareTreeSpecs } from "./compare";
export { createTimelessMockCommands } from "./timeless";
export { BLANK_SETS, DEMO_SETS } from "./metadata";
export {
  EMPTY_TREE_COUNTS,
  attachSetSnapshots,
  copySetSnapshots,
  getSetSnapshots,
} from "./snapshots";
export { forgetPoolItem, syncBuildTreeSpecUsage } from "./pool-sync";
export { parseSetSnapshots } from "./parse";
export type { SetSnapshots } from "./snapshots";
