// The state of a gem combobox and its changes (`GemSelectControl`).

import type { GemKindTag } from "./list/gem-list";
import type { GemOption } from "../../../backend/types";

interface GemSelectView {
  readonly open: boolean;
  /** The search. An empty search lists every gem. */
  readonly query: string;
  /** The text of the open box: the search, or the name of the selected gem. */
  readonly text: string;
  readonly selectedId: string | undefined;
  /** The index in the list of the gem under the pointer. */
  readonly hovered: number | undefined;
  /** The tag of the gems that the `A` or `S` button shows (`sortGemsBy`). */
  readonly kind: GemKindTag | undefined;
}

type GemSelectAction =
  | { readonly type: "close" }
  | { readonly type: "hover"; readonly index: number | undefined }
  | { readonly type: "kind"; readonly kind: GemKindTag | undefined }
  | { readonly type: "open"; readonly name: string; readonly selectedId: string | undefined }
  | { readonly type: "search"; readonly text: string }
  | { readonly type: "select"; readonly gem: GemOption | undefined };

const CLOSED_VIEW: GemSelectView = {
  hovered: undefined,
  kind: undefined,
  open: false,
  query: "",
  selectedId: undefined,
  text: "",
};

type TextAction = Extract<GemSelectAction, { readonly type: "open" | "search" | "select" }>;
type ListAction = Exclude<GemSelectAction, TextAction>;

/** The view after an action that changes the text of the box. */
function reduceText(view: GemSelectView, action: TextAction): GemSelectView {
  if (action.type === "open") {
    const { name, selectedId } = action;
    return { ...view, hovered: undefined, open: true, query: "", selectedId, text: name };
  }
  if (action.type === "search") {
    const { text } = action;
    return { ...view, open: true, query: text, selectedId: undefined, text };
  }
  return { ...view, selectedId: action.gem?.gem_id, text: action.gem?.name ?? view.query };
}

/** The view after an action that closes, points at, or filters the list. */
function reduceList(view: GemSelectView, action: ListAction): GemSelectView {
  if (action.type === "close") {
    return { ...view, hovered: undefined, open: false };
  }
  if (action.type === "hover") {
    return { ...view, hovered: action.index };
  }
  return { ...view, kind: action.kind };
}

/**
 * The view after `action`. Focus opens the list of every gem with the gem of the slot selected
 * (`OnFocusGained`). Typing searches (`BuildList`). An arrow key selects a gem and shows its name,
 * or the search above the first gem.
 */
function gemSelectReducer(view: GemSelectView, action: GemSelectAction): GemSelectView {
  if (action.type === "open" || action.type === "search" || action.type === "select") {
    return reduceText(view, action);
  }
  return reduceList(view, action);
}

export { CLOSED_VIEW, gemSelectReducer };
export type { GemSelectAction, GemSelectView };
