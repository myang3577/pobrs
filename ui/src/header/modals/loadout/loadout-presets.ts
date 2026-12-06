// Named loadout presets of a build, kept in the local storage of the browser or web view.

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import type { BuildView, LoadoutSelection } from "../../../backend/types";
import { useState } from "react";

/** Active set IDs for each set kind. Unlike a `LoadoutSelection`, every kind has a value. */
interface LoadoutSets {
  readonly tree_spec: number;
  readonly item_set: number;
  readonly skill_set: number;
  readonly config_set: number;
}

interface LoadoutPreset extends LoadoutSets {
  readonly name: string;
}

type LoadoutKey = keyof LoadoutSets;

const LOADOUT_KEYS: readonly LoadoutKey[] = ["tree_spec", "item_set", "skill_set", "config_set"];
const MIN_SET_ID = 1;
const STORAGE_PREFIX = "pobrs.loadoutPresets";
const LEGACY_UNNAMED_KEY = "Untitled";
const UNSAVED_SEGMENT = "unsaved";
const SAVED_PREFIX = "saved.";

/** Storage key of the presets of a build, separating saved names from unsaved builds. */
function presetStorageKey(build: BuildView): string {
  if (build.active_build_name === null) {
    return `${STORAGE_PREFIX}.${build.game}.${UNSAVED_SEGMENT}`;
  }
  return `${STORAGE_PREFIX}.${build.game}.${SAVED_PREFIX}${build.active_build_name}`;
}

/** Legacy storage key for a named saved build before saved and unsaved namespaces split. */
function legacyPresetStorageKey(build: BuildView): string | null {
  const name = build.active_build_name;
  if (
    name === null ||
    name === LEGACY_UNNAMED_KEY ||
    name === UNSAVED_SEGMENT ||
    name.startsWith(SAVED_PREFIX)
  ) {
    return null;
  }
  return `${STORAGE_PREFIX}.${build.game}.${name}`;
}

function activeSets(build: BuildView): LoadoutSets {
  return {
    config_set: build.active_config_set,
    item_set: build.active_item_set,
    skill_set: build.active_skill_set,
    tree_spec: build.active_spec,
  };
}

/** Strips any extra fields (such as a preset `name`) down to the four set IDs. */
function pickSets(sets: LoadoutSets): LoadoutSets {
  return {
    config_set: sets.config_set,
    item_set: sets.item_set,
    skill_set: sets.skill_set,
    tree_spec: sets.tree_spec,
  };
}

/** The sets of a kind in the build, as `[id, title]` options. */
function setsOf(build: BuildView, key: LoadoutKey): BuildView["tree_specs"] {
  const lists: Readonly<Record<LoadoutKey, BuildView["tree_specs"]>> = {
    config_set: build.config_sets,
    item_set: build.item_sets,
    skill_set: build.skill_sets,
    tree_spec: build.tree_specs,
  };
  return lists[key];
}

/** Replaces any set ID in `draft` that no longer exists in `build` with the active set ID. */
function reconcileDraft(build: BuildView, draft: LoadoutSets): LoadoutSets {
  const active = activeSets(build);
  function clamp(key: LoadoutKey): number {
    if (setsOf(build, key).some((set) => set.id === draft[key])) {
      return draft[key];
    }
    return active[key];
  }
  return {
    config_set: clamp("config_set"),
    item_set: clamp("item_set"),
    skill_set: clamp("skill_set"),
    tree_spec: clamp("tree_spec"),
  };
}

/** Whether every set of the preset exists in the build. */
function presetFits(build: BuildView, sets: LoadoutSets): boolean {
  return LOADOUT_KEYS.every((key) => setsOf(build, key).some((set) => set.id === sets[key]));
}

/** The selection that changes the active sets to `sets`. `null` keeps a set that is active. */
function selectionTo(build: BuildView, sets: LoadoutSets): LoadoutSelection {
  const active = activeSets(build);
  function pick(key: LoadoutKey): number | null {
    if (sets[key] === active[key]) {
      return null;
    }
    return sets[key];
  }
  return {
    config_set: pick("config_set"),
    item_set: pick("item_set"),
    skill_set: pick("skill_set"),
    tree_spec: pick("tree_spec"),
  };
}

