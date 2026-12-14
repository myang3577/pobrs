// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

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

/** The hover previews of the Items view: "Equip", a jewel socket, and an item card. */
function ItemPreviews({ state, build, workbench }: ItemPreviewsProps): JSX.Element {
  const { equip, preview, socket } = state;
  return (
    <>
      {equip.row !== undefined && (
        <EquipPreview row={equip.row} preview={equip.preview} error={equip.error} />
      )}
      {socket !== undefined && (
        <aside className="compare-item-preview" aria-label="Socket preview">
          <SocketTreePreview build={build} workbench={workbench} socket={socket} />
        </aside>
      )}
      {preview !== undefined && (
        <aside className="compare-item-preview" aria-label="Item preview">
          <ItemCard raw={preview.side.raw} itemId={preview.itemId} label={preview.side.title} />
        </aside>
      )}
    </>
  );
}

export { ItemPreviews };
