// ResizeObserver refs and IPC types are mutable to the readonly parameter rule.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CardPlacement, LayoutCardInput } from "./calc-layout";
import type { CellInteraction, SectionCollapse } from "./cell-interaction";
import type { JSX, ReactNode } from "react";
import { estimateCardHeight, layoutCalcCards } from "./calc-layout";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { CalcSectionCard } from "./CalcSectionCard";
import type { CalcSectionView } from "../../../backend/types";

interface CalcSectionsProps {
  readonly sections: readonly CalcSectionView[];
  readonly children?: ReactNode;
  readonly skillDetailsCollapsed?: boolean | undefined;
  readonly poppedOutIds?: ReadonlySet<string> | undefined;
  readonly search: string;
  readonly selection: CellInteraction;
  readonly onCollapse?: SectionCollapse | undefined;
  readonly onPopOut?: ((sectionId: string, rect: DOMRect) => void) | undefined;
}

const SKILL_SELECT_ID = "SkillSelect";
const SKILL_SELECT_ROWS_ESTIMATE = 10;
const SKILL_SELECT_WIDTH = 3;
const GROUP_ONE = 1;
const ZERO = 0;
const ONE = 1;

function estimatedSectionHeight(section: CalcSectionView): number {
  const [primary] = section.sub_sections;
  if (primary?.collapsed === true) {
    return estimateCardHeight(ONE, ZERO);
  }
  let rows = ZERO;
  for (const sub of section.sub_sections) {
    if (!sub.collapsed) {
      rows += sub.rows.length;
    }
  }
  return estimateCardHeight(section.sub_sections.length, rows);
}

function observeContainerViewport(
  element: HTMLDivElement,
  setViewport: React.Dispatch<
    React.SetStateAction<{ readonly width: number; readonly height: number }>
  >,
): ResizeObserver {
  function update(): void {
    const parent = element.parentElement;
    const width = parent?.clientWidth ?? element.clientWidth;
    const height = parent?.clientHeight ?? element.clientHeight;
    setViewport((prev) => {
      if (prev.width === width && prev.height === height) {
        return prev;
      }
      return { height, width };
    });
  }
  update();
  const observer = new ResizeObserver(update);
  observer.observe(element.parentElement ?? element);
  return observer;
}

function useContainerViewport(hostRef: React.RefObject<HTMLDivElement | null>): {
  readonly width: number;
  readonly height: number;
} {
  const [viewport, setViewport] = useState({ height: ZERO, width: ZERO });

  useEffect(() => {
    const element = hostRef.current;
    if (element === null || typeof ResizeObserver === "undefined") {
      return (): void => {
        // Nothing to disconnect when ResizeObserver is unavailable.
      };
    }
    const observer = observeContainerViewport(element, setViewport);
    return (): void => {
      observer.disconnect();
    };
  }, [hostRef]);

  return viewport;
}

function observeCardHeight(
  node: HTMLDivElement,
  id: string,
  setHeights: React.Dispatch<React.SetStateAction<Readonly<Record<string, number>>>>,
): ResizeObserver {
  function measure(): void {
    const next = Math.ceil(node.getBoundingClientRect().height);
    if (next > ZERO) {
      setHeights((prev) => {
        if (prev[id] === next) {
          return prev;
        }
        return { ...prev, [id]: next };
      });
    }
  }
  measure();
  const observer = new ResizeObserver(measure);
  observer.observe(node);
  return observer;
}

function useMeasuredHeights(): {
  readonly heights: Readonly<Record<string, number>>;
  readonly attachCardRef: (id: string) => (node: HTMLDivElement | null) => void;
} {
  const [heights, setHeights] = useState<Readonly<Record<string, number>>>({});
  const observersRef = useRef<Map<string, ResizeObserver>>(new Map());

  const attachCardRef = useCallback(
    (id: string) =>
      (node: HTMLDivElement | null): void => {
        observersRef.current.get(id)?.disconnect();
        observersRef.current.delete(id);
        if (node !== null && typeof ResizeObserver !== "undefined") {
          observersRef.current.set(id, observeCardHeight(node, id, setHeights));
        }
      },
    [],
  );

  useEffect(() => {
    const observers = observersRef.current;
    return (): void => {
      for (const obs of observers.values()) {
        obs.disconnect();
      }
      observers.clear();
    };
  }, []);

  return { attachCardRef, heights };
}

