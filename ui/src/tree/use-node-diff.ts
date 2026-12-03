// Indexes, zero, one, and geometry or format values read clearer as literals.

import { useEffect, useState } from "react";
import type { NodeDiffPreview } from "../backend/types";

const PREVIEW_DEBOUNCE_MS = 80;

interface PreviewEntry {
  readonly preview: NodeDiffPreview;
  readonly revision: number | string;
}

interface NodeDiffOptions {
  readonly hoveredNodeId: number | undefined;
  readonly canPreview: boolean;
  readonly revision: number | string;
  readonly onPreviewNode: ((nodeId: number) => Promise<NodeDiffPreview>) | undefined;
}

/** Debounces `previewNodeToggle` for the hovered passive node and drops stale responses. */
function useNodeDiff({
  hoveredNodeId,
  canPreview,
  revision,
  onPreviewNode,
}: NodeDiffOptions): NodeDiffPreview | undefined {
  const [entry, setEntry] = useState<PreviewEntry>();

  useEffect(() => {
    let active = true;
    if (hoveredNodeId === undefined || !canPreview || onPreviewNode === undefined) {
      return (): void => {
        active = false;
      };
    }
    const targetId = hoveredNodeId;
    const targetRevision = revision;
    const previewFn = onPreviewNode;
    async function load(): Promise<void> {
      try {
        const next = await previewFn(targetId);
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
      void load();
    }, PREVIEW_DEBOUNCE_MS);
    return (): void => {
      active = false;
      globalThis.clearTimeout(timer);
    };
  }, [canPreview, hoveredNodeId, onPreviewNode, revision]);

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
