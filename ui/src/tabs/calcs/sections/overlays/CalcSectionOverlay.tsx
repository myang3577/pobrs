// Inline handlers and viewport drag clamping read clearer with literal offsets.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// DOM events and IPC views are mutable types to the rule.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BuildView,
  CalcSectionView,
  CalcsSkillTarget,
  CellBreakdown,
  IpcClient,
  TreeGraphView,
} from "../../../../backend/types";
import type { CellInteraction, SectionCollapse } from "../cell-interaction";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { CalcSectionCard } from "../CalcSectionCard";
import { CellBreakdownPanel } from "../breakdown/CellBreakdownPanel";
import type { JSX } from "react";
import { sectionWidthPx } from "../calc-layout";

interface CalcSectionOverlayProps {
  readonly section: CalcSectionView;
  readonly x: number;
  readonly y: number;
  readonly zIndex: number;
  readonly target: CalcsSkillTarget;
  readonly build: BuildView | undefined;
  readonly tree: TreeGraphView | undefined;
  readonly buildRevision: number;
  readonly inspectCalcs: IpcClient["inspectCalcs"];
  readonly onMove: (id: string, x: number, y: number) => void;
  readonly onRaise: (id: string) => void;
  readonly onClose: (id: string) => void;
  readonly onCollapse: SectionCollapse;
}

interface OverlayBreakdownState {
  readonly cell: string;
  readonly breakdown: CellBreakdown | undefined;
}

const HEADER_HEIGHT = 24;

function positiveOr(value: number, fallback: number): number {
  if (value > 0) {
    return value;
  }
  return fallback;
}

function useOverlayBreakdown(params: {
  readonly activeCell: string | undefined;
  readonly buildRevision: number;
  readonly inspectCalcs: IpcClient["inspectCalcs"];
  readonly target: CalcsSkillTarget;
}): CellBreakdown | undefined {
  const { activeCell, buildRevision, inspectCalcs, target } = params;
  const [loaded, setLoaded] = useState<OverlayBreakdownState>();

  useEffect(() => {
    let live = true;
    async function load(cell: string): Promise<void> {
      try {
        const view = await inspectCalcs(target, cell);
        if (live) {
          setLoaded({ breakdown: view.cell_breakdown, cell });
        }
      } catch {
        if (live) {
          setLoaded({ breakdown: undefined, cell });
        }
      }
    }
    if (activeCell !== undefined) {
      void load(activeCell);
    }
    return (): void => {
      live = false;
    };
  }, [activeCell, buildRevision, inspectCalcs, target]);

  if (activeCell === undefined || loaded?.cell !== activeCell) {
    return undefined;
  }
  return loaded.breakdown;
}

function useOverlayDrag(params: {
  readonly id: string;
  readonly width: number;
  readonly onMove: (id: string, x: number, y: number) => void;
}): React.RefObject<{ readonly offX: number; readonly offY: number } | undefined> {
  const { id, width, onMove } = params;
  const dragRef = useRef<{ readonly offX: number; readonly offY: number } | undefined>(undefined);

  useEffect(() => {
    function handleMove(event: MouseEvent): void {
      const drag = dragRef.current;
      if (drag === undefined) {
        return;
      }
      const vw = positiveOr(globalThis.innerWidth, 1280);
      const vh = positiveOr(globalThis.innerHeight, 800);
      const nextX = Math.max(0, Math.min(event.clientX - drag.offX, vw - width));
      const nextY = Math.max(0, Math.min(event.clientY - drag.offY, vh - HEADER_HEIGHT));
      onMove(id, nextX, nextY);
    }
    function handleUp(): void {
      dragRef.current = undefined;
    }
    globalThis.addEventListener("mousemove", handleMove);
    globalThis.addEventListener("mouseup", handleUp);
    return (): void => {
      globalThis.removeEventListener("mousemove", handleMove);
      globalThis.removeEventListener("mouseup", handleUp);
    };
  }, [id, onMove, width]);

  return dragRef;
}

