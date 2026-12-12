import { useCallback, useContext } from "react";
import { ItemCard } from "../../../card/ItemCard";
import { ItemCards } from "../../../card/computed/item-cards";
import type { JSX } from "react";
import { useCrucibleQuery } from "./use-crucible-query";
import { useTextComparisons } from "../../../card/computed/use-item-comparisons";

interface CruciblePreviewProps {
  readonly itemId: number;
  readonly selections: readonly string[];
}

function CruciblePreview({ itemId, selections }: CruciblePreviewProps): JSX.Element | undefined {
  const source = useContext(ItemCards);
  const query = source?.cruciblePreview;
  const load = useCallback(async () => query?.(itemId, selections), [query, itemId, selections]);
  const raw = useCrucibleQuery(load, JSON.stringify([itemId, selections, source?.revision]));
  const diffs = useTextComparisons(raw);
  if (raw === undefined) {
    return undefined;
  }
  return <ItemCard label="Crucible preview" raw={raw} diffs={diffs} />;
}

export { CruciblePreview };
