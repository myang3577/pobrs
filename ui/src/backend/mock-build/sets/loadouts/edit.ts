// Mock `switch_loadout` and `edit_loadout`, mirroring `pob-app`'s `loadout_manage.rs`.

// Indexes and 1-based positions read clearer as literals; null mirrors Rust Option.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type {
  BuildView,
  LoadoutEdit,
  LoadoutSelection,
  NamedLoadout,
  SetKind,
} from "../../../types";
import { SET_META, loadoutsOf, requireSet, trimmedTitle } from "./metadata";

interface SetOps {
  readonly createSet: (
    build: BuildView,
    args: { readonly kind: SetKind; readonly title: string | null; readonly activate: boolean },
  ) => BuildView;
  readonly duplicateSet: (
    build: BuildView,
    input: {
      readonly kind: SetKind;
      readonly setId: number;
      readonly title: string | null;
      readonly activate: boolean;
    },
  ) => BuildView;
  readonly renameSet: (
    build: BuildView,
    args: { readonly kind: SetKind; readonly setId: number; readonly title: string },
  ) => BuildView;
  readonly deleteSet: (build: BuildView, kind: SetKind, setId: number) => BuildView;
  readonly moveSet: (
    build: BuildView,
    kind: SetKind,
    positions: readonly [number, number],
  ) => BuildView;
  readonly setActiveByKind: (build: BuildView, kind: SetKind, id: number) => BuildView;
}

const LOADOUT_KINDS: readonly (readonly [SetKind, keyof LoadoutSelection])[] = [
  ["tree_spec", "tree_spec"],
  ["item_set", "item_set"],
  ["skill_set", "skill_set"],
  ["config_set", "config_set"],
];

/** Selects all sets of a loadout. Every set is checked before any set changes. */
function switchLoadout(
  build: BuildView,
  selection: LoadoutSelection,
  setActive: SetOps["setActiveByKind"],
): BuildView {
  const picks = LOADOUT_KINDS.flatMap(([kind, key]) => {
    const id = selection[key];
    if (id === null) {
      return [];
    }
    return [{ id, kind }];
  });
  for (const { id, kind } of picks) {
    requireSet(SET_META[kind].label, build[SET_META[kind].listKey], id);
  }
  let next = build;
  for (const { id, kind } of picks) {
    next = setActive(next, kind, id);
  }
  return next;
}

function requireNewName(build: BuildView, raw: string): string {
  const name = trimmedTitle(raw);
  if (name === null) {
    throw new Error("loadout name is empty");
  }
  if (build.tree_specs.some((spec) => spec.title === name)) {
    throw new Error(`loadout '${name}' already exists`);
  }
  return name;
}

function manageableLoadouts(build: BuildView): readonly NamedLoadout[] {
  return loadoutsOf(build).filter((loadout) => !loadout.tagged);
}

function requireManageable(build: BuildView, name: string): NamedLoadout {
  const found = manageableLoadouts(build).find((loadout) => loadout.name === name);
  if (found === undefined) {
    throw new Error(`loadout '${name}' not found`);
  }
  return found;
}

interface OneKindInput {
  readonly kind: SetKind;
  readonly sourceId: number | null;
  readonly name: string;
}

function applyOneKind(build: BuildView, ops: SetOps, input: OneKindInput): BuildView {
  if (input.sourceId === null) {
    return ops.createSet(build, { activate: true, kind: input.kind, title: input.name });
  }
  return ops.duplicateSet(build, {
    activate: true,
    kind: input.kind,
    setId: input.sourceId,
    title: input.name,
  });
}

function applyCustom(
  build: BuildView,
  ops: SetOps,
  input: {
    readonly name: string;
    readonly tree_spec: number | null;
    readonly item_set: number | null;
    readonly skill_set: number | null;
    readonly config_set: number | null;
  },
): BuildView {
  const name = requireNewName(build, input.name);
  let next = applyOneKind(build, ops, { kind: "tree_spec", name, sourceId: input.tree_spec });
  next = applyOneKind(next, ops, { kind: "item_set", name, sourceId: input.item_set });
  next = applyOneKind(next, ops, { kind: "skill_set", name, sourceId: input.skill_set });
  return applyOneKind(next, ops, { kind: "config_set", name, sourceId: input.config_set });
}

