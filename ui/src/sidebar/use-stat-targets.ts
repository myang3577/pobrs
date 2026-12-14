// DOM nodes and events are mutable browser types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useCallback, useEffect, useState } from "react";
import type { RefObject } from "react";

/** Gap between the sidebar edge and the breakdown. */
const POPOVER_GAP_PX = 8;

/** The window position of the breakdown: beside the sidebar, level with the row. */
interface PopoverAnchor {
  readonly left: number;
  readonly top: number;
}

/** The stat list and the breakdown beside it. */
interface BreakdownRefs {
  readonly sidebarRef: RefObject<HTMLElement | null>;
  readonly popoverRef: RefObject<HTMLElement | null>;
}

/** A stat row of the sidebar with a breakdown. */
interface StatTarget {
  readonly anchor: PopoverAnchor;
  readonly row: Element;
  /** Breakdown key, for example `Life` or `Minion.Life`. */
  readonly key: string;
}

/** The stat row with a breakdown that contains the target. */
function statRowOf(target: EventTarget | null): { row: Element; key: string } | undefined {
  if (!(target instanceof Element)) {
    return undefined;
  }
  const row = target.closest<HTMLElement>(".stat-row[data-breakdown]");
  const key = row?.dataset["breakdown"];
  if (row === null || key === undefined) {
    return undefined;
  }
  return { key, row };
}

function anchorOf(row: Element, sidebar: Element): PopoverAnchor {
  return {
    left: sidebar.getBoundingClientRect().right + POPOVER_GAP_PX,
    top: row.getBoundingClientRect().top,
  };
}

function targetOf(event: Event, sidebar: Element): StatTarget | undefined {
  const found = statRowOf(event.target);
  if (found === undefined) {
    return undefined;
  }
  return { ...found, anchor: anchorOf(found.row, sidebar) };
}

/** The row under the pointer. The hover of the same row keeps its anchor. */
function nextHover(
  prev: StatTarget | undefined,
  next: StatTarget | undefined,
): StatTarget | undefined {
  if (next !== undefined && prev?.row === next.row) {
    return prev;
  }
  return next;
}

interface TargetState {
  readonly hovered: StatTarget | undefined;
  readonly pinned: StatTarget | undefined;
}

const EMPTY_TARGETS: TargetState = { hovered: undefined, pinned: undefined };

/** A click pins the breakdown of a row, and a click while one is pinned clears it and the hover. */
function togglePin(prev: TargetState, next: StatTarget | undefined): TargetState {
  if (prev.pinned !== undefined) {
    return EMPTY_TARGETS;
  }
  return { hovered: prev.hovered, pinned: next };
}

function updateHover(prev: TargetState, next: StatTarget | undefined): TargetState {
  const hovered = nextHover(prev.hovered, next);
  if (hovered === prev.hovered) {
    return prev;
  }
  return { ...prev, hovered };
}

interface SidebarTargets {
  readonly hovered: StatTarget | undefined;
  readonly pinned: StatTarget | undefined;
  /** Clears only the pinned target, keeping any active hover. */
  readonly clearPin: () => void;
  /** Clears both the pinned and hovered targets, dismissing the breakdown completely. */
  readonly unpin: () => void;
}

interface SidebarListeners {
  readonly onHover: (event: Event) => void;
  readonly onHoverEnd: () => void;
  readonly onClick: (event: Event) => void;
}

function bindSidebarListeners(container: HTMLElement, listeners: SidebarListeners): () => void {
  const { onClick, onHover, onHoverEnd } = listeners;
  container.addEventListener("mouseover", onHover);
  container.addEventListener("focusin", onHover);
  container.addEventListener("mouseleave", onHoverEnd);
  container.addEventListener("focusout", onHoverEnd);
  container.addEventListener("scroll", onHoverEnd);
  container.addEventListener("click", onClick);
  globalThis.addEventListener("blur", onHoverEnd);
  return (): void => {
    container.removeEventListener("mouseover", onHover);
    container.removeEventListener("focusin", onHover);
    container.removeEventListener("mouseleave", onHoverEnd);
    container.removeEventListener("focusout", onHoverEnd);
    container.removeEventListener("scroll", onHoverEnd);
    container.removeEventListener("click", onClick);
    globalThis.removeEventListener("blur", onHoverEnd);
  };
}

/**
 * The hovered and the pinned stat rows of the sidebar. A click on a row pins its breakdown, and a
 * click while a breakdown is pinned clears it, as upstream's `SetDisplayStat`.
 */
function clearPinned(prev: TargetState): TargetState {
  if (prev.pinned === undefined) {
    return prev;
  }
  return { ...prev, pinned: undefined };
}

function clearHovered(prev: TargetState): TargetState {
  if (prev.hovered === undefined) {
    return prev;
  }
  return { ...prev, hovered: undefined };
}

function useStatTargets(sidebarRef: RefObject<HTMLElement | null>): SidebarTargets {
  const [targets, setTargets] = useState<TargetState>(EMPTY_TARGETS);
  const clearPin = useCallback(() => {
    setTargets(clearPinned);
  }, []);
  const unpin = useCallback(() => {
    setTargets(EMPTY_TARGETS);
  }, []);
  useEffect(() => {
    const sidebar = sidebarRef.current;
    if (sidebar === null) {
      return unpin;
    }
    const container = sidebar;
    return bindSidebarListeners(container, {
      onClick: (event) => {
        const target = targetOf(event, container);
        setTargets((prev) => togglePin(prev, target));
      },
      onHover: (event) => {
        const target = targetOf(event, container);
        setTargets((prev) => updateHover(prev, target));
      },
      onHoverEnd: () => {
        setTargets(clearHovered);
      },
    });
  }, [sidebarRef, unpin]);
  return { clearPin, hovered: targets.hovered, pinned: targets.pinned, unpin };
}

/**
 * Clears the pinned breakdown on a click outside the breakdown and the sidebar, which handles its
 * own clicks, or on Escape.
 */
function useUnpinOutside(
  pinned: boolean,
  unpin: () => void,
  { sidebarRef, popoverRef }: BreakdownRefs,
): void {
  useEffect(() => {
    const refs = [sidebarRef, popoverRef];
    if (!pinned) {
      return (): void => {
        // Nothing to clear.
      };
    }
    function onPointerDown(event: PointerEvent): void {
      const { target } = event;
      const inside = refs.some(
        (ref) => target instanceof Node && ref.current?.contains(target) === true,
      );
      if (!inside) {
        unpin();
      }
    }
    function onKeyDown(event: KeyboardEvent): void {
      if (event.key === "Escape") {
        unpin();
      }
    }
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return (): void => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [pinned, popoverRef, sidebarRef, unpin]);
}

export { useStatTargets, useUnpinOutside };
export type { BreakdownRefs, StatTarget };
