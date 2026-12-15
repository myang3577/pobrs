// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { AnchoredPopover } from "./AnchoredPopover";
import type { BuildView } from "../../../../backend/types";
import type { CompareItemsState } from "../use-compare-items";
import { EquipPreview } from "./EquipPreview";
import { ItemCard } from "../../../items/card/ItemCard";
import type { JSX } from "react";
import { SocketTreePreview } from "../../../../tree/draw/scene/SocketTreePreview";
import type { Workbench } from "../../../../state/use-workbench";

interface ItemPreviewsProps {
  readonly state: CompareItemsState;
  /** The active build. */
  readonly build: BuildView;
  readonly workbench: Workbench;
}

/**
 * The hover previews of the Items view, next to what the user hovers as upstream draws them: the
 * stat changes left of "Equip", the tree above a jewel socket label, and an item card beside its
 * name.
 */
function ItemPreviews({ state, build, workbench }: ItemPreviewsProps): JSX.Element {
  const { equip, preview, socket } = state;
  return (
    <>
      {equip.row !== undefined && equip.anchor !== undefined && (
        <AnchoredPopover
          anchor={equip.anchor}
          placement="left"
          label="Equip preview"
          className="item-diff-preview"
        >
          <EquipPreview row={equip.row} preview={equip.preview} error={equip.error} />
        </AnchoredPopover>
      )}
      {socket !== undefined && (
        <AnchoredPopover anchor={socket.anchor} placement="above" label="Socket preview">
          <SocketTreePreview build={build} workbench={workbench} socket={socket.node} />
        </AnchoredPopover>
      )}
      {preview !== undefined && (
        <AnchoredPopover anchor={preview.anchor} placement="beside" label="Item preview">
          <ItemCard raw={preview.side.raw} itemId={preview.itemId} label={preview.side.title} />
        </AnchoredPopover>
      )}
    </>
  );
}

export { ItemPreviews };
