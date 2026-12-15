// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { CLOSED_VIEW, gemSelectReducer } from "./gem-select-state";
import type { GemOption, GemView } from "../../../backend/types";
import type { GemSelectAction, GemSelectView } from "./gem-select-state";
import type { KeyboardEvent, RefObject } from "react";
import type { GameList } from "../../use-game-list";
import type { GemKindTag } from "./list/gem-list";
import type { GemRanker } from "../ranking/format-rank";
import type { GemSelectList } from "./list/use-gem-select-list";
import { useGemSelectList } from "./list/use-gem-select-list";
import { useReducer } from "react";

const NONE = -1;

/** The gem slot of a gem combobox, its gem list, and its edits. */
interface GemSelectInput {
  readonly groupIndex: number;
  /** The gem slot. The gem count of the group is the slot after the last gem. */
  readonly gemIndex: number;
  /** The gem of the slot. `undefined` for the slot after the last gem. */
  readonly gem: GemView | undefined;
  readonly gems: GameList<GemOption>;
  readonly ranker: GemRanker;
  /** Puts the chosen gem in the slot. */
  readonly onChoose: (gem: GemOption) => Promise<boolean>;
  /** Removes the gem of the slot. */
  readonly onRemove: () => void;
}

interface GemSelectHandlers {
  readonly handleOpen: () => void;
  /** Focuses the box, which opens the list, or opens the list of the focused box. */
  readonly handleActivate: () => void;
  readonly handleClose: () => void;
  readonly handlePick: (gem: GemOption) => void;
  readonly handleSearch: (text: string) => void;
  readonly handleHover: (index: number) => void;
  readonly handleLeave: () => void;
  /** Shows only the gems with `kind` (the `A` and `S` buttons). */
  readonly handleKind: (kind: GemKindTag) => void;
  /** Shows every gem again (a click on the box). */
  readonly handleAllKinds: () => void;
  readonly handleKeyDown: (event: KeyboardEvent) => void;
}

interface GemSelectState extends GemSelectHandlers {
  readonly view: GemSelectView;
  /** The text of the box: the gem name while closed. */
  readonly text: string;
  readonly list: GemSelectList;
  /** The index in the list of the selected gem, or `-1`. */
  readonly selected: number;
}

/** What the handlers of a gem combobox read. */
interface Context {
  readonly input: GemSelectInput;
  readonly inputRef: RefObject<HTMLInputElement | null>;
  readonly view: GemSelectView;
  readonly dispatch: (action: GemSelectAction) => void;
  readonly list: readonly GemOption[];
  readonly selected: number;
}

/** Whether `option` is the gem of the slot already. */
function isSameGem(gem: GemView | undefined, option: GemOption): boolean {
  return gem?.name_spec === option.name && (gem.skill_id ?? option.skill_id) === option.skill_id;
}

function slotName(input: GemSelectInput): string {
  return input.gem?.name_spec ?? "";
}

/** Opens the list with the gem of the slot selected, as `SyncSelection` finds it by name. */
function openList({ dispatch, input }: Context): void {
  const name = slotName(input);
  const lower = name.toLowerCase();
  const gem = input.gems.items.find((each) => each.name.toLowerCase() === lower);
  dispatch({ name, selectedId: gem?.gem_id, type: "open" });
}

function close({ dispatch }: Context): void {
  dispatch({ type: "close" });
}

function pick(context: Context, gem: GemOption): void {
  close(context);
  if (!isSameGem(context.input.gem, gem)) {
    void context.input.onChoose(gem);
  }
}

/** Enter: chooses the selected or the first gem. Without a match, it clears the slot. */
function commit(context: Context): void {
  const gem = context.list[Math.max(context.selected, 0)];
  if (gem !== undefined) {
    pick(context, gem);
    return;
  }
  close(context);
  if (context.input.gem !== undefined) {
    context.input.onRemove();
  }
}

function selectAt(context: Context, index: number): void {
  context.dispatch({ gem: context.list[index], type: "select" });
}

const OPEN_KEYS: Readonly<Partial<Record<string, (context: Context) => void>>> = {
  ArrowDown: (context) => {
    selectAt(context, Math.min(context.selected + 1, context.list.length - 1));
  },
  ArrowUp: (context) => {
    if (context.selected > NONE) {
      selectAt(context, context.selected - 1);
    }
  },
  Enter: commit,
  Escape: close,
};

function keyDown(context: Context, event: KeyboardEvent): void {
  if (!context.view.open) {
    if (event.key === "Enter") {
      event.preventDefault();
      openList(context);
    }
    return;
  }
  const handle = OPEN_KEYS[event.key];
  if (handle !== undefined) {
    event.preventDefault();
    event.stopPropagation();
    handle(context);
  }
}

function activate(context: Context): void {
  const element = context.inputRef.current;
  if (element !== null && document.activeElement !== element) {
    element.focus();
  } else if (!context.view.open) {
    openList(context);
  }
}

function handlersOf(context: Context): GemSelectHandlers {
  return {
    handleActivate: () => {
      activate(context);
    },
    handleAllKinds: () => {
      context.dispatch({ kind: undefined, type: "kind" });
    },
    handleClose: () => {
      close(context);
    },
    handleHover: (index) => {
      context.dispatch({ index, type: "hover" });
    },
    handleKeyDown: (event) => {
      keyDown(context, event);
    },
    handleKind: (kind) => {
      context.dispatch({ kind, type: "kind" });
      activate(context);
    },
    handleLeave: () => {
      context.dispatch({ index: undefined, type: "hover" });
    },
    handleOpen: () => {
      openList(context);
    },
    handlePick: (gem) => {
      pick(context, gem);
    },
    handleSearch: (text) => {
      context.dispatch({ text, type: "search" });
    },
  };
}

/** The text of the box: the name of the gem of the slot while the list is closed. */
function boxText(view: GemSelectView, input: GemSelectInput): string {
  if (view.open) {
    return view.text;
  }
  return slotName(input);
}

/**
 * The state of a gem combobox (`GemSelectControl`): focus opens the list of every gem with the gem
 * of the slot selected, typing searches, the arrow keys select a gem, Enter or a click chooses
 * it, and Escape or a focus loss closes the list without a change.
 */
function useGemSelect(
  input: GemSelectInput,
  inputRef: RefObject<HTMLInputElement | null>,
): GemSelectState {
  const [view, dispatch] = useReducer(gemSelectReducer, CLOSED_VIEW);
  const list = useGemSelectList({ ...input, kind: view.kind, open: view.open, query: view.query });
  const selected = list.list.findIndex((gem) => gem.gem_id === view.selectedId);
  const context = { dispatch, input, inputRef, list: list.list, selected, view };
  return { ...handlersOf(context), list, selected, text: boxText(view, input), view };
}

export { useGemSelect };
export type { GemSelectInput };
