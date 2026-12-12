// IPC payloads are read-only data; the rule still flags them.

// A null slot compares each slot.
/* oxlint-disable unicorn/no-null */

import type { ComparedItem, ItemComparison } from "../../../../backend/types";
import { useContext, useEffect, useEffectEvent, useState } from "react";
import { ItemCards } from "./item-cards";
import type { ItemSlotDiff } from "../slot-diff";
import { comparisonSections } from "../slot-diff";
import { useShowDiffs } from "../../../../shared/diff-visibility/diff-visibility";

interface Comparisons {
  readonly key: string;
  readonly sections: readonly ItemSlotDiff[];
}

type CompareFn = (item: ComparedItem, slot: string | null) => Promise<readonly ItemComparison[]>;

const COMPARE_DELAY_MS = 150;
const NO_SECTIONS: readonly ItemSlotDiff[] = [];

async function loadSections(
  compareItem: CompareFn,
  item: ComparedItem,
  slot: string | null,
): Promise<readonly ItemSlotDiff[]> {
  try {
    return comparisonSections(await compareItem(item, slot));
  } catch {
    return NO_SECTIONS;
  }
}

function comparisonKey(
  item: ComparedItem | undefined,
  slot: string | null,
  revision: number | undefined,
): string {
  if (item === undefined || revision === undefined) {
    return "";
  }
  return JSON.stringify([item, slot, revision]);
}

/**
 * Stat changes of equipping, removing, or activating `item` in each place that it fits, or only
 * in `slot`. Empty while the backend calculates them and while the user hides stat changes.
 */
function useItemComparisons(
  item: ComparedItem | undefined,
  slot: string | null = null,
): readonly ItemSlotDiff[] {
  const source = useContext(ItemCards);
  const showDiffs = useShowDiffs();
  const [comparisons, setComparisons] = useState<Comparisons>();
  const key = comparisonKey(item, slot, source?.revision);
  const load = useEffectEvent(async (): Promise<readonly ItemSlotDiff[]> => {
    if (item === undefined || source === undefined) {
      return NO_SECTIONS;
    }
    return loadSections(source.compareItem, item, slot);
  });
  useEffect(() => {
    let active = true;
    async function update(): Promise<void> {
      const sections = await load();
      if (active) {
        setComparisons({ key, sections });
      }
    }
    const timer = globalThis.setTimeout(() => {
      if (key !== "" && showDiffs) {
        void update();
      }
    }, COMPARE_DELAY_MS);
    return (): void => {
      active = false;
      globalThis.clearTimeout(timer);
    };
  }, [key, showDiffs]);
  if (!showDiffs || key === "" || comparisons?.key !== key) {
    return NO_SECTIONS;
  }
  return comparisons.sections;
}

function textItem(text: string | undefined): ComparedItem | undefined {
  if (text === undefined) {
    return undefined;
  }
  return { text };
}

/** {@link useItemComparisons} of the text of an item that is not in the build. */
function useTextComparisons(
  text: string | undefined,
  slot: string | null = null,
): readonly ItemSlotDiff[] {
  return useItemComparisons(textItem(text), slot);
}

export { useItemComparisons, useTextComparisons };
