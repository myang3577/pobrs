import type { GemColor, GemOption } from "../../backend/types";

type GemKind = "active" | "all" | "support";
type ColorFilter = GemColor | "all";

interface GemFilter {
  readonly query: string;
  readonly kind: GemKind;
  readonly color: ColorFilter;
}

const KIND_FILTERS: readonly GemKind[] = ["all", "active", "support"];

/** Gem colors that a user can filter by. Gems without a highest requirement have no filter. */
const COLOR_FILTERS: readonly ColorFilter[] = ["all", "str", "dex", "int"];

/** Text of a filter value in a list box. */
function filterLabel(value: ColorFilter | GemKind): string {
  const labels: Readonly<Record<ColorFilter | GemKind, string>> = {
    active: "Active",
    all: "All",
    dex: "Dex",
    int: "Int",
    none: "None",
    str: "Str",
    support: "Support",
  };
  return labels[value];
}

/** The gems whose name or a tag contains the query, of the kind and color of the filter. */
function filterGems(gems: readonly GemOption[], filter: GemFilter): readonly GemOption[] {
  const needle = filter.query.trim().toLowerCase();
  return gems.filter(
    (gem) =>
      (filter.kind === "all" || gem.is_support === (filter.kind === "support")) &&
      (filter.color === "all" || gem.color === filter.color) &&
      (needle === "" ||
        gem.name.toLowerCase().includes(needle) ||
        gem.tags.some((tag) => tag.toLowerCase().includes(needle))),
  );
}

export { COLOR_FILTERS, KIND_FILTERS, filterGems, filterLabel };
export type { GemFilter };
