// State hook for the PoE 1 Add Implicit dialog.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AddImplicitRequest,
  ImplicitGroupOption,
  ImplicitModOption,
  ImplicitSourceId,
  ImplicitSourceOptions,
  ItemAffixPreviews,
} from "../../../../../backend/types";
import {
  previewScore,
  sortByPreviewScore,
  useAsyncItemQuery,
  useModPreviewRanking,
} from "../mod-dialog-hooks";
import { useContext, useMemo, useState } from "react";
import { ItemCards } from "../../../card/computed/item-cards";
import type { ModPreviewMap } from "../mod-dialog-hooks";

const FIRST_INDEX = 0;
const EMPTY_GROUPS: readonly ImplicitGroupOption[] = [];
const EMPTY_MODS: readonly ImplicitModOption[] = [];
const EMPTY_SOURCES: readonly ImplicitSourceOptions[] = [];

/**
 * Identifies a group by its first tier, because Vestigial groups of different uniques can share a
 * label.
 */
function implicitGroupKey(group: ImplicitGroupOption): string {
  return group.mods[FIRST_INDEX]?.id ?? group.label;
}

function bestModScore(
  mods: readonly ImplicitModOption[],
  previews: ModPreviewMap,
  changes: ReadonlyMap<string, number | null>,
): number {
  let best = Number.NEGATIVE_INFINITY;
  for (const mod of mods) {
    const score = previewScore(mod.id, previews, changes);
    if (score > best) {
      best = score;
    }
  }
  return best;
}

function sortGroups(
  groups: readonly ImplicitGroupOption[],
  sortStat: string,
  ranking: {
    readonly changes: ReadonlyMap<string, number | null>;
    readonly previews: ModPreviewMap;
  },
): readonly ImplicitGroupOption[] {
  if (sortStat === "") {
    return groups;
  }
  const withSortedMods = groups.map((group) => ({
    ...group,
    mods: sortByPreviewScore({
      items: group.mods,
      scoreOf: (mod) => previewScore(mod.id, ranking.previews, ranking.changes),
      sortStat,
    }),
  }));
  return sortByPreviewScore({
    items: withSortedMods,
    scoreOf: (group) => bestModScore(group.mods, ranking.previews, ranking.changes),
    sortStat,
  });
}

function buildRequest(
  source: ImplicitSourceOptions | undefined,
  selectedMod: ImplicitModOption | undefined,
  customText: string,
): AddImplicitRequest | undefined {
  if (source === undefined) {
    return undefined;
  }
  if (source.id === "custom") {
    const trimmed = customText.trim();
    if (trimmed === "") {
      return undefined;
    }
    return { source: "custom", text: trimmed };
  }
  if (selectedMod === undefined) {
    return undefined;
  }
  return { mod_id: selectedMod.id, source: source.id };
}

function previewIdsFor(
  source: ImplicitSourceOptions | undefined,
  chosen: { readonly groupKey: string; readonly modId: string },
  sortStat: string,
): readonly string[] {
  if (source === undefined || source.id === "custom") {
    return [];
  }
  if (sortStat !== "") {
    return source.groups.flatMap((group) => group.mods.map((mod) => mod.id));
  }
  const group =
    source.groups.find((entry) => implicitGroupKey(entry) === chosen.groupKey) ??
    source.groups[FIRST_INDEX];
  const mod = group?.mods.find((entry) => entry.id === chosen.modId) ?? group?.mods[FIRST_INDEX];
  if (mod === undefined) {
    return [];
  }
  return [mod.id];
}

function resolveImplicitPreview(
  sourceId: ImplicitSourceId | undefined,
  selectedMod: ImplicitModOption | undefined,
  previews: ModPreviewMap,
): string | undefined {
  if (sourceId === "custom" || selectedMod === undefined) {
    return undefined;
  }
  return previews.byKey.get(selectedMod.id) ?? undefined;
}

