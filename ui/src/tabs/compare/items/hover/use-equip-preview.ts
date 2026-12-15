// The stat changes of "Equip" of the hovered compared item.

import { useEffect, useState } from "react";
import type { ItemDiffPreview } from "../../../../backend/types";
import type { ItemRow } from "../item-rows";
import type { Workbench } from "../../../../state/use-workbench";
import { errorMessage } from "../../../../backend/ipc";

interface LoadedPreview {
  readonly row: ItemRow;
  readonly preview: ItemDiffPreview | undefined;
  readonly error: string | undefined;
}

interface EquipPreviewState {
  /** The hovered row. `undefined` when no "Equip" is hovered. */
  readonly row: ItemRow | undefined;
  /** The bounds of the hovered "Equip". */
  readonly anchor: DOMRect | undefined;
  readonly preview: ItemDiffPreview | undefined;
  readonly error: string | undefined;
  readonly handleHover: (row: ItemRow, anchor: HTMLElement) => void;
  readonly handleHoverEnd: () => void;
}

/** The loaded preview, if it is of `row`. */
function currentPreview(
  loaded: LoadedPreview | undefined,
  row: ItemRow | undefined,
): LoadedPreview | undefined {
  if (loaded?.row !== row) {
    return undefined;
  }
  return loaded;
}

/** Calculates the stat changes of "Equip" of the row that the user hovers. */
function useEquipPreview(workbench: Workbench, index: number): EquipPreviewState {
  const [hovered, setHovered] = useState<{ readonly row: ItemRow; readonly anchor: DOMRect }>();
  const row = hovered?.row;
  const [loaded, setLoaded] = useState<LoadedPreview>();
  const { compare } = workbench;
  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      if (row === undefined) {
        return;
      }
      try {
        const preview = await compare.previewComparedItem(index, row.place);
        if (current) {
          setLoaded({ error: undefined, preview, row });
        }
      } catch (error) {
        if (current) {
          setLoaded({ error: errorMessage(error), preview: undefined, row });
        }
      }
    }
    void load();
    return (): void => {
      current = false;
    };
  }, [compare, index, row]);
  const shown = currentPreview(loaded, row);
  return {
    anchor: hovered?.anchor,
    error: shown?.error,
    handleHover: (next, anchor) => {
      setHovered({ anchor: anchor.getBoundingClientRect(), row: next });
    },
    handleHoverEnd: () => {
      setHovered(undefined);
    },
    preview: shown?.preview,
    row,
  };
}

export { useEquipPreview };
