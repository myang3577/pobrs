// DOM events and refs are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect, useEffectEvent, useRef, useSyncExternalStore } from "react";
import type { DatabaseKind } from "./UniqueFilterBar";
import type { Game } from "../../../backend/types";
import type { RefObject } from "react";
import { isModalOpen } from "../../../state/use-history-shortcuts";

const POE2_STACKED_QUERY = "(min-height: 980px)";

function matchPoe2Stacked(): MediaQueryList | undefined {
  if (typeof globalThis.matchMedia !== "function") {
    return undefined;
  }
  return globalThis.matchMedia(POE2_STACKED_QUERY);
}

function subscribePoe2Stacked(onStoreChange: () => void): () => void {
  const media = matchPoe2Stacked();
  media?.addEventListener("change", onStoreChange);
  return () => {
    media?.removeEventListener("change", onStoreChange);
  };
}

function getPoe2StackedSnapshot(): boolean {
  return matchPoe2Stacked()?.matches ?? false;
}

function getServerSnapshot(): boolean {
  return false;
}

/** Whether PoE 2 viewport height >= 980px to stack both databases (`ItemsTab.lua:385`). */
function usePoe2Stacked(enabled: boolean): boolean {
  const tallViewport = useSyncExternalStore(
    subscribePoe2Stacked,
    getPoe2StackedSnapshot,
    getServerSnapshot,
  );
  return enabled && tallViewport;
}

function isFindKey(event: KeyboardEvent): boolean {
  return (
    (event.ctrlKey || event.metaKey) &&
    !event.altKey &&
    !event.shiftKey &&
    event.key.toLowerCase() === "f"
  );
}

type SearchTarget = "Rare" | "Unique";

interface SearchRefs {
  readonly uniqueSearchRef: RefObject<HTMLInputElement | null>;
  readonly rareSearchRef: RefObject<HTMLInputElement | null>;
}

function pickSearchInput(target: SearchTarget, refs: SearchRefs): HTMLInputElement | null {
  if (target === "Rare") {
    return refs.rareSearchRef.current;
  }
  return refs.uniqueSearchRef.current;
}

function focusSearchInput(target: SearchTarget, refs: SearchRefs): boolean {
  const input = pickSearchInput(target, refs);
  if (input === null) {
    return false;
  }
  input.focus();
  input.select();
  return true;
}

function poe2FindTarget(activeDb: DatabaseKind): SearchTarget {
  if (activeDb === "Rare") {
    return "Rare";
  }
  return "Unique";
}

function poe1FindTarget(activeDb: DatabaseKind, refs: SearchRefs): SearchTarget {
  const inUnique = document.activeElement === refs.uniqueSearchRef.current;
  const inRare = document.activeElement === refs.rareSearchRef.current;
  if (inUnique || (!inRare && activeDb === "Rare")) {
    return "Rare";
  }
  return "Unique";
}

interface FindShortcutOptions extends SearchRefs {
  readonly game: Game;
  readonly activeDb: DatabaseKind;
  readonly onSelectDb: (kind: DatabaseKind) => void;
}

function applyFindShortcut(
  options: FindShortcutOptions,
  pendingFocusRef: RefObject<SearchTarget | undefined>,
): void {
  const { activeDb, game, onSelectDb } = options;
  if (game === "poe2") {
    focusSearchInput(poe2FindTarget(activeDb), options);
    return;
  }
  const nextTarget = poe1FindTarget(activeDb, options);
  if (activeDb === nextTarget) {
    focusSearchInput(nextTarget, options);
    return;
  }
  pendingFocusRef.current = nextTarget;
  onSelectDb(nextTarget);
}

/**
 * Upstream Ctrl+F shortcut: PoE 1 toggles between Uniques and Rare Templates search
 * (`ItemsTab.lua:1565-1574`); PoE 2 focuses the active database search (`ItemsTab.lua:1510-1515`).
 */
function useDatabaseFindShortcut(options: FindShortcutOptions): void {
  const { activeDb, rareSearchRef, uniqueSearchRef } = options;
  const pendingFocusRef = useRef<SearchTarget | undefined>(undefined);

  const handleFindKey = useEffectEvent((event: KeyboardEvent): void => {
    if (!isFindKey(event) || isModalOpen()) {
      return;
    }
    event.preventDefault();
    applyFindShortcut(options, pendingFocusRef);
  });

  useEffect(() => {
    document.addEventListener("keydown", handleFindKey);
    return (): void => {
      document.removeEventListener("keydown", handleFindKey);
    };
  }, []);

  useEffect(() => {
    const pending = pendingFocusRef.current;
    if (pending === undefined) {
      return;
    }
    if (focusSearchInput(pending, { rareSearchRef, uniqueSearchRef })) {
      pendingFocusRef.current = undefined;
    }
  }, [activeDb, rareSearchRef, uniqueSearchRef]);
}

export { useDatabaseFindShortcut, usePoe2Stacked };
