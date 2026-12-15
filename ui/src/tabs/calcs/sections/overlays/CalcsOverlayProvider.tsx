// Overlay base z-index reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  BuildView,
  CalcSectionView,
  CalcsSkillTarget,
  IpcClient,
  TreeGraphView,
  ViewStateChange,
} from "../../../../backend/types";
import { CalcsOverlayContext, collapseOverrideKey } from "./calcs-overlays-context";
import type { JSX, ReactNode } from "react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { CalcSectionOverlay } from "./CalcSectionOverlay";
import { useOverlayList } from "./use-overlay-list";

interface CalcsOverlayProviderProps {
  readonly build: BuildView | undefined;
  readonly tree: TreeGraphView | undefined;
  readonly buildGeneration: number;
  readonly buildRevision: number;
  readonly inspectCalcs: IpcClient["inspectCalcs"];
  readonly onSetViewState: (change: ViewStateChange) => unknown;
  readonly children: ReactNode;
}

const BASE_Z_INDEX = 40;

function useOverlayRefresh(params: {
  readonly openCount: number;
  readonly evaluated: boolean;
  readonly buildRevision: number;
  readonly inspectCalcs: IpcClient["inspectCalcs"];
  readonly target: CalcsSkillTarget;
  readonly onSections: (sections: readonly CalcSectionView[]) => void;
}): void {
  const { openCount, evaluated, buildRevision, inspectCalcs, target, onSections } = params;
  useEffect(() => {
    let live = true;
    async function refresh(): Promise<void> {
      try {
        const view = await inspectCalcs(target);
        if (live) {
          onSections(view.sections);
        }
      } catch {
        // Keep last rendered overlay snapshot if a transient refresh fails.
      }
    }
    if (openCount > 0 && evaluated) {
      void refresh();
    }
    return (): void => {
      live = false;
    };
  }, [buildRevision, evaluated, inspectCalcs, onSections, openCount, target]);
}

function useCollapseOverrides(buildGeneration: number): {
  readonly collapseOverrides: Readonly<Record<string, boolean>>;
  readonly setSubSectionCollapsed: (
    sectionId: string,
    subsectionId: string,
    collapsed: boolean,
  ) => void;
} {
  const [collapseOverrides, setCollapseOverrides] = useState<Readonly<Record<string, boolean>>>({});
  const [collapseGen, setCollapseGen] = useState(buildGeneration);
  if (collapseGen !== buildGeneration) {
    setCollapseGen(buildGeneration);
    if (Object.keys(collapseOverrides).length > 0) {
      setCollapseOverrides({});
    }
  }
  const setSubSectionCollapsed = useCallback(
    (sectionId: string, subsectionId: string, collapsed: boolean) => {
      const key = collapseOverrideKey(sectionId, subsectionId);
      setCollapseOverrides((prev) => {
        if (prev[key] === collapsed) {
          return prev;
        }
        return { ...prev, [key]: collapsed };
      });
    },
    [],
  );
  return { collapseOverrides, setSubSectionCollapsed };
}

/**
 * Manages popped-out Calcs section overlays across all build tabs (`Build.lua:1388-1404`).
 * Clears overlays when switching builds, and refreshes open overlays after build edits.
 */
function CalcsOverlayProvider({
  build,
  tree,
  buildGeneration,
  buildRevision,
  inspectCalcs,
  onSetViewState,
  children,
}: CalcsOverlayProviderProps): JSX.Element {
  const {
    applySections,
    closeOverlay,
    moveOverlay,
    openOverlay,
    overlays,
    raiseOverlay,
    syncCalcsSnapshot,
    target,
  } = useOverlayList(buildGeneration);

  useOverlayRefresh({
    buildRevision,
    evaluated: build?.evaluated === true,
    inspectCalcs,
    onSections: applySections,
    openCount: overlays.length,
    target,
  });

  const { collapseOverrides, setSubSectionCollapsed } = useCollapseOverrides(buildGeneration);

  const handleCollapse = useCallback(
    (id: string, subsection: string, collapsed: boolean) => {
      setSubSectionCollapsed(id, subsection, collapsed);
      onSetViewState({ collapsed, id, kind: "calcs_section", subsection });
    },
    [onSetViewState, setSubSectionCollapsed],
  );

  const poppedOutIds = useMemo(() => new Set(overlays.map((entry) => entry.id)), [overlays]);
  const contextValue = useMemo(
    () => ({
      collapseOverrides,
      openOverlay,
      poppedOutIds,
      setSubSectionCollapsed,
      syncCalcsSnapshot,
    }),
    [collapseOverrides, openOverlay, poppedOutIds, setSubSectionCollapsed, syncCalcsSnapshot],
  );

  return (
    <CalcsOverlayContext value={contextValue}>
      {children}
      {overlays.map((entry, index) => (
        <CalcSectionOverlay
          key={entry.id}
          section={entry.section}
          x={entry.x}
          y={entry.y}
          zIndex={BASE_Z_INDEX + index}
          target={target}
          build={build}
          tree={tree}
          buildRevision={buildRevision}
          inspectCalcs={inspectCalcs}
          onMove={moveOverlay}
          onRaise={raiseOverlay}
          onClose={closeOverlay}
          onCollapse={handleCollapse}
        />
      ))}
    </CalcsOverlayContext>
  );
}

export { CalcsOverlayProvider };
