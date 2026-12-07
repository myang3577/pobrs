// Item text clipboard helpers for the Items tab: the Ctrl/Cmd+C copy target and paste detection.

import { parseItemDisplay } from "../item-display";
import { useEffect } from "react";

interface CopyTarget {
  hovered: string | undefined;
  selected: string | undefined;
}

/**
 * The hovered or selected item of the Items tab. Ctrl/Cmd+C copies its text, like the PoB item
 * lists. Hover handlers in several components write it, and the tab shortcut reads it.
 */
const copyTarget: CopyTarget = { hovered: undefined, selected: undefined };

/** Marks `raw` as the item under the pointer or keyboard focus. */
function setHoveredItemText(raw: string): void {
  copyTarget.hovered = raw;
}

/** Clears the hovered item if it is still `raw`. */
function clearHoveredItemText(raw: string): void {
  if (copyTarget.hovered === raw) {
    copyTarget.hovered = undefined;
  }
}

/** Marks `raw` as the selected item, such as the equipped item in the item editor. */
function setSelectedItemText(raw: string): void {
  copyTarget.selected = raw;
}

/** Clears the selected item if it is still `raw`. */
function clearSelectedItemText(raw: string): void {
  if (copyTarget.selected === raw) {
    copyTarget.selected = undefined;
  }
}

/** Makes `raw` the selected copy target while the calling component shows it. */
function useSelectedItemCopyTarget(raw: string): void {
  useEffect(() => {
    setSelectedItemText(raw);
    return (): void => {
      clearSelectedItemText(raw);
    };
  }, [raw]);
}

/**
 * Clears the hovered item `raw` when the calling component unmounts, because no pointer leave
 * event fires then.
 */
function useHoveredItemCleanup(raw: string | undefined): void {
  useEffect(
    () => (): void => {
      if (raw !== undefined) {
        clearHoveredItemText(raw);
      }
    },
    [raw],
  );
}

/** The text that Ctrl/Cmd+C copies: the hovered item, else the selected item. */
function itemCopyTarget(): string | undefined {
  return copyTarget.hovered ?? copyTarget.selected;
}

const ITEM_HEADER = /^(?:Rarity|Item Class):/mu;
const SECTION_SEPARATOR = /^-{8}$/mu;
const MIN_ITEM_LINES = 2;

/** Whether pasted text looks like Path of Exile item text. */
function looksLikeItemText(text: string): boolean {
  const lines = text
    .trim()
    .split(/\r?\n/u)
    .filter((line) => line.trim() !== "");
  if (lines.length < MIN_ITEM_LINES) {
    return false;
  }
  return ITEM_HEADER.test(text) || SECTION_SEPARATOR.test(text);
}

/** Item text with Windows line endings removed, as the item parser expects. */
function normalizeItemText(text: string): string {
  return text.replaceAll("\r\n", "\n").trim();
}

/** The display name of item text, for status messages. */
function itemDisplayName(raw: string): string {
  const { baseType, name } = parseItemDisplay(raw);
  if (name !== "") {
    return name;
  }
  return baseType ?? "item";
}

/** Writes item text to the system clipboard. Resolves to whether the write succeeded. */
async function writeItemText(raw: string): Promise<boolean> {
  if (typeof navigator.clipboard?.writeText !== "function") {
    return false;
  }
  try {
    await navigator.clipboard.writeText(raw);
    return true;
  } catch {
    return false;
  }
}

export {
  clearHoveredItemText,
  itemCopyTarget,
  itemDisplayName,
  looksLikeItemText,
  normalizeItemText,
  setHoveredItemText,
  useHoveredItemCleanup,
  useSelectedItemCopyTarget,
  writeItemText,
};
