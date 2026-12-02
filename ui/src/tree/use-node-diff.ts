// Indexes, zero, one, and geometry or format values read clearer as literals.

import { useEffect, useState } from "react";
import type { NodeDiffPreview } from "../backend/types";

const PREVIEW_DEBOUNCE_MS = 80;

/** Debounces `previewNodeToggle` for the hovered passive node and drops stale responses. */
function useNodeDiff(
  hoveredNodeId: number | undefined,
  canPreview: boolean,
  onPreviewNode: ((nodeId: number) => Promise<NodeDiffPreview>) | undefined,
): NodeDiffPreview | undefined {
  const [preview, setPreview] = useState<NodeDiffPreview>();

  useEffect(() => {
    let active = true;
    if (hoveredNodeId === undefined || !canPreview || onPreviewNode === undefined) {
      return (): void => {
        active = false;
      };
    }
    const targetId = hoveredNodeId;
    const previewFn = onPreviewNode;
    async function load(): Promise<void> {
      try {
        const next = await previewFn(targetId);
        if (active) {
          setPreview(next);
        }
      } catch {
        if (active) {
          setPreview(undefined);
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
  }, [canPreview, hoveredNodeId, onPreviewNode]);

  if (!canPreview || preview?.node_id !== hoveredNodeId) {
    return undefined;
  }
  return preview;
}

export { useNodeDiff };
