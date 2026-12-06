// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type {
  BaseItemOption,
  BuildView,
  Game,
  RuneOption,
  UniqueItemOption,
} from "../backend/types";
import type { BuildEdits } from "../state/use-build-edits";
import { EquipCustomItemForm } from "./items/EquipCustomItemForm";
import { ItemEditor } from "./items/ItemEditor";
import { ItemList } from "./items/ItemList";
import { ItemPool } from "./items/pool/ItemPool";
import { ItemSetControls } from "./sets/ItemSetControls";
import type { JSX } from "react";
import { PaperDoll } from "./items/doll/PaperDoll";
import { useGameList } from "./use-game-list";
import { useState } from "react";

interface ItemsTabProps {
  readonly build: BuildView | undefined;
  readonly buildRevision: number;
  readonly game: Game;
  /** Whether the game data of `game` is loaded. */
  readonly loaded: boolean;
  readonly edits: BuildEdits;
  readonly listBaseItems: (game: Game) => Promise<readonly BaseItemOption[]>;
  readonly listRunes: (game: Game) => Promise<readonly RuneOption[]>;
  readonly listUniques: (game: Game) => Promise<readonly UniqueItemOption[]>;
}

/** Equipped items of the active item set, unequipped item/jewel pool, and stat-diff previews. */
function ItemsTab({
  build,
  buildRevision,
  game,
  loaded,
  edits,
  listBaseItems,
  listRunes,
  listUniques,
}: ItemsTabProps): JSX.Element {
  const activeGame = build?.game ?? game;
  const items = build?.items ?? [];
  const allItems = build?.all_items ?? [];
  const [slot, setSlot] = useState("");
  const selected = items.find((item) => item.slot === slot) ?? items[0];
  const selectedBuildItem = allItems.find((entry) => entry.id === selected?.id);
  const runes = useGameList(listRunes, activeGame, {
    enabled: build !== undefined && activeGame === "poe2",
    loaded,
  });
  return (
    <section aria-label="Items" className="tab-panel">
      <ItemSetControls build={build} edits={edits} />
      <EquipCustomItemForm
        buildRevision={buildRevision}
        game={activeGame}
        loaded={loaded}
        listBaseItems={listBaseItems}
        listUniques={listUniques}
        canEdit={build !== undefined}
        onEquip={edits.handleEquipCustomItem}
        onEquipped={setSlot}
        onPreviewEquip={edits.handlePreviewEquipItem}
      />
      {items.length === 0 && <p className="muted">No items equipped.</p>}
      <div className="items-panel">
        <div className="items-side">
          <PaperDoll
            game={activeGame}
            items={items}
            selected={selected}
            useSecondWeaponSet={build?.use_second_weapon_set ?? false}
            onSelect={setSlot}
          />
          <ItemList
            game={activeGame}
            items={items}
            selected={selected}
            onSelect={setSlot}
            onToggleFlask={edits.handleToggleFlask}
            onUnequip={edits.handleUnequipSlot}
          />
        </div>
        {selected !== undefined && (
          <ItemEditor
            key={`${selected.slot}:${selected.raw}`}
            buildRevision={buildRevision}
            game={activeGame}
            item={selected}
            controls={selectedBuildItem?.controls}
            runesCatalog={runes.items}
            controlHandlers={edits}
            onSave={edits.handleUpdateItemText}
            onPreview={edits.handlePreviewUpdateItemText}
          />
        )}
      </div>
      <ItemPool
        game={activeGame}
        allItems={allItems}
        jewelSockets={build?.jewel_sockets ?? []}
        runesCatalog={runes.items}
        controlHandlers={edits}
        canEdit={build !== undefined}
        onAddItem={edits.handleAddItem}
        onUpdateItemById={edits.handleUpdateItemById}
        onDeleteItem={edits.handleDeleteItem}
      />
    </section>
  );
}

export { ItemsTab };
