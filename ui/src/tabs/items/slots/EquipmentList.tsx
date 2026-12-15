// A slot row takes its check box and note button as elements, as upstream slots own their controls.
/* oxlint-disable react-perf/jsx-no-jsx-as-prop */

import type { BuildView, Game } from "../../../backend/types";
import type { BuildEdits } from "../../../state/edits/use-build-edits";
import { ConsumableToggle } from "./controls/ConsumableToggle";
import { Fragment } from "react";
import type { JSX } from "react";
import type { PlannerNoteEdits } from "../../../shared/planner-note/use-planner-note";
import { SlotItemSelect } from "./SlotItemSelect";
import { SlotNoteButton } from "./controls/SlotNoteButton";
import { WeaponSwapToggle } from "./controls/WeaponSwapToggle";
import { equipmentRows } from "./slot-order";
import { isToggleableConsumableSlot } from "../../../header/game-metadata";

/** The first slot under upstream's "Wickerman:" header. */
const WICKERMAN_FIRST_SLOT = "Head";
const FIRST_WEAPON_SET = 1;
const NO_ITEMS: BuildView["all_items"] = [];

type EquipmentEdits = PlannerNoteEdits &
  Pick<
    BuildEdits,
    | "handleEquipCustomItem"
    | "handleEquipPoolItem"
    | "handleSetWeaponSet"
    | "handleToggleFlask"
    | "handleUnequipSlot"
  >;

interface EquipmentListProps {
  readonly game: Game;
  readonly build: BuildView | undefined;
  readonly slots: readonly string[];
  readonly edits: EquipmentEdits;
  /** Shows a copy of an item as the display item. */
  readonly onOpenItem: (itemId: number) => void;
}

/**
 * The "Equipped items:" list of upstream `ItemsTab`: one item drop-down for each slot of the
 * active weapon set and the gear sockets of their items, with flask and charm check boxes.
 */
function EquipmentList({ game, build, slots, edits, onOpenItem }: EquipmentListProps): JSX.Element {
  const rows = equipmentRows(game, slots, build?.weapon_set ?? FIRST_WEAPON_SET);
  const bySlot = new Map(build?.items.map((item) => [item.slot, item]));
  const socketedIds = new Set(build?.jewel_sockets.flatMap(({ item_id }) => item_id ?? []));
  return (
    <section className="equipment-list" aria-label="Equipped items">
      <header className="equipment-header">
        <span>Equipped items:</span>
        {build !== undefined && (
          <WeaponSwapToggle
            weaponSet={build.weapon_set}
            weaponSetCount={build.weapon_set_count}
            onSelect={edits.handleSetWeaponSet}
          />
        )}
      </header>
      {rows.map(({ label, slot }) => {
        const item = bySlot.get(slot);
        return (
          <Fragment key={slot}>
            {game === "poe1" && slot === WICKERMAN_FIRST_SLOT && <div>Wickerman:</div>}
            <SlotItemSelect
              slot={slot}
              label={label}
              item={item}
              allItems={build?.all_items ?? NO_ITEMS}
              socketedIds={socketedIds}
              before={
                isToggleableConsumableSlot(game, slot) && (
                  <ConsumableToggle
                    slot={slot}
                    active={item?.active}
                    onToggle={edits.handleToggleFlask}
                  />
                )
              }
              after={game === "poe2" && <SlotNoteButton slot={slot} edits={edits} />}
              onOpenItem={onOpenItem}
              onEquip={edits.handleEquipPoolItem}
              onEquipCustom={edits.handleEquipCustomItem}
              onUnequip={edits.handleUnequipSlot}
            />
          </Fragment>
        );
      })}
    </section>
  );
}

export { EquipmentList };