function changesAnything(selection: LoadoutSelection): boolean {
  return LOADOUT_KEYS.some((key) => selection[key] !== null);
}

function isPositiveInt(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= MIN_SET_ID;
}

function isPreset(value: unknown): value is LoadoutPreset {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const name: unknown = Reflect.get(value, "name");
  return (
    typeof name === "string" &&
    name.trim() !== "" &&
    LOADOUT_KEYS.every((key) => isPositiveInt(Reflect.get(value, key)))
  );
}

function deduplicatePresets(entries: readonly unknown[]): readonly LoadoutPreset[] {
  const seen = new Set<string>();
  const valid: LoadoutPreset[] = [];
  for (const entry of entries) {
    if (isPreset(entry)) {
      const trimmed = entry.name.trim();
      if (!seen.has(trimmed)) {
        seen.add(trimmed);
        valid.push({ ...pickSets(entry), name: trimmed });
      }
    }
  }
  return valid;
}

/** Stores the presets. Returns `false` when the storage is full or not available. */
function writePresets(key: string, presets: readonly LoadoutPreset[]): boolean {
  try {
    localStorage.setItem(key, JSON.stringify(presets));
    return true;
  } catch {
    return false;
  }
}

function parsePresetList(raw: string): readonly LoadoutPreset[] {
  const parsed: unknown = JSON.parse(raw);
  if (!Array.isArray(parsed)) {
    return [];
  }
  return deduplicatePresets(parsed);
}

function readLegacyPresets(key: string, legacyKey: string): readonly LoadoutPreset[] {
  const legacyRaw = localStorage.getItem(legacyKey);
  if (legacyRaw === null) {
    return [];
  }
  const migrated = parsePresetList(legacyRaw);
  const [first] = migrated;
  if (first !== undefined && writePresets(key, migrated)) {
    localStorage.removeItem(legacyKey);
  }
  return migrated;
}

/** The saved presets. Malformed entries are dropped and duplicate names keep the first entry. */
function readPresets(key: string, legacyKey: string | null): readonly LoadoutPreset[] {
  try {
    const raw = localStorage.getItem(key);
    if (raw !== null) {
      return parsePresetList(raw);
    }
    if (legacyKey === null) {
      return [];
    }
    return readLegacyPresets(key, legacyKey);
  } catch {
    return [];
  }
}

interface StoredPresets {
  readonly key: string;
  readonly presets: readonly LoadoutPreset[];
}

interface LoadoutPresets {
  readonly presets: readonly LoadoutPreset[];
  /** Saves `sets` as the preset `name`, replacing a preset of that name. */
  readonly save: (name: string, sets: LoadoutSets) => boolean;
  readonly remove: (name: string) => boolean;
}

/** The presets stored under `key`. A change of `key` reads the presets of the other build once. */
function useLoadoutPresets(key: string, legacyKey: string | null): LoadoutPresets {
  const [stored, setStored] = useState<StoredPresets>(() => ({
    key,
    presets: readPresets(key, legacyKey),
  }));
  let { presets } = stored;
  if (stored.key !== key) {
    presets = readPresets(key, legacyKey);
    setStored({ key, presets });
  }
  function store(next: readonly LoadoutPreset[]): boolean {
    if (!writePresets(key, next)) {
      return false;
    }
    setStored({ key, presets: next });
    return true;
  }
  return {
    presets,
    remove: (name) => store(presets.filter((preset) => preset.name !== name)),
    save: (name, sets) => {
      const trimmed = name.trim();
      if (trimmed === "") {
        return false;
      }
      return store(
        [
          ...presets.filter((preset) => preset.name !== trimmed),
          { ...pickSets(sets), name: trimmed },
        ].toSorted((left, right) => left.name.localeCompare(right.name)),
      );
    },
  };
}

export {
  LOADOUT_KEYS,
  activeSets,
  changesAnything,
  legacyPresetStorageKey,
  pickSets,
  presetFits,
  presetStorageKey,
  reconcileDraft,
  selectionTo,
  setsOf,
  useLoadoutPresets,
};
export type { LoadoutKey, LoadoutPreset, LoadoutSets };
