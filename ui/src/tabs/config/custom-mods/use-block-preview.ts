import type { BuildView, IpcClient, StatDelta } from "../../../backend/types";
import { useEffect, useState } from "react";
import { useShowDiffs } from "../../../shared/diff-visibility/diff-visibility";

const PREVIEW_DEBOUNCE_MS = 80;

interface BlockPreviewRequest {
  readonly load: IpcClient["previewCustomModBlock"];
  readonly build: BuildView;
  /** Index of the hovered block, or `undefined` when no preview should run. */
  readonly index: number | undefined;
  /** The enabled state that clicking the checkbox would set. */
  readonly enabled: boolean;
}

interface PreviewEntry {
  readonly build: BuildView;
  readonly index: number;
  readonly enabled: boolean;
  readonly deltas: readonly StatDelta[];
}

async function loadDeltas(
  load: IpcClient["previewCustomModBlock"],
  index: number,
  enabled: boolean,
): Promise<readonly StatDelta[]> {
  try {
    return await load(index, enabled);
  } catch {
    return [];
  }
}

/**
 * The stat change of toggling a custom modifier block's enable checkbox, as upstream shows it on
 * hover (`ConfigTab.lua:64-79`). Ctrl+D hides it.
 */
function useBlockPreview({
  load,
  build,
  index,
  enabled,
}: BlockPreviewRequest): readonly StatDelta[] | undefined {
  const showDiffs = useShowDiffs();
  const [entry, setEntry] = useState<PreviewEntry>();

  useEffect(() => {
    let active = true;
    async function update(target: number): Promise<void> {
      const deltas = await loadDeltas(load, target, enabled);
      if (active) {
        setEntry({ build, deltas, enabled, index: target });
      }
    }
    const timer = globalThis.setTimeout(() => {
      if (showDiffs && index !== undefined) {
        void update(index);
      }
    }, PREVIEW_DEBOUNCE_MS);
    return (): void => {
      active = false;
      globalThis.clearTimeout(timer);
    };
  }, [build, enabled, index, load, showDiffs]);

  if (!showDiffs || entry === undefined) {
    return undefined;
  }
  if (entry.index !== index || entry.enabled !== enabled || entry.build !== build) {
    return undefined;
  }
  return entry.deltas;
}

export { useBlockPreview };
