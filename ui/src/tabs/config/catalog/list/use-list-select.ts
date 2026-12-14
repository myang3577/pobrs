// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { FocusEvent, KeyboardEvent, SyntheticEvent } from "react";
import { useState } from "react";

const FIRST_INDEX = 0;
const NEXT = 1;
const PREVIOUS = -1;

const STEP_BY_KEY: Readonly<Record<string, number | undefined>> = {
  ArrowDown: NEXT,
  ArrowUp: PREVIOUS,
};

interface ListSelection {
  readonly count: number;
  /** The index of the selected entry. */
  readonly selected: number;
  readonly onSelect: (index: number) => void;
  /** Receives the entry that the pointer or the arrow keys point at, or `undefined` when closed. */
  readonly onPoint: (index?: number) => void;
}

/** The pointed entry, and the actions that point at an entry or choose one. */
interface ListPointer {
  /** The pointed entry, or `undefined` while the list is closed. */
  readonly pointed: number | undefined;
  readonly selected: number;
  readonly count: number;
  /** Points at the entry `index`, which opens the list, or closes the list without one. */
  readonly point: (index?: number) => void;
  readonly choose: (index: number) => void;
}

interface ListSelectState {
  readonly pointed: number | undefined;
  readonly handleClick: () => void;
  readonly handleKey: (event: KeyboardEvent<HTMLElement>) => void;
  readonly handleBlur: (event: FocusEvent<HTMLElement>) => void;
  readonly handleHoverOption: (event: SyntheticEvent<HTMLElement>) => void;
  readonly handlePickOption: (event: SyntheticEvent<HTMLElement>) => void;
}

function entryIndex(target: EventTarget): number | undefined {
  if (target instanceof Element) {
    const index = target.closest<HTMLElement>("[data-choice-index]")?.dataset["choiceIndex"];
    if (index !== undefined) {
      return Number(index);
    }
  }
  return undefined;
}

/** The entry one step from the pointed one. A closed list opens at the selected entry. */
function steppedIndex({ pointed, selected, count }: ListPointer, direction: number): number {
  if (pointed === undefined) {
    return selected;
  }
  return Math.min(count - NEXT, Math.max(FIRST_INDEX, pointed + direction));
}

/** Opens the list, or chooses the pointed entry of an open list. */
function confirm(list: ListPointer): void {
  if (list.pointed === undefined) {
    list.point(list.selected);
  } else {
    list.choose(list.pointed);
  }
}

function handleListKey(event: KeyboardEvent<HTMLElement>, list: ListPointer): void {
  const direction = STEP_BY_KEY[event.key];
  if (direction !== undefined) {
    event.preventDefault();
    list.point(steppedIndex(list, direction));
  } else if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    confirm(list);
  } else if (event.key === "Escape" && list.pointed !== undefined) {
    event.stopPropagation();
    list.point();
  }
}

/** The open state and the pointed entry of a drop-down list, with its pointer and key handlers. */
function useListSelect({ count, selected, onSelect, onPoint }: ListSelection): ListSelectState {
  const [pointed, setPointed] = useState<number>();
  function point(index?: number): void {
    setPointed(index);
    onPoint(index);
  }
  const list: ListPointer = {
    choose: (index) => {
      point();
      if (index !== selected) {
        onSelect(index);
      }
    },
    count,
    point,
    pointed,
    selected,
  };
  return {
    handleBlur: ({ currentTarget, relatedTarget }) => {
      if (!(relatedTarget instanceof Element) || !currentTarget.contains(relatedTarget)) {
        point();
      }
    },
    handleClick: () => {
      if (pointed === undefined) {
        point(selected);
      } else {
        point();
      }
    },
    handleHoverOption: ({ target }) => {
      const index = entryIndex(target);
      if (index !== undefined) {
        point(index);
      }
    },
    handleKey: (event) => {
      handleListKey(event, list);
    },
    handlePickOption: ({ target }) => {
      const index = entryIndex(target);
      if (index !== undefined) {
        list.choose(index);
      }
    },
    pointed,
  };
}

export { useListSelect };