function slotStyle(pos: CardPlacement): React.CSSProperties {
  return { left: `${pos.x}px`, top: `${pos.y}px`, width: `${pos.width}px` };
}

function hasRenderableNode(node: ReactNode): boolean {
  return node !== undefined && node !== null && node !== false;
}

function buildLayoutInputs(params: {
  readonly hasSkillCard: boolean;
  readonly skillDetailsCollapsed: boolean;
  readonly visibleSections: readonly CalcSectionView[];
  readonly heights: Readonly<Record<string, number>>;
}): readonly LayoutCardInput[] {
  const { hasSkillCard, heights, skillDetailsCollapsed, visibleSections } = params;
  const inputs: LayoutCardInput[] = [];
  if (hasSkillCard) {
    let estimatedRows = SKILL_SELECT_ROWS_ESTIMATE;
    if (skillDetailsCollapsed) {
      estimatedRows = ZERO;
    }
    inputs.push({
      group: GROUP_ONE,
      height: heights[SKILL_SELECT_ID] ?? estimateCardHeight(ONE, estimatedRows),
      id: SKILL_SELECT_ID,
      width: SKILL_SELECT_WIDTH,
    });
  }
  for (const section of visibleSections) {
    inputs.push({
      group: section.group,
      height: heights[section.id] ?? estimatedSectionHeight(section),
      id: section.id,
      width: section.width,
    });
  }
  return inputs;
}

/**
 * Upstream multi-column grid of Calcs sections (`CalcsTab:Draw`).
 * Measures container dimensions and card heights with ResizeObserver and positions every card
 * according to group 1/2/3 rules and narrow/portrait fallbacks.
 */
function CalcSections({
  sections,
  children,
  skillDetailsCollapsed = false,
  poppedOutIds,
  search,
  selection,
  onCollapse,
  onPopOut,
}: CalcSectionsProps): JSX.Element {
  const hostRef = useRef<HTMLDivElement>(null);
  const viewport = useContainerViewport(hostRef);
  const { attachCardRef, heights } = useMeasuredHeights();

  const visibleSections = useMemo(() => {
    if (poppedOutIds === undefined) {
      return sections;
    }
    return sections.filter((section) => !poppedOutIds.has(section.id));
  }, [poppedOutIds, sections]);

  const hasSkillCard = hasRenderableNode(children);
  const layout = useMemo(
    () =>
      layoutCalcCards(
        buildLayoutInputs({ hasSkillCard, heights, skillDetailsCollapsed, visibleSections }),
        viewport.width,
        viewport.height,
      ),
    [
      hasSkillCard,
      heights,
      skillDetailsCollapsed,
      viewport.height,
      viewport.width,
      visibleSections,
    ],
  );

  const canvasStyle = useMemo<React.CSSProperties>(
    () => ({ height: `${layout.totalHeight}px`, minWidth: `${layout.totalWidth}px` }),
    [layout.totalHeight, layout.totalWidth],
  );
  const skillPos = layout.positions[SKILL_SELECT_ID];
  const positionedSections = visibleSections.flatMap((section) => {
    const pos = layout.positions[section.id];
    if (pos === undefined) {
      return [];
    }
    return [{ pos, section }];
  });

  return (
    <div ref={hostRef} className="calc-sections-canvas" style={canvasStyle}>
      {hasSkillCard && skillPos !== undefined && (
        <div
          ref={attachCardRef(SKILL_SELECT_ID)}
          className="calc-section-slot"
          style={slotStyle(skillPos)}
        >
          {children}
        </div>
      )}
      {positionedSections.map(({ pos, section }) => (
        <div
          key={section.id}
          ref={attachCardRef(section.id)}
          className="calc-section-slot"
          style={slotStyle(pos)}
        >
          <CalcSectionCard
            section={section}
            selection={selection}
            search={search}
            onCollapse={onCollapse}
            onPopOut={onPopOut}
          />
        </div>
      ))}
    </div>
  );
}

export { CalcSections };
