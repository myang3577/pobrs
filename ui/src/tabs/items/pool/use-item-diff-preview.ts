// ReadonlyMap is a built-in read-only collection; oxlint's parameter rule still flags it.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { equipDiffSections, equippedTitlesBySlot } from "../card/slot-diff";
import { useEffect, useRef, useState } from "react";
import type { ItemDiffPreview } from "../../../backend/types";
import type { ItemSlotDiff } from "../card/slot-diff";
import { useShowDiffs } from "../../../shared/diff-visibility/diff-visibility";

type PreviewEquipFn = (slot: string, rawText: string) => Promise<ItemDiffPreview>;

interface ItemPreviewTargets {
  readonly rawText: string | undefined;
  readonly revision: number | string;
  /** Slots to compare, in display order. */
  readonly slots: readonly string[];
  /** Titles of the equipped items by slot, for `(replacing …)` headings. */
  readonly replaced?: ReadonlyMap<string, string> | undefined;
  /** Equipped items used to derive `(replacing …)` headings when `replaced` is omitted. */
  readonly items?: readonly { readonly slot: string; readonly title: string }[] | undefined;
}

const PREVIEW_DEBOUNCE_MS = 150;
const INITIAL_REQUEST_ID = 0;
const REQUEST_STEP = 1;
// Slot names never contain control characters, so the key can join and split them safely.
const SLOT_SEPARATOR = "\u0001";
const NO_PREVIEWS: readonly ItemDiffPreview[] = [];

interface PreviewEntry {
  readonly key: string;
  readonly previews: readonly ItemDiffPreview[];
}

interface PreviewRequest {
  readonly activeKey: string;
  readonly fn: PreviewEquipFn;
  readonly requestId: number;
  readonly requestIdRef: { readonly current: number };
  readonly setEntry: (entry: PreviewEntry) => void;
  readonly trimmedRaw: string;
  readonly slots: readonly string[];
}

function buildPreviewKey(
  previewEquipItem: PreviewEquipFn | undefined,
  target: {
    readonly revision: number | string;
    readonly trimmedRaw: string;
    readonly slotKey: string;
  },
): string {
  if (previewEquipItem === undefined || target.slotKey === "" || target.trimmedRaw === "") {
    return "";
  }
  return `${target.revision}\0${target.slotKey}\0${target.trimmedRaw}`;
}

async function previewOrUndefined(
  fn: PreviewEquipFn,
  slot: string,
  rawText: string,
): Promise<ItemDiffPreview | undefined> {
  try {
    return await fn(slot, rawText);
  } catch {
    return undefined;
  }
}

async function runPreviewRequest(request: PreviewRequest): Promise<void> {
  const { activeKey, fn, requestId, requestIdRef, setEntry, slots, trimmedRaw } = request;
  const results = await Promise.all(
    slots.map(async (slot) => previewOrUndefined(fn, slot, trimmedRaw)),
  );
  if (requestIdRef.current === requestId) {
    const previews = results.filter((preview) => preview !== undefined);
    setEntry({ key: activeKey, previews });
  }
}

function slotKeyOf(slots: readonly string[]): string {
  return slots
    .map((slot) => slot.trim())
    .filter((slot) => slot !== "")
    .join(SLOT_SEPARATOR);
}

function activePreviewFn(
  showDiffs: boolean,
  previewEquipItem: PreviewEquipFn | undefined,
): PreviewEquipFn | undefined {
  if (!showDiffs) {
    return undefined;
  }
  return previewEquipItem;
}

/**
 * Debounced non-mutating stat-diff previews for applying `rawText` to each slot of `slots`.
 * Invalidates immediately when `revision` changes (weapon swap, item set switch, flask toggle,
 * jewel edit/delete, or undo/redo) and drops slots whose preview fails. Returns an empty list
 * when previewing is disabled, inputs are empty, or the response is stale.
 */
function useItemDiffPreviews(
  previewEquipItem: PreviewEquipFn | undefined,
  target: ItemPreviewTargets,
): readonly ItemDiffPreview[] {
  const activePreview = activePreviewFn(useShowDiffs(), previewEquipItem);
  const [entry, setEntry] = useState<PreviewEntry>();
  const requestIdRef = useRef(INITIAL_REQUEST_ID);
  const slotKey = slotKeyOf(target.slots);
  const trimmedRaw = target.rawText?.trim() ?? "";
  const activeKey = buildPreviewKey(activePreview, {
    revision: target.revision,
    slotKey,
    trimmedRaw,
  });

  useEffect(() => {
    const requestId = requestIdRef.current + REQUEST_STEP;
    requestIdRef.current = requestId;
    if (activePreview === undefined || activeKey === "") {
      return (): void => {
        // Nothing scheduled when previewing is inactive.
      };
    }
    const timer = globalThis.setTimeout(() => {
      void runPreviewRequest({
        activeKey,
        fn: activePreview,
        requestId,
        requestIdRef,
        setEntry,
        slots: slotKey.split(SLOT_SEPARATOR),
        trimmedRaw,
      });
    }, PREVIEW_DEBOUNCE_MS);
    return (): void => {
      globalThis.clearTimeout(timer);
      requestIdRef.current += REQUEST_STEP;
    };
  }, [activeKey, activePreview, slotKey, trimmedRaw]);

  if (activeKey === "" || entry?.key !== activeKey) {
    return NO_PREVIEWS;
  }
  return entry.previews;
}

/** {@link useItemDiffPreviews} as `Equip in <slot> (replacing <item>)` diff sections. */
function useItemDiffSections(
  previewEquipItem: PreviewEquipFn | undefined,
  target: ItemPreviewTargets,
): readonly ItemSlotDiff[] {
  const replaced = target.replaced ?? equippedTitlesBySlot(target.items);
  return equipDiffSections(useItemDiffPreviews(previewEquipItem, target), replaced);
}

export { useItemDiffPreviews, useItemDiffSections };
export type { PreviewEquipFn };
