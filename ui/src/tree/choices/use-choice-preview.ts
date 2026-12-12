// Promises are mutable types that the rule rejects.

import { useEffect, useState } from "react";
import type { NodeDiffPreview } from "../../backend/types";
import { useShowDiffs } from "../../shared/diff-visibility/diff-visibility";

const PREVIEW_DEBOUNCE_MS = 80;

type PreviewLoader = (id: string) => Promise<NodeDiffPreview>;

interface ChoicePreviewOptions {
  /** The node of the choices. A preview of another node is stale. */
  readonly scope: string;
  readonly activeId: string | undefined;
  readonly hoveredId: string | undefined;
  readonly load: PreviewLoader | undefined;
}

interface PreviewEntry {
  readonly key: string;
  readonly preview: NodeDiffPreview | undefined;
}

/** The preview, or `undefined` when the backend cannot calculate it. */
async function loadEntry(key: string, id: string, load: PreviewLoader): Promise<PreviewEntry> {
  try {
    return { key, preview: await load(id) };
  } catch {
    return { key, preview: undefined };
  }
}

/** The stat change of the hovered choice. Ctrl+D hides it. */
function useChoicePreview(options: ChoicePreviewOptions): NodeDiffPreview | undefined {
  const { scope, activeId, hoveredId, load } = options;
  const showDiffs = useShowDiffs();
  const [entry, setEntry] = useState<PreviewEntry>();
  const key = JSON.stringify([showDiffs, scope, activeId, hoveredId]);

  useEffect(() => {
    let active = true;
    async function update(id: string, loader: PreviewLoader): Promise<void> {
      const next = await loadEntry(key, id, loader);
      if (active) {
        setEntry(next);
      }
    }
    const timer = globalThis.setTimeout(() => {
      if (showDiffs && hoveredId !== undefined && hoveredId !== activeId && load !== undefined) {
        void update(hoveredId, load);
      }
    }, PREVIEW_DEBOUNCE_MS);
    return (): void => {
      active = false;
      globalThis.clearTimeout(timer);
    };
  }, [activeId, hoveredId, key, load, showDiffs]);

  // The key has each input, so an entry of another hover or a hidden diff does not match.
  if (entry?.key !== key) {
    return undefined;
  }
  return entry.preview;
}

export { useChoicePreview };
