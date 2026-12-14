// Promises are mutable types that the rule rejects.

import type { BuildView, IpcClient, StatDelta } from "../../../../backend/types";
import { useEffect, useState } from "react";
import { useShowDiffs } from "../../../../shared/diff-visibility/diff-visibility";

const PREVIEW_DEBOUNCE_MS = 80;

interface CheckPreviewRequest {
  readonly load: IpcClient["previewConfigCheck"];
  readonly build: BuildView;
  /** The hovered checkbox, or `undefined` without a preview. */
  readonly id: string | undefined;
  /** The value that a click on the checkbox sets. */
  readonly value: boolean;
}

interface PreviewEntry {
  readonly build: BuildView;
  readonly id: string;
  readonly value: boolean;
  readonly deltas: readonly StatDelta[];
}

/** The deltas, or none when the backend cannot calculate them. */
async function loadDeltas(
  load: IpcClient["previewConfigCheck"],
  id: string,
  value: boolean,
): Promise<readonly StatDelta[]> {
  try {
    return await load(id, value);
  } catch {
    return [];
  }
}

/**
 * The stat change of a click on the hovered checkbox, as the tooltip of upstream shows it. Ctrl+D
 * hides it.
 */
function useCheckPreview(request: CheckPreviewRequest): readonly StatDelta[] | undefined {
  const { load, build, id, value } = request;
  const showDiffs = useShowDiffs();
  const [entry, setEntry] = useState<PreviewEntry>();

  useEffect(() => {
    let active = true;
    async function update(target: string): Promise<void> {
      const deltas = await loadDeltas(load, target, value);
      if (active) {
        setEntry({ build, deltas, id: target, value });
      }
    }
    const timer = globalThis.setTimeout(() => {
      if (showDiffs && id !== undefined) {
        void update(id);
      }
    }, PREVIEW_DEBOUNCE_MS);
    return (): void => {
      active = false;
      globalThis.clearTimeout(timer);
    };
  }, [build, id, load, showDiffs, value]);

  // A preview of another checkbox, value, or build does not match.
  if (!showDiffs || entry === undefined) {
    return undefined;
  }
  if (entry.id !== id || entry.value !== value || entry.build !== build) {
    return undefined;
  }
  return entry.deltas;
}

export { useCheckPreview };
