// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Tauri `Option<u32>` arguments use JSON null for an empty jewel socket.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and geometry values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, RefObject } from "react";
import type { JewelItemView, TreeNodeView } from "../../../backend/types";
import type { Point, Size } from "../../tree-geometry";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { clampTooltipPosition } from "../../tree-geometry";

const FALLBACK_POPOVER_SIZE: Size = { height: 180, width: 250 };

interface SocketPopoverTarget {
  readonly node: TreeNodeView;
  readonly point: Point;
}

interface JewelChoice {
  readonly id: number;
  readonly title: string;
}

interface SocketJewelPopoverProps {
  readonly target: SocketPopoverTarget;
  readonly containerSize: Size;
  readonly activeItemId: number | null;
  readonly activeItemTitle?: string | null | undefined;
  readonly items: readonly JewelItemView[];
  readonly onSelectJewel: (nodeId: number, itemId: number | null) => void;
  readonly onClose: () => void;
}

function choicesFor(
  activeItemId: number | null,
  activeItemTitle: string | null | undefined,
  items: readonly JewelItemView[],
): readonly JewelChoice[] {
  if (activeItemId === null || items.some((item) => item.id === activeItemId)) {
    return items;
  }
  return [...items, { id: activeItemId, title: activeItemTitle ?? `Item ${activeItemId}` }];
}

function usePopoverSize(ref: RefObject<HTMLElement | null>, measureKey: string): Size {
  const [popSize, setPopSize] = useState<Size>(FALLBACK_POPOVER_SIZE);
  useLayoutEffect(() => {
    const element = ref.current;
    if (element === null || element.offsetWidth <= 0 || element.offsetHeight <= 0) {
      return;
    }
    const next = { height: element.offsetHeight, width: element.offsetWidth };
    setPopSize((prev) => {
      if (prev.width === next.width && prev.height === next.height) {
        return prev;
      }
      return next;
    });
  }, [measureKey, ref]);
  return popSize;
}

function usePopoverDismiss(ref: RefObject<HTMLElement | null>, onClose: () => void): void {
  const onCloseRef = useRef(onClose);
  useEffect(() => {
    onCloseRef.current = onClose;
  }, [onClose]);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent): void {
      if (event.key === "Escape" && !event.defaultPrevented) {
        onCloseRef.current();
      }
    }
    function onMouseDown(event: MouseEvent): void {
      const element = ref.current;
      if (element !== null && event.target instanceof Node && !element.contains(event.target)) {
        onCloseRef.current();
      }
    }
    document.addEventListener("keydown", onKeyDown);
    document.addEventListener("mousedown", onMouseDown);
    return (): void => {
      document.removeEventListener("keydown", onKeyDown);
      document.removeEventListener("mousedown", onMouseDown);
    };
  }, [ref]);
}

/** Inline jewel picker opened by right-clicking an allocated jewel socket on the passive tree. */
function SocketJewelPopover({
  target,
  containerSize,
  activeItemId,
  activeItemTitle,
  items,
  onSelectJewel,
  onClose,
}: SocketJewelPopoverProps): JSX.Element {
  const popoverRef = useRef<HTMLElement>(null);
  const popSize = usePopoverSize(
    popoverRef,
    `${target.node.id}:${items.length}:${String(activeItemId)}`,
  );
  usePopoverDismiss(popoverRef, onClose);

  const pos = clampTooltipPosition(target.point, popSize, containerSize);
  const choices = choicesFor(activeItemId, activeItemTitle, items);

  function choose(itemId: number | null): void {
    onSelectJewel(target.node.id, itemId);
    onClose();
  }

  return (
    <aside
      ref={popoverRef}
      className="socket-jewel-popover"
      aria-label={`Jewel socket ${target.node.name}`}
      style={pos}
    >
      <div className="socket-jewel-popover-head">
        <strong>{target.node.name}</strong>
        <button type="button" onClick={onClose}>
          Close
        </button>
      </div>
      <ul className="socket-jewel-options">
        <li>
          <button
            type="button"
            aria-pressed={activeItemId === null}
            className="socket-jewel-option"
            onClick={() => {
              choose(null);
            }}
          >
            Empty socket
          </button>
        </li>
        {choices.map((item) => (
          <li key={item.id}>
            <button
              type="button"
              aria-pressed={activeItemId === item.id}
              className="socket-jewel-option"
              onClick={() => {
                choose(item.id);
              }}
            >
              {item.title}
            </button>
          </li>
        ))}
      </ul>
      {choices.length === 0 && <p className="muted">No jewels in build items.</p>}
    </aside>
  );
}

export { SocketJewelPopover };
export type { SocketPopoverTarget };
