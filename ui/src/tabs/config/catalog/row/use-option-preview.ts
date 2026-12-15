// Promises are mutable types that the rule rejects.

import type { BuildView, IpcClient, StatDelta } from "../../../../backend/types";
import { useEffect, useState } from "react";
import type { ConfigScalar } from "../../../../backend/types/config";
import { useShowDiffs } from "../../../../shared/diff-visibility/diff-visibility";

const PREVIEW_DEBOUNCE_MS = 80;

/** A value of a config option to preview. */
interface PreviewTarget {
  readonly id: string;
  readonly value: ConfigScalar;
}

interface OptionPreviewRequest {
  readonly load: IpcClient["previewConfigValue"];
  readonly build: BuildView;
  /** The value that a click sets, or `undefined` without a preview. */
  readonly target: PreviewTarget | undefined;
}

interface PreviewEntry extends PreviewTarget {
  readonly build: BuildView;
  readonly deltas: readonly StatDelta[];
}

/** The deltas, or none when the backend cannot calculate them. */
async function loadDeltas(
  load: IpcClient["previewConfigValue"],
  { id, value }: PreviewTarget,
): Promise<readonly StatDelta[]> {
  try {
    return await load(id, value);
  } catch {
    return [];
  }
}

/**
 * The stat change of a click on the hovered checkbox or list entry, as the tooltip of upstream
 * shows it. Ctrl+D hides it.
 */
function useOptionPreview({
  load,
  build,
  target,
}: OptionPreviewRequest): readonly StatDelta[] | undefined {
  const id = target?.id;
  const value = target?.value;
  const showDiffs = useShowDiffs();
  const [entry, setEntry] = useState<PreviewEntry>();

  useEffect(() => {
    let active = true;
    async function update(next: PreviewTarget): Promise<void> {
      const deltas = await loadDeltas(load, next);
      if (active) {
        setEntry({ ...next, build, deltas });
      }
    }
    const timer = globalThis.setTimeout(() => {
      if (showDiffs && id !== undefined && value !== undefined) {
        void update({ id, value });
      }
    }, PREVIEW_DEBOUNCE_MS);
    return (): void => {
      active = false;
      globalThis.clearTimeout(timer);
    };
  }, [build, id, load, showDiffs, value]);

  // A preview of another option, value, or build does not match.
  if (
    !showDiffs ||
    entry === undefined ||
    entry.id !== id ||
    entry.value !== value ||
    entry.build !== build
  ) {
    return undefined;
  }
  return entry.deltas;
}

export { useOptionPreview };
export type { PreviewTarget };
