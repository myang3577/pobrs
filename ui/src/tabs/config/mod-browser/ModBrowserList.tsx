// Inline handlers are idiomatic React. Memoizing each row adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop, react-perf/jsx-no-new-object-as-prop */

// Indexes, row height, and overscan read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// DOM events and refs are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, RefObject } from "react";
import { useEffect, useState } from "react";
import type { ModBrowserEntry } from "../../../backend/types";

const ROW_HEIGHT = 24;
const DEFAULT_VIEWPORT_HEIGHT = 454;
const OVERSCAN = 8;
const NO_MATCH_TEXT = "No matching modifiers found";

interface ModBrowserListProps {
  readonly items: readonly ModBrowserEntry[];
  readonly selectedIndex: number;
  readonly listRef: RefObject<HTMLDivElement | null>;
  readonly onSelect: (index: number) => void;
  readonly onActivate: (entry: ModBrowserEntry) => void;
}

function viewportHeightOf(container: HTMLDivElement): number {
  if (container.clientHeight > 0) {
    return container.clientHeight;
  }
  return DEFAULT_VIEWPORT_HEIGHT;
}

function nextScrollTop(scrollTop: number, height: number, selectedIndex: number): number {
  const itemTop = selectedIndex * ROW_HEIGHT;
  const itemBottom = itemTop + ROW_HEIGHT;
  if (itemTop < scrollTop) {
    return itemTop;
  }
  if (itemBottom > scrollTop + height) {
    return itemBottom - height;
  }
  return scrollTop;
}

function scrollSelectedIntoView(container: HTMLDivElement, selectedIndex: number): number {
  const next = nextScrollTop(container.scrollTop, viewportHeightOf(container), selectedIndex);
  container.scrollTop = next;
  return next;
}

/** Virtualized vertical list of Mod Browser modifiers with source tooltips on hover. */
function ModBrowserList({
  items,
  selectedIndex,
  listRef,
  onSelect,
  onActivate,
}: ModBrowserListProps): JSX.Element {
  const [scrollTop, setScrollTop] = useState(0);
  const [viewport, setViewport] = useState(DEFAULT_VIEWPORT_HEIGHT);
  const [hovered, setHovered] = useState<ModBrowserEntry>();

  useEffect(() => {
    const container = listRef.current;
    if (container === null) {
      return;
    }
    setViewport(viewportHeightOf(container));
    setScrollTop(scrollSelectedIntoView(container, selectedIndex));
  }, [listRef, selectedIndex]);

  const start = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN);
  const end = Math.min(items.length, Math.ceil((scrollTop + viewport) / ROW_HEIGHT) + OVERSCAN);
  const visible = items.slice(start, end);

  return (
    <div className="mod-browser-list-wrap">
      <div
        ref={listRef}
        className="mod-browser-list"
        role="listbox"
        aria-label="Modifiers"
        tabIndex={-1}
        onScroll={(event) => {
          setScrollTop(event.currentTarget.scrollTop);
        }}
        onMouseLeave={() => {
          setHovered(undefined);
        }}
      >
        {items.length === 0 && <div className="mod-browser-empty">{NO_MATCH_TEXT}</div>}
        {items.length > 0 && (
          <div className="mod-browser-spacer" style={{ height: `${items.length * ROW_HEIGHT}px` }}>
            {visible.map((entry, offset) => {
              const index = start + offset;
              return (
                <button
                  key={`${index}:${entry.text}`}
                  type="button"
                  role="option"
                  tabIndex={-1}
                  aria-selected={index === selectedIndex}
                  className="mod-browser-row"
                  style={{ height: `${ROW_HEIGHT}px`, top: `${index * ROW_HEIGHT}px` }}
                  title={entry.sources.join("\n")}
                  onClick={() => {
                    onSelect(index);
                  }}
                  onDoubleClick={() => {
                    onSelect(index);
                    onActivate(entry);
                  }}
                  onMouseEnter={() => {
                    setHovered(entry);
                  }}
                >
                  {entry.text}
                </button>
              );
            })}
          </div>
        )}
      </div>
      {hovered !== undefined && hovered.sources.length > 0 && (
        <div className="mod-browser-sources" role="tooltip">
          {hovered.sources.map((source) => (
            <div key={source}>{source}</div>
          ))}
        </div>
      )}
    </div>
  );
}

export { ModBrowserList, NO_MATCH_TEXT };
