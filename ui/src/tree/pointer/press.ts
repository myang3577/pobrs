// Mouse buttons, weapon sets, and zoom steps read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Point } from "../tree-geometry";
import type { TreeNodeView } from "../../backend/types";

/** The mouse press on the canvas that a release turns into a click or ends as a drag. */
interface PressState {
  contextMenu: boolean;
  dragFrom: Point | undefined;
  pressedAt: Point | undefined;
  /** Whether Ctrl or Cmd was down at the press, which makes the click zoom. */
  modified: boolean;
}

/** Zoom of a Ctrl-click: two of upstream's 1.2 zoom steps. */
const CLICK_ZOOM = 1.2 ** 2;

const MIDDLE_BUTTON = 1;
const RIGHT_BUTTON = 2;

function clearPress(press: PressState): void {
  press.dragFrom = undefined;
  press.pressedAt = undefined;
  press.contextMenu = false;
  press.modified = false;
}

function isModifiedClick(event: { readonly ctrlKey: boolean; readonly metaKey: boolean }): boolean {
  return event.ctrlKey || event.metaKey;
}

/**
 * The press of a mouse button. Ctrl or Cmd with left/right zooms, or with Shift+left/right/middle
 * allocates in a weapon set.
 */
function pressOf(
  event: {
    readonly button: number;
    readonly ctrlKey: boolean;
    readonly metaKey: boolean;
    readonly shiftKey?: boolean | undefined;
  },
  point: Point,
): PressState | undefined {
  if (
    isModifiedClick(event) &&
    (event.button === 0 ||
      event.button === RIGHT_BUTTON ||
      (event.button === MIDDLE_BUTTON && event.shiftKey === true))
  ) {
    return { contextMenu: false, dragFrom: undefined, modified: true, pressedAt: point };
  }
  if (event.button !== 0) {
    return undefined;
  }
  return { contextMenu: false, dragFrom: point, modified: false, pressedAt: point };
}

interface ModifiedClick {
  readonly button: number;
  readonly shiftKey: boolean;
}

interface ModifiedClickActions {
  readonly nodeAt: (point: Point) => TreeNodeView | undefined;
  readonly onNodeWeaponSetClick?: ((nodeId: number, weaponSet: 1 | 2 | 3) => void) | undefined;
  readonly zoom: (factor: number, point: Point) => void;
}

function weaponSetOf(click: ModifiedClick): 1 | 2 | 3 {
  if (click.button === RIGHT_BUTTON) {
    return 2;
  }
  if (click.button === MIDDLE_BUTTON) {
    return 3;
  }
  return 1;
}

function zoomFactorOf(click: ModifiedClick): number {
  if (click.button === RIGHT_BUTTON) {
    return 1 / CLICK_ZOOM;
  }
  return CLICK_ZOOM;
}

/**
 * A Ctrl-click zooms in about the pointer and a Ctrl-right-click zooms out, like upstream. In
 * `PoE` 2, Ctrl+Shift-click allocates the node in weapon set 1 (left), 2 (right), or 3 (middle).
 */
function runModifiedClick(click: ModifiedClick, point: Point, actions: ModifiedClickActions): void {
  const { onNodeWeaponSetClick } = actions;
  if (!click.shiftKey || onNodeWeaponSetClick === undefined) {
    if (click.button === 0 || click.button === RIGHT_BUTTON) {
      actions.zoom(zoomFactorOf(click), point);
    }
    return;
  }
  const node = actions.nodeAt(point);
  if (node !== undefined) {
    onNodeWeaponSetClick(node.id, weaponSetOf(click));
  }
}

export { clearPress, isModifiedClick, pressOf, runModifiedClick };
export type { PressState };
