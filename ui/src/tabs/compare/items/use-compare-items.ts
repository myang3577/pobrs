// The state and the actions of the Items view of the Compare tab.

// Tauri IPC takes JSON null for "keep the current set". A short ternary picks the card ID.
/* oxlint-disable unicorn/no-null, eslint/no-ternary */

import type { ItemRow, ItemSide } from "./item-rows";
import { equipmentRows, jewelRows } from "./item-rows";
import type { CompareViewProps } from "../compare-view-props";
import { useState } from "react";

/** The item whose card shows. */
interface Preview {
  readonly side: ItemSide;
  /** The ID of an item of the active build, whose card the backend computed. */
  readonly itemId: number | undefined;
}

interface CompareItemsState {
  readonly equipment: readonly ItemRow[];
  readonly jewels: readonly ItemRow[];
  readonly expanded: boolean;
  readonly setExpanded: (expanded: boolean) => void;
  readonly preview: Preview | undefined;
  readonly handlePreview: (side: ItemSide, primary: boolean) => void;
  readonly handleHidePreview: () => void;
  readonly handleCopy: (row: ItemRow, equip: boolean) => void;
  readonly selectItemSet: (primary: boolean, id: number) => void;
  readonly selectTreeSet: (primary: boolean, id: number) => void;
}

const KEEP = { config_set: null, item_set: null, skill_set: null, tree_spec: null } as const;

function useCompareItems(props: CompareViewProps): CompareItemsState {
  const { primary, compared, index, workbench, onEditCompared } = props;
  const [expanded, setExpanded] = useState(false);
  const [preview, setPreview] = useState<Preview>();
  const { edits } = workbench;
  return {
    equipment: equipmentRows(primary, compared),
    expanded,
    handleCopy: (row, equip) => {
      void edits.handleCopyComparedItem(index, row.place, equip);
    },
    handleHidePreview: () => {
      setPreview(undefined);
    },
    handlePreview: (side, own) => {
      // The card of a compared item comes from its text, as its ID belongs to the other build.
      setPreview({ itemId: own ? side.id : undefined, side });
    },
    jewels: jewelRows(primary, compared),
    preview,
    selectItemSet: (own, id) => {
      if (own) {
        void edits.handleSetActiveItemSet(id);
      } else {
        void onEditCompared({ kind: "sets", selection: { ...KEEP, item_set: id } });
      }
    },
    selectTreeSet: (own, id) => {
      if (own) {
        void edits.handleSetActiveSpec(id);
      } else {
        void onEditCompared({ kind: "sets", selection: { ...KEEP, tree_spec: id } });
      }
    },
    setExpanded,
  };
}

export { useCompareItems };
