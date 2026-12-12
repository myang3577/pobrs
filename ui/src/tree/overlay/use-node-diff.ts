// Indexes, zero, one, and geometry or format values read clearer as literals.

import { useEffect, useState } from "react";
import type { NodeDiffPreview } from "../../backend/types";
import { useShowDiffs } from "../../shared/diff-visibility/diff-visibility";

const PREVIEW_DEBOUNCE_MS = 80;

interface PreviewEntry {
  readonly preview: NodeDiffPreview;
  readonly revision: number | string;
}

interface NodeDiffOptions {
  readonly hoveredNodeId: number | undefined;
  readonly canPreview: boolean;
  readonly revision: number | string;
  /** Requests the preview of the hovered node. `undefined` when no preview source exists. */
  readonly load: (() => Promise<NodeDiffPreview>) | undefined;
}

async function loadNodeDiff(
  previewFn: () => Promise<NodeDiffPreview>,
  revision: number | string,
  setIfActive: (entry: PreviewEntry | undefined) => void,
): Promise<void> {
  try {
    setIfActive({ preview: await previewFn(), revision });
  } catch {
    setIfActive(undefined);
  }
}

function matchingPreview(
  entry: PreviewEntry | undefined,
  target: {
    readonly enabled: boolean;
    readonly hoveredNodeId: number | undefined;
    readonly revision: number | string;
  },
): NodeDiffPreview | undefined {
  if (!target.enabled || entry === undefined) {
    return undefined;
  }
  if (entry.preview.node_id !== target.hoveredNodeId || entry.revision !== target.revision) {
    return undefined;
  }
  return entry.preview;
}

/** Debounces the preview request for the hovered passive node and drops stale responses. */
function useNodeDiff({
  hoveredNodeId,
  canPreview,
  revision,
  load,
}: NodeDiffOptions): NodeDiffPreview | undefined {
  const showDiffs = useShowDiffs();
  const enabled = canPreview && showDiffs;
  const [entry, setEntry] = useState<PreviewEntry>();

  useEffect(() => {
    let active = true;
    if (hoveredNodeId === undefined || !enabled || load === undefined) {
      return (): void => {
        active = false;
      };
    }
    function setIfActive(next: PreviewEntry | undefined): void {
      if (active) {
        setEntry(next);
      }
    }
    const timer = globalThis.setTimeout(() => {
      void loadNodeDiff(load, revision, setIfActive);
    }, PREVIEW_DEBOUNCE_MS);
    return (): void => {
      active = false;
      globalThis.clearTimeout(timer);
    };
  }, [enabled, hoveredNodeId, load, revision]);

  return matchingPreview(entry, { enabled, hoveredNodeId, revision });
}

export { useNodeDiff };