function useOverlayCellState(): {
  readonly activeCell: string | undefined;
  readonly anchorEl: HTMLElement | undefined;
  readonly dismiss: () => void;
  readonly pinned: boolean;
  readonly selection: CellInteraction;
} {
  const [pinnedCell, setPinnedCell] = useState<string>();
  const [hoveredCell, setHoveredCell] = useState<string>();
  const [anchorEl, setAnchorEl] = useState<HTMLElement>();

  const onHoverCell = useCallback(
    (cell?: string, el?: HTMLElement) => {
      if (pinnedCell !== undefined) {
        return;
      }
      setHoveredCell(cell);
      if (el !== undefined) {
        setAnchorEl(el);
      }
    },
    [pinnedCell],
  );

  const onClickCell = useCallback(
    (cell: string, el: HTMLElement) => {
      if (pinnedCell === cell) {
        setPinnedCell(undefined);
        setHoveredCell(undefined);
        return;
      }
      setPinnedCell(cell);
      setHoveredCell(undefined);
      setAnchorEl(el);
    },
    [pinnedCell],
  );

  const dismiss = useCallback(() => {
    setPinnedCell(undefined);
    setHoveredCell(undefined);
  }, []);

  const selection = useMemo<CellInteraction>(
    () => ({ hoveredCell, onClickCell, onHoverCell, pinnedCell }),
    [hoveredCell, onClickCell, onHoverCell, pinnedCell],
  );

  return {
    activeCell: pinnedCell ?? hoveredCell,
    anchorEl,
    dismiss,
    pinned: pinnedCell !== undefined,
    selection,
  };
}

/**
 * Draggable floating overlay for a popped-out Calcs section (`CalcSectionControl:234-435`).
 * Renders across build tabs with its own close control, subsection toggles, and cell breakdowns.
 */
function CalcSectionOverlay({
  section,
  x,
  y,
  zIndex,
  target,
  build,
  tree,
  buildRevision,
  inspectCalcs,
  onMove,
  onRaise,
  onClose,
  onCollapse,
}: CalcSectionOverlayProps): JSX.Element {
  const width = sectionWidthPx(section.width);
  const dragRef = useOverlayDrag({ id: section.id, onMove, width });
  const { activeCell, anchorEl, dismiss, pinned, selection } = useOverlayCellState();
  const breakdown = useOverlayBreakdown({ activeCell, buildRevision, inspectCalcs, target });
  const title = section.sub_sections[0]?.label ?? section.id;
  const overlayStyle = useMemo<React.CSSProperties>(
    () => ({ left: `${x}px`, top: `${y}px`, width: `${width}px`, zIndex }),
    [width, x, y, zIndex],
  );

  return (
    <>
      <div
        className="calc-section-overlay"
        role="dialog"
        aria-label={`${title} overlay`}
        style={overlayStyle}
        onPointerDown={() => {
          onRaise(section.id);
        }}
      >
        <div className="calc-overlay-bar">
          <button
            type="button"
            className="calc-overlay-grip"
            aria-label={`Move ${title} overlay`}
            onMouseDown={(event) => {
              dragRef.current = { offX: event.clientX - x, offY: event.clientY - y };
            }}
          />
          <button
            type="button"
            className="calc-overlay-close"
            aria-label={`Close ${title} overlay`}
            onClick={() => {
              onClose(section.id);
            }}
          >
            ×
          </button>
        </div>
        <CalcSectionCard
          section={section}
          selection={selection}
          isOverlay
          onCollapse={onCollapse}
        />
      </div>
      {breakdown !== undefined && activeCell !== undefined && (
        <CellBreakdownPanel
          breakdown={breakdown}
          anchorRect={anchorEl?.getBoundingClientRect()}
          anchorElement={anchorEl}
          pinned={pinned}
          build={build}
          tree={tree}
          onDismiss={dismiss}
        />
      )}
    </>
  );
}

export { CalcSectionOverlay };
