// State hook for the PoE 1 Corrupt Item and PoE 2 Corrupted Item dialogs.
/* oxlint-disable unicorn/no-null */

import type {
  CorruptItemRequest,
  CorruptMode,
  CorruptRollRangeLine,
  CorruptSourceOptions,
  ItemCorruptOptions,
} from "../../../../../backend/types";
import { useContext, useEffect, useMemo, useState } from "react";
import { ItemCards } from "../../../card/computed/item-cards";
import { useAsyncItemQuery } from "../mod-dialog-hooks";

const EMPTY_SOURCES: readonly CorruptSourceOptions[] = [];
const EMPTY_ROLLS: readonly CorruptRollRangeLine[] = [];
const FIRST_INDEX = 0;

function resolveActiveSource(
  sources: readonly CorruptSourceOptions[],
  chosen: string,
  defaultSource: string | undefined,
): CorruptSourceOptions | undefined {
  return (
    sources.find((entry) => entry.source === chosen) ??
    sources.find((entry) => entry.source === defaultSource) ??
    sources[FIRST_INDEX]
  );
}

function buildCorruptRequest(input: {
  readonly activeSource: CorruptSourceOptions | undefined;
  readonly mode: CorruptMode;
  readonly options: ItemCorruptOptions | undefined;
  readonly rollValues: Readonly<Record<number, number>>;
  readonly selections: readonly string[];
}): CorruptItemRequest | undefined {
  const { activeSource, mode, options, rollValues, selections } = input;
  if (options === undefined) {
    return undefined;
  }
  if (mode === "roll_ranges") {
    return {
      mode: "roll_ranges",
      roll_ranges: options.roll_ranges.map((line) => ({
        explicit_index: line.explicit_index,
        value: rollValues[line.explicit_index] ?? line.current,
      })),
    };
  }
  const slotCount = activeSource?.slot_count ?? FIRST_INDEX;
  return {
    affix_ids: Array.from({ length: slotCount }, (_u, index) => selections[index] ?? ""),
    mode: "implicits",
    source: activeSource?.source ?? null,
  };
}

function useCorruptPreview(
  itemId: number,
  request: CorruptItemRequest | undefined,
): string | undefined {
  const ctx = useContext(ItemCards);
  const query = ctx?.corruptItemPreview;
  const key = JSON.stringify([ctx?.revision, itemId, request]);
  const [preview, setPreview] = useState<{ readonly key: string; readonly raw: string }>();
  useEffect(() => {
    let active = true;
    async function load(
      run: (id: number, req: CorruptItemRequest) => Promise<string>,
      req: CorruptItemRequest,
    ): Promise<void> {
      try {
        const raw = await run(itemId, req);
        if (active) {
          setPreview({ key, raw });
        }
      } catch {
        // Preview is optional when the backend cannot compute it.
      }
    }
    if (query !== undefined && request !== undefined) {
      void load(query, request);
    }
    return (): void => {
      active = false;
    };
  }, [itemId, key, query, request]);
  if (preview?.key === key) {
    return preview.raw;
  }
  return undefined;
}

interface CorruptDialogState {
  readonly activeSource: CorruptSourceOptions | undefined;
  readonly canRollRanges: boolean;
  readonly error: string;
  readonly mode: CorruptMode;
  readonly previewRaw: string | undefined;
  readonly request: CorruptItemRequest | undefined;
  readonly rollLines: readonly CorruptRollRangeLine[];
  readonly rollValues: Readonly<Record<number, number>>;
  readonly selections: readonly string[];
  readonly sources: readonly CorruptSourceOptions[];
  readonly handleModeChange: (next: CorruptMode) => void;
  readonly handleSelectSource: (next: string) => void;
  readonly handleSelectSlot: (slotIndex: number, affixId: string) => void;
  readonly handleRollValueChange: (explicitIndex: number, value: number) => void;
}

function useCorruptDialogState(itemId: number): CorruptDialogState {
  const ctx = useContext(ItemCards);
  const { data: options, error } = useAsyncItemQuery(itemId, ctx?.itemCorruptOptions);
  const [mode, setMode] = useState<CorruptMode>("implicits");
  const [chosenSource, setChosenSource] = useState("");
  const [selections, setSelections] = useState<readonly string[]>([]);
  const [rollValues, setRollValues] = useState<Readonly<Record<number, number>>>({});
  const sources = options?.sources ?? EMPTY_SOURCES;
  const activeSource = resolveActiveSource(sources, chosenSource, options?.default_source);
  const request = useMemo(
    () => buildCorruptRequest({ activeSource, mode, options, rollValues, selections }),
    [activeSource, mode, options, rollValues, selections],
  );
  return {
    activeSource,
    canRollRanges: options?.can_roll_ranges === true,
    error,
    handleModeChange: setMode,
    handleRollValueChange: (explicitIndex, value) => {
      setRollValues((prev) => ({ ...prev, [explicitIndex]: value }));
    },
    handleSelectSlot: (slotIndex, affixId) => {
      setSelections((prev) => {
        const next = [...prev];
        next[slotIndex] = affixId;
        return next;
      });
    },
    handleSelectSource: (next) => {
      setChosenSource(next);
      setSelections([]);
    },
    mode,
    previewRaw: useCorruptPreview(itemId, request),
    request,
    rollLines: options?.roll_ranges ?? EMPTY_ROLLS,
    rollValues,
    selections,
    sources,
  };
}

export { useCorruptDialogState };
