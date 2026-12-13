import type { NodeVariantView } from "../../../backend/types";

const NONE = 0;
const ONE = 1;

/**
 * The label of each variant. Variants with the same name also show their stats, as upstream
 * does (`TreeTab:ModifyVariantPopup`).
 */
function variantLabels(variants: readonly NodeVariantView[]): readonly string[] {
  const counts = new Map<string, number>();
  for (const variant of variants) {
    counts.set(variant.name, (counts.get(variant.name) ?? NONE) + ONE);
  }
  return variants.map((variant) => {
    if ((counts.get(variant.name) ?? NONE) > ONE) {
      return `${variant.name}: ${variant.stats.join("; ")}`;
    }
    return variant.name;
  });
}

export { variantLabels };
