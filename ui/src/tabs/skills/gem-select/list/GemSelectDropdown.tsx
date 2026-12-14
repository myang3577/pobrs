// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop, react-perf/jsx-no-new-object-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemMark, GemSort } from "./gem-list";
import type { JSX, KeyboardEvent, ReactNode, RefObject, SyntheticEvent, UIEvent } from "react";
import { useLayoutEffect, useRef, useState } from "react";
import type { GemOption } from "../../../../backend/types";
import { gemColorClass } from "../../../../assets/ui-art/gem-tooltip/gem-tooltip-format";
import { gemMark } from "./gem-list";
import { optionId } from "./option-id";

/** The height of a row of the list in pixels. `gem-select.css` gives the rows this height. */
const ROW_HEIGHT = 18;
/** The rows that the list shows without a scroll (`GemSelectControl`, `m_min(#self.list, 15)`). */
const VISIBLE_ROWS = 15;
/** Rows above and below the visible rows that the list also renders. */
const OVERSCAN = 2;
const NONE = -1;
const OPTION_TAB_INDEX = -1;

interface GemSelectDropdownProps {
  readonly id: string;
  readonly label: string;
  readonly list: readonly GemOption[];
  /** The search of the list. A new search scrolls the list to the top (`BuildList`). */
  readonly query: string;
  readonly sort: GemSort;
  /** The index in `list` of the selected gem, or `-1`. */
  readonly selected: number;
  /** A gem comes under the pointer. */
  readonly onHover: (index: number) => void;
  /** The pointer leaves the list. */
  readonly onLeave: () => void;
  readonly onPick: (gem: GemOption) => void;
  /** The keys of the combobox, for a list that gets the focus. */
  readonly onKeyDown: (event: KeyboardEvent) => void;
  /** The tooltip of the hovered or selected gem. */
  readonly children: ReactNode;
}

function markText(mark: GemMark): string {
  if (mark.kind === "check") {
    return "✓";
  }
  return "+";
}

/** The rows of the list that the scroll shows, with a few more above and below. */
function shownRange(scrollTop: number, count: number): readonly [number, number] {
  const first = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN);
  return [first, Math.min(count, first + VISIBLE_ROWS + OVERSCAN * 2)];
}

/** The index of the gem row of an event in the list, if the event is on a row. */
function rowIndex(event: SyntheticEvent): number | undefined {
  if (!(event.target instanceof Element)) {
    return undefined;
  }
  const row = event.target.closest<HTMLElement>("[data-gem-index]");
  const index = Number(row?.dataset["gemIndex"]);
  if (row === null || !Number.isInteger(index)) {
    return undefined;
  }
  return index;
}

/** The input keeps the focus, so a click picks a gem before the input loses it. */
function keepFocus(event: SyntheticEvent): void {
  event.preventDefault();
}

/** The scroll position of the list for one search. */
interface ListScroll {
  readonly query: string;
  readonly top: number;
}

/** Keeps the selected gem in view, as `ScrollSelIntoView` does. */
function scrollIntoView(element: HTMLElement | null, selected: number): void {
  if (element === null || selected === NONE) {
    return;
  }
  const top = selected * ROW_HEIGHT;
  const bottom = top + ROW_HEIGHT - VISIBLE_ROWS * ROW_HEIGHT;
  if (top < element.scrollTop) {
    element.scrollTop = top;
  } else if (bottom > element.scrollTop) {
    element.scrollTop = bottom;
  }
}

function renderRow(gem: GemOption, index: number, props: GemSelectDropdownProps): JSX.Element {
  const mark = gemMark(gem, props.sort);
  return (
    <li key={gem.gem_id} role="presentation">
      <button
        type="button"
        id={optionId(props.id, index)}
        role="option"
        aria-selected={index === props.selected}
        className="gem-select-option"
        data-gem-index={index}
        tabIndex={OPTION_TAB_INDEX}
      >
        <span className={gemColorClass(gem.color)}>{gem.name}</span>
        {mark !== undefined && (
          <span className="gem-select-mark" data-direction={mark.direction}>
            {markText(mark)}
          </span>
        )}
      </button>
    </li>
  );
}

interface ListScrollState {
  readonly listRef: RefObject<HTMLDivElement | null>;
  /** The scroll position of the list. */
  readonly top: number;
  readonly handleScroll: (event: UIEvent<HTMLElement>) => void;
}

/**
 * The scroll of the list. It keeps the selected gem in view, and a new search scrolls to the top
 * (`BuildList`).
 */
function useListScroll(query: string, selected: number): ListScrollState {
  const listRef = useRef<HTMLDivElement>(null);
  const [scroll, setScroll] = useState<ListScroll>({ query, top: 0 });
  if (scroll.query !== query) {
    setScroll({ query, top: 0 });
  }
  useLayoutEffect(() => {
    if (listRef.current !== null) {
      listRef.current.scrollTop = 0;
    }
  }, [query]);
  useLayoutEffect(() => {
    scrollIntoView(listRef.current, selected);
  }, [selected]);
  function handleScroll(event: UIEvent<HTMLElement>): void {
    setScroll({ query, top: event.currentTarget.scrollTop });
  }
  return { handleScroll, listRef, top: scroll.top };
}

/**
 * The list of the gem combobox. It renders only the rows that its scroll shows, so it can list
 * every gem. A row shows the gem name in its color and the mark of its stat change.
 */
function GemSelectDropdown(props: GemSelectDropdownProps): JSX.Element {
  const { list, onHover, onPick, selected } = props;
  const { handleScroll, listRef, top } = useListScroll(props.query, selected);
  const [first, last] = shownRange(top, list.length);
  function handleHover(event: SyntheticEvent): void {
    const index = rowIndex(event);
    if (index !== undefined) {
      onHover(index);
    }
  }
  function handleClick(event: SyntheticEvent): void {
    const gem = list[rowIndex(event) ?? NONE];
    if (gem !== undefined) {
      onPick(gem);
    }
  }
  return (
    <div className="gem-select-drop">
      <div
        ref={listRef}
        id={props.id}
        role="listbox"
        tabIndex={OPTION_TAB_INDEX}
        aria-label={props.label}
        className="gem-select-list"
        style={{ maxHeight: VISIBLE_ROWS * ROW_HEIGHT }}
        onScroll={handleScroll}
        onMouseDown={keepFocus}
        onMouseOver={handleHover}
        onFocus={handleHover}
        onMouseLeave={props.onLeave}
        onClick={handleClick}
        onKeyDown={props.onKeyDown}
      >
        <ul role="presentation">
          <li aria-hidden="true" style={{ height: first * ROW_HEIGHT }} />
          {list.length === 0 && <li className="muted">&lt;No matches&gt;</li>}
          {list.slice(first, last).map((gem, offset) => renderRow(gem, first + offset, props))}
          <li aria-hidden="true" style={{ height: (list.length - last) * ROW_HEIGHT }} />
        </ul>
      </div>
      {props.children}
    </div>
  );
}

export { GemSelectDropdown };
