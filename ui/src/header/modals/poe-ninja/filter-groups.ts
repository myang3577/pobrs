import type { SimilarBuildFilters } from "../../../shared/poe-ninja/similar-filters";

type FilterKey = keyof SimilarBuildFilters;

interface FilterGroup {
  readonly key: FilterKey;
  readonly title: string;
}

/** The checkbox groups of the dialog, in display order. */
const FILTER_GROUPS: readonly FilterGroup[] = [
  { key: "classes", title: "Class/Ascendancy" },
  { key: "mainSkill", title: "Main skill" },
  { key: "skills", title: "Other skills" },
  { key: "supports", title: "Supports" },
  { key: "keystones", title: "Keystones" },
  { key: "uniques", title: "Unique items" },
];

/** The names of the group `key` of `filters`. */
function groupNames(filters: SimilarBuildFilters, key: FilterKey): readonly string[] {
  if (key !== "mainSkill") {
    return filters[key];
  }
  if (filters.mainSkill === undefined) {
    return [];
  }
  return [filters.mainSkill];
}

/**
 * `selection` with `name` of the group `key` checked or not. The group keeps the order of its
 * candidates in `filters`.
 */
function toggleFilter(
  filters: SimilarBuildFilters,
  selection: SimilarBuildFilters,
  change: { readonly key: FilterKey; readonly name: string; readonly checked: boolean },
): SimilarBuildFilters {
  const { key, name, checked } = change;
  const selected = new Set(groupNames(selection, key));
  const names = groupNames(filters, key).filter((candidate) => {
    if (candidate === name) {
      return checked;
    }
    return selected.has(candidate);
  });
  if (key === "mainSkill") {
    const [mainSkill] = names;
    return { ...selection, mainSkill };
  }
  return { ...selection, [key]: names };
}

export { FILTER_GROUPS, groupNames, toggleFilter };
