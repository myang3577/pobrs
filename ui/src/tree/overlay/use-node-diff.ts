// Indexes, zero, one, and geometry or format values read clearer as literals.

import { useEffect, useState } from "react";
import type { NodeDiffPreview } from "../../backend/types";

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

/** Debounces the preview request for the hovered passive node and drops stale responses. */
function useNodeDiff({
  hoveredNodeId,
  canPreview,
  revision,
  load,
}: NodeDiffOptions): NodeDiffPreview | undefined {
  const [entry, setEntry] = useState<PreviewEntry>();

  useEffect(() => {
    let active = true;
    if (hoveredNodeId === undefined || !canPreview || load === undefined) {
      return (): void => {
        active = false;
      };
    }
    const targetRevision = revision;
    const previewFn = load;
    async function request(): Promise<void> {
      try {
        const next = await previewFn();
        if (active) {
          setEntry({ preview: next, revision: targetRevision });
        }
      } catch {
        if (active) {
          setEntry(undefined);
        }
      }
    }
    const timer = globalThis.setTimeout(() => {
      void request();
    }, PREVIEW_DEBOUNCE_MS);
    return (): void => {
      active = false;
      globalThis.clearTimeout(timer);
    };
  }, [canPreview, hoveredNodeId, load, revision]);

  if (
    !canPreview ||
    entry === undefined ||
    entry.preview.node_id !== hoveredNodeId ||
    entry.revision !== revision
  ) {
    return undefined;
  }
  return entry.preview;
}

export { useNodeDiff };