interface ImplicitDialogState {
  readonly activeGroup: ImplicitGroupOption | undefined;
  readonly activeSource: ImplicitSourceOptions | undefined;
  readonly customText: string;
  readonly error: string;
  readonly groupMods: readonly ImplicitModOption[];
  readonly previewRaw: string | undefined;
  readonly request: AddImplicitRequest | undefined;
  readonly selectedMod: ImplicitModOption | undefined;
  readonly sortStat: string;
  readonly sortedGroups: readonly ImplicitGroupOption[];
  readonly sources: readonly ImplicitSourceOptions[];
  readonly handleSelectGroup: (groupKey: string) => void;
  readonly handleSelectMod: (modId: string) => void;
  readonly handleSelectSource: (id: ImplicitSourceId) => void;
  readonly handleCustomTextChange: (text: string) => void;
  readonly handleSortStatChange: (stat: string) => void;
}

function useImplicitRanking(input: {
  readonly activeSource: ImplicitSourceOptions | undefined;
  readonly chosen: { readonly groupKey: string; readonly modId: string };
  readonly itemId: number;
  readonly sortStat: string;
}): {
  readonly activeGroup: ImplicitGroupOption | undefined;
  readonly error: string;
  readonly groupMods: readonly ImplicitModOption[];
  readonly previewRaw: string | undefined;
  readonly selectedMod: ImplicitModOption | undefined;
  readonly sortedGroups: readonly ImplicitGroupOption[];
} {
  const ctx = useContext(ItemCards);
  const previewIds = useMemo(
    () => previewIdsFor(input.activeSource, input.chosen, input.sortStat),
    [input.activeSource, input.chosen, input.sortStat],
  );
  const sourceId = input.activeSource?.id ?? "custom";
  const fetchPreviews = useMemo(
    () => async (): Promise<ItemAffixPreviews | undefined> =>
      ctx?.implicitModPreviews?.(input.itemId, sourceId, previewIds),
    [ctx, input.itemId, previewIds, sourceId],
  );
  const { previews, changes, error } = useModPreviewRanking({
    cacheKey: JSON.stringify([ctx?.revision, input.itemId, input.activeSource?.id, previewIds]),
    fetchPreviews,
    keys: previewIds,
    sortStat: input.sortStat,
  });
  const sortedGroups = useMemo(
    () =>
      sortGroups(input.activeSource?.groups ?? EMPTY_GROUPS, input.sortStat, { changes, previews }),
    [changes, input.activeSource?.groups, input.sortStat, previews],
  );
  const activeGroup =
    sortedGroups.find((entry) => implicitGroupKey(entry) === input.chosen.groupKey) ??
    sortedGroups[FIRST_INDEX];
  const groupMods = activeGroup?.mods ?? EMPTY_MODS;
  const selectedMod =
    groupMods.find((entry) => entry.id === input.chosen.modId) ?? groupMods[FIRST_INDEX];
  return {
    activeGroup,
    error,
    groupMods,
    previewRaw: resolveImplicitPreview(input.activeSource?.id, selectedMod, previews),
    selectedMod,
    sortedGroups,
  };
}

function useImplicitDialogState(itemId: number): ImplicitDialogState {
  const ctx = useContext(ItemCards);
  const { data: options, error: loadError } = useAsyncItemQuery(itemId, ctx?.itemImplicitOptions);
  const [chosen, setChosen] = useState<{
    readonly customText: string;
    readonly groupKey: string;
    readonly modId: string;
    readonly source: ImplicitSourceId | undefined;
  }>({ customText: "", groupKey: "", modId: "", source: undefined });
  const [sortStat, setSortStat] = useState("");
  const sources = options?.sources ?? EMPTY_SOURCES;
  const activeSource = sources.find((entry) => entry.id === chosen.source) ?? sources[FIRST_INDEX];
  const ranked = useImplicitRanking({ activeSource, chosen, itemId, sortStat });
  return {
    ...ranked,
    activeSource,
    customText: chosen.customText,
    error: loadError || ranked.error,
    handleCustomTextChange: (customText) => {
      setChosen((prev) => ({ ...prev, customText }));
    },
    handleSelectGroup: (groupKey) => {
      setChosen((prev) => ({ ...prev, groupKey, modId: "" }));
    },
    handleSelectMod: (modId) => {
      setChosen((prev) => ({ ...prev, modId }));
    },
    handleSelectSource: (source) => {
      setChosen((prev) => ({ ...prev, groupKey: "", modId: "", source }));
    },
    handleSortStatChange: setSortStat,
    request: buildRequest(activeSource, ranked.selectedMod, chosen.customText),
    sortStat,
    sources,
  };
}

export { implicitGroupKey, useImplicitDialogState };
