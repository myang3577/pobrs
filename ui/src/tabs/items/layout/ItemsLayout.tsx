import { DisplayItemPanel } from "../display/DisplayItemPanel";
import { EquipmentColumn } from "./EquipmentColumn";
import { ItemPool } from "../pool/ItemPool";
import type { ItemsTabProps } from "./items-tab-props";
import type { JSX } from "react";
import { SharedItemList } from "../pool/shared/SharedItemList";
import { UniqueBrowser } from "../uniques/UniqueBrowser";
import { useDisplayItemScroll } from "./use-display-item-scroll";
import type { useItemsTabState } from "../../use-items-tab";
import { useRef } from "react";

const FIRST_WEAPON_SET = 1;
const NO_SOCKETS: NonNullable<ItemsTabProps["build"]>["jewel_sockets"] = [];

/** `edit` while a build is open. */
function whenEditable<TEdit>(build: ItemsTabProps["build"], edit: TEdit): TEdit | undefined {
  if (build === undefined) {
    return undefined;
  }
  return edit;
}

/**
 * The 3 columns of upstream `ItemsTab`: the equipment slots; the item list and the item databases;
 * the display item, or the item creation buttons and the shared items.
 */
function ItemsLayout({
  tab,
  view,
}: {
  readonly tab: ItemsTabProps;
  readonly view: ReturnType<typeof useItemsTabState>;
}): JSX.Element {
  const { build, edits, loaded } = tab;
  const canEdit = build !== undefined;
  const { openers } = view;
  const panelRef = useRef<HTMLElement>(null);
  useDisplayItemScroll(
    panelRef,
    build !== undefined && build.display_item !== null,
    openers.openCount,
  );
  return (
    <section ref={panelRef} aria-label="Items" className="tab-panel">
      <div className="items-layout">
        <EquipmentColumn
          tab={tab}
          game={view.activeGame}
          build={build}
          slots={view.equipmentSlots}
          onOpenItem={openers.handleOpenBuildItem}
        />
        <div className="items-inventory">
          <ItemPool
            game={view.activeGame}
            allItems={view.allItems}
            jewelSockets={build?.jewel_sockets ?? NO_SOCKETS}
            sets={view.setNames}
            weaponSet={build?.weapon_set ?? FIRST_WEAPON_SET}
            canEdit={canEdit}
            onAddItem={edits.handleAddItem}
            onAddSharedItem={edits.handleAddSharedItem}
            onOpenItem={openers.handleOpenBuildItem}
            onDeleteItem={edits.handleDeleteItem}
            onDeleteItems={edits.handleDeleteItems}
            onSortItems={edits.handleSortItemList}
            onEquipPoolItem={edits.handleEquipPoolItem}
            onUnequipSlot={edits.handleUnequipSlot}
            onMoveItem={edits.handleMoveItem}
          />
          <UniqueBrowser
            game={view.activeGame}
            character={view.character}
            listRares={tab.listRares}
            listViscera={tab.listViscera}
            loaded={loaded}
            listUniques={tab.listUniques}
            disabled={!canEdit}
            weaponSet={build?.weapon_set ?? FIRST_WEAPON_SET}
            onPick={openers.handleOpenItemText}
            onDirectEquip={whenEditable(build, edits.handleEquipCustomItem)}
            onAddToPool={whenEditable(build, edits.handleAddItem)}
          />
        </div>
        <div className="items-details">
          <DisplayItemPanel tab={tab} view={view} />
          {build !== undefined && build.display_item === null && (
            <SharedItemList
              game={view.activeGame}
              shared={view.shared}
              onOpen={openers.handleOpenItemText}
            />
          )}
        </div>
      </div>
    </section>
  );
}

export { ItemsLayout };
