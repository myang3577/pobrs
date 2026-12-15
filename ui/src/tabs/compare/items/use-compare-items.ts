// The state and the actions of the Items view of the Compare tab.

// Tauri IPC takes JSON null for "keep the current set". A short ternary picks the card ID.
/* oxlint-disable unicorn/no-null, eslint/no-ternary */

import type { ItemRow, ItemSide } from "./item-rows";
import { equipmentRows, jewelRows } from "./item-rows";
import type { CompareViewProps } from "../compare-view-props";
import type { CopyActions } from "./CopyButtons";
import type { SocketHover } from "./CompareItemRow";
import { useEquipPreview } from "./hover/use-equip-preview";
import { useState } from "react";

/** The item whose card shows. */
interface Preview {
  readonly side: ItemSide;
  /** The ID of an item of the active build, whose card the backend computed. */
  readonly itemId: number | undefined;
  /** The bounds of the hovered name, next to which the card shows. */
  readonly anchor: DOMRect;
}

/** The jewel socket whose label the user hovers. */
interface SocketPreview {
  readonly node: number;
  /** The bounds of the hovered label, above which the tree shows. */
  readonly anchor: DOMRect;
}

interface CompareItemsState {
  readonly equipment: readonly ItemRow[];
  readonly jewels: readonly ItemRow[];
  readonly expanded: boolean;
  readonly setExpanded: (expanded: boolean) => void;
  readonly preview: Preview | undefined;
  readonly handlePreview: (side: ItemSide, primary: boolean, anchor: HTMLElement) => void;
  readonly handleHidePreview: () => void;
  /** The copies of a compared item, and the preview of "Equip". */
  readonly copy: CopyActions;
  readonly selectItemSet: (primary: boolean, id: number) => void;
  readonly selectTreeSet: (primary: boolean, id: number) => void;
  /** The stat changes of the hovered "Equip". */
  readonly equip: ReturnType<typeof useEquipPreview>;
  readonly socket: SocketPreview | undefined;
  readonly socketHover: SocketHover;
}

const KEEP = { config_set: null, item_set: null, skill_set: null, tree_spec: null } as const;

function useCompareItems(props: CompareViewProps): CompareItemsState {
  const { primary, compared, index, viewState, workbench, onEditCompared } = props;
  const { itemsExpanded: expanded, setItemsExpanded: setExpanded } = viewState;
  const [preview, setPreview] = useState<Preview>();
  const [socket, setSocket] = useState<SocketPreview>();
  const equipPreview = useEquipPreview(workbench, index);
  const { edits } = workbench;
  return {
    copy: {
      handleCopy: (row, equip) => {
        void edits.handleCopyComparedItem(index, row.place, equip);
      },
      handleEquipHover: equipPreview.handleHover,
      handleEquipHoverEnd: equipPreview.handleHoverEnd,
    },
    equip: equipPreview,
    equipment: equipmentRows(primary, compared),
    expanded,
    handleHidePreview: () => {
      setPreview(undefined);
    },
    handlePreview: (side, own, anchor) => {
      // The card of a compared item comes from its text, as its ID belongs to the other build.
      setPreview({
        anchor: anchor.getBoundingClientRect(),
        itemId: own ? side.id : undefined,
        side,
      });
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
    socket,
    socketHover: {
      handleHover: (node, anchor) => {
        setSocket({ anchor: anchor.getBoundingClientRect(), node });
      },
      handleHoverEnd: () => {
        setSocket(undefined);
      },
    },
  };
}

export { useCompareItems };
export type { CompareItemsState };
