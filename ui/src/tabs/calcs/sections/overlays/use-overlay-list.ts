// Overlay clamping margins read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CalcSectionView, CalcsSkillTarget } from "../../../../backend/types";
import { useCallback, useState } from "react";
import { sectionWidthPx } from "../calc-layout";

interface OverlayEntry {
  readonly id: string;
  readonly x: number;
  readonly y: number;
  readonly section: CalcSectionView;
}

const HEADER_HEIGHT = 24;

function positiveOr(value: number, fallback: number): number {
  if (value > 0) {
    return value;
  }
  return fallback;
}

function targetsEqual(prev: CalcsSkillTarget, next: CalcsSkillTarget): boolean {
  return (
    prev.group_index === next.group_index &&
    prev.mode === next.mode &&
    prev.show_minion === next.show_minion
  );
}

function mergeOverlaySections(
  prev: readonly OverlayEntry[],
  sections: readonly CalcSectionView[],
): readonly OverlayEntry[] {
  if (prev.length === 0 || sections.length === 0) {
    return prev;
  }
  const byId = new Map(sections.map((section) => [section.id, section]));
  let changed = false;
  const next = prev.map((entry) => {
    const updated = byId.get(entry.id);
    if (updated !== undefined && updated !== entry.section) {
      changed = true;
      return { ...entry, section: updated };
    }
    return entry;
  });
  if (changed) {
    return next;
  }
  return prev;
}

function clampInitialPosition(
  rect: DOMRect,
  width: number,
): { readonly x: number; readonly y: number } {
  const vw = positiveOr(globalThis.innerWidth, 1280);
  const vh = positiveOr(globalThis.innerHeight, 800);
  return {
    x: Math.max(0, Math.min(rect.left, vw - width)),
    y: Math.max(0, Math.min(rect.top, vh - HEADER_HEIGHT)),
  };
}

function useGenerationReset(buildGeneration: number, openCount: number, clear: () => void): void {
  const [generation, setGeneration] = useState(buildGeneration);
  if (generation !== buildGeneration) {
    setGeneration(buildGeneration);
    if (openCount > 0) {
      clear();
    }
  }
}

function useOverlayMutations(
  setOverlays: React.Dispatch<React.SetStateAction<readonly OverlayEntry[]>>,
): {
  readonly moveOverlay: (id: string, x: number, y: number) => void;
  readonly raiseOverlay: (id: string) => void;
  readonly closeOverlay: (id: string) => void;
} {
  const moveOverlay = useCallback(
    (id: string, x: number, y: number) => {
      setOverlays((prev) =>
        prev.map((entry) => {
          if (entry.id === id) {
            return { ...entry, x, y };
          }
          return entry;
        }),
      );
    },
    [setOverlays],
  );
  const raiseOverlay = useCallback(
    (id: string) => {
      setOverlays((prev) => {
        const targetEntry = prev.find((entry) => entry.id === id);
        if (targetEntry === undefined || prev.at(-1)?.id === id) {
          return prev;
        }
        return [...prev.filter((entry) => entry.id !== id), targetEntry];
      });
    },
    [setOverlays],
  );
  const closeOverlay = useCallback(
    (id: string) => {
      setOverlays((prev) => prev.filter((entry) => entry.id !== id));
    },
    [setOverlays],
  );
  return { closeOverlay, moveOverlay, raiseOverlay };
}

/** State list and geometry mutations for popped-out Calcs section overlays. */
function useOverlayList(buildGeneration: number): {
  readonly overlays: readonly OverlayEntry[];
  readonly target: CalcsSkillTarget;
  readonly openOverlay: (section: CalcSectionView, rect: DOMRect, next: CalcsSkillTarget) => void;
  readonly syncCalcsSnapshot: (
    sections: readonly CalcSectionView[],
    next: CalcsSkillTarget,
  ) => void;
  readonly applySections: (sections: readonly CalcSectionView[]) => void;
  readonly moveOverlay: (id: string, x: number, y: number) => void;
  readonly raiseOverlay: (id: string) => void;
  readonly closeOverlay: (id: string) => void;
} {
  const [overlays, setOverlays] = useState<readonly OverlayEntry[]>([]);
  const [target, setTarget] = useState<CalcsSkillTarget>({});
  useGenerationReset(buildGeneration, overlays.length, () => {
    setOverlays([]);
  });

  const applySections = useCallback((sections: readonly CalcSectionView[]) => {
    setOverlays((prev) => mergeOverlaySections(prev, sections));
  }, []);

  const openOverlay = useCallback(
    (section: CalcSectionView, rect: DOMRect, nextTarget: CalcsSkillTarget) => {
      setTarget(nextTarget);
      const pos = clampInitialPosition(rect, sectionWidthPx(section.width));
      setOverlays((prev) => [
        ...prev.filter((entry) => entry.id !== section.id),
        { id: section.id, section, ...pos },
      ]);
    },
    [],
  );

  const syncCalcsSnapshot = useCallback(
    (sections: readonly CalcSectionView[], nextTarget: CalcsSkillTarget) => {
      setTarget((prev) => {
        if (targetsEqual(prev, nextTarget)) {
          return prev;
        }
        return nextTarget;
      });
      applySections(sections);
    },
    [applySections],
  );

  const mutations = useOverlayMutations(setOverlays);
  return {
    ...mutations,
    applySections,
    openOverlay,
    overlays,
    syncCalcsSnapshot,
    target,
  };
}

export { useOverlayList };