function nextIndexAfterDelete(
  list: readonly NamedLoadout[],
  build: BuildView,
  pos: number,
): number {
  const activePos = list.findIndex(
    (loadout) =>
      loadout.tree_spec === build.active_spec &&
      loadout.item_set === build.active_item_set &&
      loadout.skill_set === build.active_skill_set &&
      loadout.config_set === build.active_config_set,
  );
  if (activePos === pos) {
    if (pos > 0) {
      return pos - 1;
    }
    return pos + 1;
  }
  if (activePos !== -1) {
    return activePos;
  }
  if (pos === 0) {
    return 1;
  }
  return 0;
}

function deleteTargetSets(build: BuildView, ops: SetOps, target: NamedLoadout): BuildView {
  let next = ops.deleteSet(build, "tree_spec", target.tree_spec);
  if (next.item_sets.length > 1) {
    next = ops.deleteSet(next, "item_set", target.item_set);
  }
  if (next.skill_sets.length > 1) {
    next = ops.deleteSet(next, "skill_set", target.skill_set);
  }
  if (next.config_sets.length > 1) {
    next = ops.deleteSet(next, "config_set", target.config_set);
  }
  return next;
}

function requireDeletableTarget(
  list: readonly NamedLoadout[],
  loadoutName: string,
): { readonly pos: number; readonly target: NamedLoadout } {
  const pos = list.findIndex((loadout) => loadout.name === loadoutName);
  const target = list[pos];
  if (target === undefined) {
    throw new Error(`loadout '${loadoutName}' not found`);
  }
  if (list.length <= 1) {
    throw new Error("cannot delete the last loadout");
  }
  return { pos, target };
}

function applyDelete(build: BuildView, ops: SetOps, loadoutName: string): BuildView {
  const list = manageableLoadouts(build);
  const { pos, target } = requireDeletableTarget(list, loadoutName);
  const nextName = list[nextIndexAfterDelete(list, build, pos)]?.name;
  const next = deleteTargetSets(build, ops, target);
  const nextTarget = manageableLoadouts(next).find((loadout) => loadout.name === nextName);
  if (nextTarget === undefined) {
    return next;
  }
  return switchLoadout(
    next,
    {
      config_set: nextTarget.config_set,
      item_set: nextTarget.item_set,
      skill_set: nextTarget.skill_set,
      tree_spec: nextTarget.tree_spec,
    },
    ops.setActiveByKind,
  );
}

function applyRename(
  build: BuildView,
  ops: SetOps,
  edit: Extract<LoadoutEdit, { readonly kind: "rename" }>,
): BuildView {
  const target = requireManageable(build, edit.loadout_name);
  const newName = requireNewName(build, edit.new_name);
  let next = ops.renameSet(build, { kind: "tree_spec", setId: target.tree_spec, title: newName });
  next = ops.renameSet(next, { kind: "item_set", setId: target.item_set, title: newName });
  next = ops.renameSet(next, { kind: "skill_set", setId: target.skill_set, title: newName });
  return ops.renameSet(next, { kind: "config_set", setId: target.config_set, title: newName });
}

function applyReorder(
  build: BuildView,
  ops: SetOps,
  positions: readonly [number, number],
): BuildView {
  const [from, to] = positions;
  const list = manageableLoadouts(build);
  const source = list[from - 1];
  const dest = list[to - 1];
  if (source === undefined || dest === undefined) {
    throw new Error(`loadout at position ${from} or ${to} not found`);
  }
  if (from === to) {
    return build;
  }
  return ops.moveSet(build, "tree_spec", [source.tree_spec, dest.tree_spec]);
}

function applyCopy(
  build: BuildView,
  ops: SetOps,
  edit: Extract<LoadoutEdit, { readonly kind: "copy" }>,
): BuildView {
  const source = requireManageable(build, edit.source_name);
  return applyCustom(build, ops, {
    config_set: source.config_set,
    item_set: source.item_set,
    name: edit.new_name,
    skill_set: source.skill_set,
    tree_spec: source.tree_spec,
  });
}

/** Applies a `LoadoutEdit` in the mock backend. */
function editLoadout(build: BuildView, ops: SetOps, edit: LoadoutEdit): BuildView {
  switch (edit.kind) {
    case "new": {
      return applyCustom(build, ops, {
        config_set: null,
        item_set: null,
        name: edit.name,
        skill_set: null,
        tree_spec: null,
      });
    }
    case "copy": {
      return applyCopy(build, ops, edit);
    }
    case "custom": {
      return applyCustom(build, ops, edit);
    }
    case "rename": {
      return applyRename(build, ops, edit);
    }
    case "delete": {
      return applyDelete(build, ops, edit.loadout_name);
    }
    case "reorder": {
      return applyReorder(build, ops, [edit.from, edit.to]);
    }
    default: {
      return build;
    }
  }
}

export { editLoadout, switchLoadout };
