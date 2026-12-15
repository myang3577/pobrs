// State hook for the PoE 1 Enchant Item dialog.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  EnchantmentSkillGroup,
  EnchantmentSourceEntry,
  ItemAffixPreviews,
  ItemEnchantmentCatalog,
} from "../../../../../backend/types";
import {
  previewScore,
  sortByPreviewScore,
  useAsyncItemQuery,
  useModPreviewRanking,
} from "../mod-dialog-hooks";
import { useContext, useMemo, useState } from "react";
import { ItemCards } from "../../../card/computed/item-cards";

const NONE = 0;
const FIRST_INDEX = 0;
const EMPTY_LINES: readonly string[] = [];
const EMPTY_SKILLS: readonly EnchantmentSkillGroup[] = [];

function visibleSkills(
  skills: readonly EnchantmentSkillGroup[],
  allSkills: boolean,
): readonly EnchantmentSkillGroup[] {
  const used = skills.filter((entry) => entry.used_in_build);
  if (allSkills || used.length === NONE) {
    return skills;
  }
  return used;
}

function activeSourcesFor(
  catalog: ItemEnchantmentCatalog | undefined,
  activeSkill: EnchantmentSkillGroup | undefined,
): readonly EnchantmentSourceEntry[] {
  if (catalog === undefined) {
    return [];
  }
  if (catalog.skills.length > NONE) {
    return activeSkill?.sources ?? [];
  }
  return catalog.sources;
}

function pickLine(lines: readonly string[], chosen: string): string {
  if (lines.includes(chosen)) {
    return chosen;
  }
  return lines[FIRST_INDEX] ?? "";
}

function previewTargetsFor(
  rawLines: readonly string[],
  chosenLine: string,
  sortStat: string,
): readonly string[] {
  if (sortStat !== "") {
    return rawLines;
  }
  const current = pickLine(rawLines, chosenLine);
  if (current === "") {
    return EMPTY_LINES;
  }
  return [current];
}

interface EnchantSelectionState {
  readonly activeSkill: EnchantmentSkillGroup | undefined;
  readonly activeSource: EnchantmentSourceEntry | undefined;
  readonly effectiveAllSkills: boolean;
  readonly hasSkills: boolean;
  readonly hasUsedSkills: boolean;
  readonly skills: readonly EnchantmentSkillGroup[];
  readonly sources: readonly EnchantmentSourceEntry[];
}

function deriveSelection(
  catalog: ItemEnchantmentCatalog | undefined,
  chosen: { readonly allSkills: boolean; readonly skill: string; readonly source: string },
): EnchantSelectionState {
  const allCatalogSkills = catalog?.skills ?? EMPTY_SKILLS;
  const hasUsedSkills = allCatalogSkills.some((entry) => entry.used_in_build);
  const effectiveAllSkills = !hasUsedSkills || chosen.allSkills;
  const skills = visibleSkills(allCatalogSkills, effectiveAllSkills);
  const activeSkill = skills.find((entry) => entry.skill === chosen.skill) ?? skills[FIRST_INDEX];
  const sources = activeSourcesFor(catalog, activeSkill);
  const activeSource =
    sources.find((entry) => entry.source_id === chosen.source) ?? sources[FIRST_INDEX];
  return {
    activeSkill,
    activeSource,
    effectiveAllSkills,
    hasSkills: allCatalogSkills.length > NONE,
    hasUsedSkills,
    skills,
    sources,
  };
}

interface EnchantDialogState extends EnchantSelectionState {
  readonly error: string;
  readonly previewRaw: string | undefined;
  readonly selectedLine: string;
  readonly sortStat: string;
  readonly sortedLines: readonly string[];
  readonly handleSelectLine: (line: string) => void;
  readonly handleSelectSkill: (skill: string) => void;
  readonly handleSelectSource: (source: string) => void;
  readonly handleToggleAllSkills: (checked: boolean) => void;
  readonly handleSortStatChange: (stat: string) => void;
}

function useEnchantRanking(input: {
  readonly chosenLine: string;
  readonly itemId: number;
  readonly rawLines: readonly string[];
  readonly slot: number;
  readonly sortStat: string;
}): {
  readonly error: string;
  readonly previewRaw: string | undefined;
  readonly selectedLine: string;
  readonly sortedLines: readonly string[];
} {
  const ctx = useContext(ItemCards);
  const previewTargets = useMemo(
    () => previewTargetsFor(input.rawLines, input.chosenLine, input.sortStat),
    [input.chosenLine, input.rawLines, input.sortStat],
  );
  const query = ctx?.enchantItemPreviews;
  const fetchPreviews = useMemo(
    () => async (): Promise<ItemAffixPreviews | undefined> =>
      query?.(input.itemId, input.slot, previewTargets),
    [input.itemId, input.slot, previewTargets, query],
  );
  const { previews, changes, error } = useModPreviewRanking({
    cacheKey: JSON.stringify([ctx?.revision, input.itemId, input.slot, previewTargets]),
    fetchPreviews,
    keys: previewTargets,
    sortStat: input.sortStat,
  });
  const sortedLines = useMemo(
    () =>
      sortByPreviewScore({
        items: input.rawLines,
        scoreOf: (line) => previewScore(line, previews, changes),
        sortStat: input.sortStat,
      }),
    [changes, input.rawLines, input.sortStat, previews],
  );
  const selectedLine = pickLine(sortedLines, input.chosenLine);
  return {
    error,
    previewRaw: previews.byKey.get(selectedLine) ?? undefined,
    selectedLine,
    sortedLines,
  };
}

function useEnchantDialogState(itemId: number, slot: number): EnchantDialogState {
  const ctx = useContext(ItemCards);
  const { data: catalog, error: loadError } = useAsyncItemQuery(itemId, ctx?.itemEnchantments);
  const [chosen, setChosen] = useState({ allSkills: false, line: "", skill: "", source: "" });
  const [sortStat, setSortStat] = useState("");
  const selection = useMemo(() => deriveSelection(catalog, chosen), [catalog, chosen]);
  const ranked = useEnchantRanking({
    chosenLine: chosen.line,
    itemId,
    rawLines: selection.activeSource?.lines ?? EMPTY_LINES,
    slot,
    sortStat,
  });
  return {
    ...selection,
    ...ranked,
    error: loadError || ranked.error,
    handleSelectLine: (line) => {
      setChosen((prev) => ({ ...prev, line }));
    },
    handleSelectSkill: (skill) => {
      setChosen((prev) => ({ ...prev, line: "", skill, source: "" }));
    },
    handleSelectSource: (source) => {
      setChosen((prev) => ({ ...prev, line: "", source }));
    },
    handleSortStatChange: setSortStat,
    handleToggleAllSkills: (allSkills) => {
      setChosen({ allSkills, line: "", skill: "", source: "" });
    },
    sortStat,
  };
}

export { useEnchantDialogState };
