import { useEffect, useState } from "react";
import type { TreeSpecTooltip } from "../../../backend/types/tree/specs";

type LoadSpecTooltip = (specIndex: number) => Promise<TreeSpecTooltip>;

interface Loaded {
  readonly key: string;
  readonly tooltip: TreeSpecTooltip | undefined;
}

/**
 * The tooltip of the hovered spec. `revision` changes with each edit of the build, so a tooltip
 * of an older build does not show.
 */
function useSpecTooltip(
  load: LoadSpecTooltip | undefined,
  specIndex: number | undefined,
  revision: string,
): TreeSpecTooltip | undefined {
  const key = `${revision}:${specIndex}`;
  const [loaded, setLoaded] = useState<Loaded>();
  useEffect(() => {
    let live = true;
    async function fetchTooltip(source: LoadSpecTooltip, index: number): Promise<void> {
      try {
        const tooltip = await source(index);
        if (live) {
          setLoaded({ key, tooltip });
        }
      } catch {
        if (live) {
          setLoaded({ key, tooltip: undefined });
        }
      }
    }
    if (load !== undefined && specIndex !== undefined) {
      void fetchTooltip(load, specIndex);
    }
    return (): void => {
      live = false;
    };
  }, [key, load, specIndex]);
  if (loaded?.key !== key) {
    return undefined;
  }
  return loaded.tooltip;
}

export { useSpecTooltip };
export type { LoadSpecTooltip };
