// Inline handlers are idiomatic React.

// Props carry readonly build views and callbacks.

import type { BuildItemView, Game } from "../../../backend/types";
import { ItemConfirmModal } from "./list/ItemConfirmModal";
import type { ItemEditContext } from "../ItemControls";
import type { JSX } from "react";
import type { PendingConfirm } from "./use-pool-actions";
import { PoolItemEditor } from "./PoolItemEditor";
import { useState } from "react";

const INITIAL_REVISION = 0;

interface PoolItemOverlaysProps {
  readonly edit: Omit<
    ItemEditContext,
    "affixOpen" | "craftOpen" | "onAffixOpenChange" | "onCraftOpenChange"
  > & { readonly buildRevision?: number | undefined };
  readonly game: Game;
  readonly editingItem: BuildItemView | undefined;
  readonly confirm: PendingConfirm | undefined;
  readonly onSave: (itemId: number, rawText: string) => Promise<boolean>;
  readonly onCloseEditor: () => void;
  readonly onCloseConfirm: () => void;
}

/** Inline item editor and deletion confirmation dialogs owned by `ItemPool`. */
function PoolItemOverlays(props: PoolItemOverlaysProps): JSX.Element {
  const [craftOpen, setCraftOpen] = useState(false);
  const [affixOpen, setAffixOpen] = useState(false);
  const { confirm, edit, editingItem } = props;

  return (
    <>
      {editingItem !== undefined && (
        <PoolItemEditor
          key={editingItem.id}
          affixOpen={affixOpen}
          availableItemAffixes={edit.availableItemAffixes}
          buildRevision={edit.buildRevision ?? INITIAL_REVISION}
          controlHandlers={edit.controlHandlers}
          craftOpen={craftOpen}
          game={props.game}
          item={editingItem}
          listBaseItems={edit.listBaseItems}
          loaded={edit.loaded ?? false}
          onAffixOpenChange={setAffixOpen}
          onClose={props.onCloseEditor}
          onCraftOpenChange={setCraftOpen}
          onSave={props.onSave}
          rankAnoints={edit.rankAnoints}
          anointRankSettings={edit.anointRankSettings}
          runesCatalog={edit.runesCatalog}
          tree={edit.tree}
        />
      )}
      {confirm !== undefined && (
        <ItemConfirmModal
          title={confirm.title}
          message={confirm.message}
          onConfirm={confirm.handleConfirm}
          onClose={props.onCloseConfirm}
        />
      )}
    </>
  );
}

export { PoolItemOverlays };
