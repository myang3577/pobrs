// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { useEffect, useRef, useState } from "react";
import type { ItemDiffPreview } from "../../../backend/types";

type PreviewEquipFn = (slot: string, rawText: string) => Promise<ItemDiffPreview>;

const PREVIEW_DEBOUNCE_MS = 40;
const INITIAL_REQUEST_ID = 0;
const REQUEST_STEP = 1;

interface PreviewEntry {
  readonly key: string;
  readonly preview: ItemDiffPreview | undefined;
}

interface PreviewRequest {
  readonly activeKey: string;
  readonly fn: PreviewEquipFn;
  readonly requestId: number;
  readonly requestIdRef: { readonly current: number };
  readonly setEntry: (entry: PreviewEntry) => void;
  readonly trimmedRaw: string;
  readonly trimmedSlot: string;
}

function buildPreviewKey(
  previewEquipItem: PreviewEquipFn | undefined,
  trimmedSlot: string,
  trimmedRaw: string,
): string {
  if (previewEquipItem === undefined || trimmedSlot === "" || trimmedRaw === "") {
    return "";
  }
  return `${trimmedSlot}\0${trimmedRaw}`;
}

async function runPreviewRequest(request: PreviewRequest): Promise<void> {
  const { activeKey, fn, requestId, requestIdRef, setEntry, trimmedRaw, trimmedSlot } = request;
  try {
    const result = await fn(trimmedSlot, trimmedRaw);
    if (requestIdRef.current === requestId) {
      setEntry({ key: activeKey, preview: result });
    }
  } catch {
    if (requestIdRef.current === requestId) {
      setEntry({ key: activeKey, preview: undefined });
    }
  }
}

/**
 * Debounced non-mutating stat-diff preview for equipping `rawText` into `slot`.
 * Silently returns `undefined` when previewing is disabled, inputs are empty, or game data is not
 * loaded.
 */
function useItemDiffPreview(
  previewEquipItem: PreviewEquipFn | undefined,
  slot: string | undefined,
  rawText: string | undefined,
): ItemDiffPreview | undefined {
  const [entry, setEntry] = useState<PreviewEntry>();
  const requestIdRef = useRef(INITIAL_REQUEST_ID);
  const trimmedSlot = slot?.trim() ?? "";
  const trimmedRaw = rawText?.trim() ?? "";
  const activeKey = buildPreviewKey(previewEquipItem, trimmedSlot, trimmedRaw);

  useEffect(() => {
    if (previewEquipItem === undefined || activeKey === "") {
      return (): void => {
        // Nothing scheduled when previewing is inactive.
      };
    }
    const requestId = requestIdRef.current + REQUEST_STEP;
    requestIdRef.current = requestId;
    const timer = globalThis.setTimeout(() => {
      void runPreviewRequest({
        activeKey,
        fn: previewEquipItem,
        requestId,
        requestIdRef,
        setEntry,
        trimmedRaw,
        trimmedSlot,
      });
    }, PREVIEW_DEBOUNCE_MS);
    return (): void => {
      globalThis.clearTimeout(timer);
    };
  }, [activeKey, previewEquipItem, trimmedRaw, trimmedSlot]);

  if (activeKey === "" || entry?.key !== activeKey) {
    return undefined;
  }
  return entry.preview;
}

export { useItemDiffPreview };
export type { PreviewEquipFn };
