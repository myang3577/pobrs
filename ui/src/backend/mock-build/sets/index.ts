// Fixtures mirror the JSON that the Rust commands return, including null and field order.

// Indexes and 1-based set IDs read clearer as literals; short ternaries keep set helpers flat.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

// The mock implements the async IpcClient interface without waiting.
/* oxlint-disable typescript/require-await */

import type {
  BuildView,
  DuplicateSetInput,
  IpcClient,
  NamedSetSummary,
  SetKind,
} from "../../types";
import { SET_META, nextId, requireSet, resolvePostDelete, trimmedTitle } from "./metadata";
import type { SetSnapshot, SetSnapshots } from "./snapshots";
import {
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
} from "./snapshots";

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
    updated = applySnapshot(updated, update.activateSnapshot, {
      nextActive: update.nextActive,
      snapshots: update.snapshots,
    });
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
  const nextSets = [
    ...sets,
    { id, title: trimmedTitle(args.title) ?? (id === 1 ? "Default" : `${meta.prefix} ${id}`) },
  ];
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
    { id, title: trimmedTitle(input.title) ?? `${existing.title} (Copy)` },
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
  const nextSets = sets.map((set) =>
    set.id === args.setId ? { id: set.id, title: trimmed } : set,
  );
  return commitSetUpdate(build, args.kind, {
    nextActive: build[meta.activeKey],
    nextSets,
    snapshots: getSetSnapshots(build),
  });
}

function finishDeleteInactive(
  build: BuildView,
  kind: SetKind,
  update: {
    readonly nextSets: readonly NamedSetSummary[];
    readonly nextActive: number;
    readonly snapshots: SetSnapshots;
  },
): BuildView {
  const updated = commitSetUpdate(build, kind, update);
  if (kind !== "item_set") {
    return updated;
  }
  const synced = syncItemsPool(
    updated,
    { items: updated.items, setId: update.nextActive },
    update.snapshots.item_set,
  );
  return copySetSnapshots(updated, { ...updated, ...synced });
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
    : finishDeleteInactive(build, kind, { nextActive, nextSets, snapshots: pruned });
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

export { createSetMockCommands };
export { BLANK_SETS, DEMO_SETS } from "./metadata";
export { attachSetSnapshots, copySetSnapshots, getSetSnapshots } from "./snapshots";
export type { SetSnapshots } from "./snapshots";
