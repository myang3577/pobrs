import "./items/layout/items-layout.css";
import { EquipmentSlots } from "./items/slots/equipment-slots";
import { ItemsLayout } from "./items/layout/ItemsLayout";
import type { ItemsTabProps } from "./items/layout/items-tab-props";
import type { JSX } from "react";
import { useItemsTabState } from "./use-items-tab";

/** The Items tab: equipment slots, item pool, item databases, and the item editor. */
function ItemsTab(props: ItemsTabProps): JSX.Element {
  const view = useItemsTabState(props);
  return (
    <EquipmentSlots.Provider value={view.equipmentSlots}>
      <ItemsLayout tab={props} view={view} />
    </EquipmentSlots.Provider>
  );
}

export { ItemsTab };
