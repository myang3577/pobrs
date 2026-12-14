import type { BuildEdits } from "../../state/edits/use-build-edits";
import { BuildSetControls } from "./BuildSetControls";
import type { BuildView } from "../../backend/types";
import type { JSX } from "react";
import type { SharedSetQueries } from "./shared/use-shared-item-sets";
import { WeaponSwapToggle } from "../items/WeaponSwapToggle";
import { useMemo } from "react";

interface ItemSetControlsProps {
  readonly build: BuildView;
  readonly edits: BuildEdits;
  readonly sharedSets: SharedSetQueries;
}

function ItemSetControls({ build, edits, sharedSets }: ItemSetControlsProps): JSX.Element {
  const { active_item_set, game, item_sets, weapon_set, weapon_set_count } = build;
  const { handleAddSharedItemSet, handleSetActiveItemSet, handleSetWeaponSet } = edits;
  const shared = useMemo(
    () => ({ commands: sharedSets, game, handleAdd: handleAddSharedItemSet }),
    [game, handleAddSharedItemSet, sharedSets],
  );

  return (
    <div className="set-controls">
      <BuildSetControls
        kind="item_set"
        label="Item Set"
        sets={item_sets}
        active={active_item_set}
        onSelect={handleSetActiveItemSet}
        edits={edits}
        shared={shared}
      />
      <WeaponSwapToggle
        weaponSet={weapon_set}
        weaponSetCount={weapon_set_count}
        disabled={false}
        onSelect={handleSetWeaponSet}
      />
    </div>
  );
}

export { ItemSetControls };
