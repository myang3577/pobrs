// Decides which lines of raw item text the selected variants, version, and groups show.

// Zero counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// The selection is a mutable accumulator that only the item card parser uses.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

const TAG = /\{(?<key>variant|version|group):(?<list>[\d,]+)\}/gu;
const ALT_SLOT = /^(?<verb>Has|Selected) Alt Variant(?<slot>| Two| Three| Four| Five)$/u;
const GROUP_SELECTION = /^(?<group>\d+)\s*=\s*(?<variant>\d+)$/u;

/** The variants, versions, and groups that a line belongs to. Undefined means no such tag. */
interface VariantTags {
  readonly group?: readonly number[];
  readonly variant?: readonly number[];
  readonly version?: readonly number[];
}

/** Variant specs of an item text. */
interface VariantSelection {
  /** Alternate slots that the item has. */
  readonly altSlots: Set<string>;
  readonly altVariants: Map<string, number>;
  readonly groups: Map<number, number>;
  variantCount: number;
  versionCount: number;
  selectedVariant: number | undefined;
  selectedVersion: number | undefined;
}

function newVariantSelection(): VariantSelection {
  return {
    altSlots: new Set(),
    altVariants: new Map(),
    groups: new Map(),
    selectedVariant: undefined,
    selectedVersion: undefined,
    variantCount: 0,
    versionCount: 0,
  };
}

function variantTagsOf(tags: string): VariantTags {
  const found: Record<string, readonly number[]> = {};
  for (const match of tags.matchAll(TAG)) {
    const { key = "", list = "" } = match.groups ?? {};
    found[key] = list.split(",").map(Number);
  }
  return found;
}

function addAltSpec(selection: VariantSelection, key: string, value: string): boolean {
  const match = ALT_SLOT.exec(key)?.groups;
  if (match === undefined) {
    return false;
  }
  const { slot = "", verb } = match;
  if (verb === "Has") {
    selection.altSlots.add(slot);
  } else {
    selection.altVariants.set(slot, Number(value));
  }
  return true;
}

function addGroupSelection(selection: VariantSelection, value: string): void {
  const { group, variant } = GROUP_SELECTION.exec(value.trim())?.groups ?? {};
  if (group !== undefined) {
    selection.groups.set(Number(group), Number(variant));
  }
}

const SPECS: Readonly<Record<string, (selection: VariantSelection, value: string) => void>> = {
  "Selected Variant": (selection, value) => {
    selection.selectedVariant = Number(value) || undefined;
  },
  "Selected Variant Group": addGroupSelection,
  "Selected Version": (selection, value) => {
    selection.selectedVersion = Number(value) || undefined;
  },
  Variant: (selection) => {
    selection.variantCount += 1;
  },
  Version: (selection) => {
    selection.versionCount += 1;
  },
};

/** Reads a `Key: value` line. Returns false when the line is not about variants. */
function addVariantSpec(selection: VariantSelection, key: string, value: string): boolean {
  const spec = SPECS[key];
  if (spec === undefined) {
    return addAltSpec(selection, key, value);
  }
  spec(selection, value);
  return true;
}

function inVersion(selection: VariantSelection, tags: VariantTags): boolean {
  // PoB selects the last version when the text does not name one.
  return tags.version?.includes(selection.selectedVersion ?? selection.versionCount) ?? true;
}

/** The variant of each group. A group without a selection gets its first free variant. */
function groupVariants(
  selection: VariantSelection,
  lines: readonly VariantTags[],
): ReadonlyMap<number, number> {
  const chosen = new Map(selection.groups);
  const tagged = lines.filter((tags) => inVersion(selection, tags));
  const ids = [...new Set(tagged.flatMap((tags) => tags.group ?? []))];
  for (const group of ids.toSorted((left, right) => left - right)) {
    if (!chosen.has(group)) {
      const used = new Set(chosen.values());
      const free = tagged
        .filter((tags) => tags.group?.includes(group) === true)
        .flatMap((tags) => tags.variant ?? [])
        .toSorted((left, right) => left - right)
        .find((variant) => !used.has(variant));
      if (free !== undefined) {
        chosen.set(group, free);
      }
    }
  }
  return chosen;
}

/** The variants that show a line without a group. */
function selectedVariants(selection: VariantSelection, grouped: boolean): readonly number[] {
  const primary = selection.selectedVariant ?? selection.variantCount;
  if (grouped) {
    return [];
  }
  if (selection.versionCount > 0) {
    return [primary];
  }
  const alts = [...selection.altSlots].map(
    (slot) => selection.altVariants.get(slot) ?? selection.variantCount,
  );
  return [primary, ...alts];
}

/** The lines that the selection shows. */
function shownLines<Line extends { readonly tags: VariantTags }>(
  selection: VariantSelection,
  lines: readonly Line[],
): readonly Line[] {
  const groups = groupVariants(
    selection,
    lines.map((line) => line.tags),
  );
  const variants = selectedVariants(selection, groups.size > 0);
  return lines.filter(({ tags }) => {
    if (!inVersion(selection, tags)) {
      return false;
    }
    if (tags.group !== undefined) {
      return tags.group.some((group) => tags.variant?.includes(groups.get(group) ?? 0) === true);
    }
    if (tags.variant === undefined || selection.variantCount === 0) {
      return true;
    }
    return tags.variant.some((variant) => variants.includes(variant));
  });
}

export { addVariantSpec, newVariantSelection, shownLines, variantTagsOf };
export type { VariantSelection, VariantTags };
