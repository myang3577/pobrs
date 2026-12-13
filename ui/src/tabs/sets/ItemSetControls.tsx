// The first item set has ID 1.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildEdits } from "../../state/edits/use-build-edits";
import type { BuildView } from "../../backend/types";
import type { JSX } from "react";
import { SetSelector } from "./SetSelector";
import { WeaponSwapToggle } from "../items/WeaponSwapToggle";

interface ItemSetControlsProps {
  readonly build: BuildView | undefined;
  readonly edits: BuildEdits;
}

/** The item set selector and, with a build, the weapon swap toggle of the active item set. */
function ItemSetControls({ build, edits }: ItemSetControlsProps): JSX.Element {
  return (
    <div className="set-controls">
      <SetSelector
        kind="item_set"
        label="Item Set"
        sets={build?.item_sets ?? []}
        active={build?.active_item_set ?? 1}
        onSelect={edits.handleSetActiveItemSet}
        onCreate={edits.handleCreateSet}
        onDuplicate={edits.handleDuplicateSet}
        onRename={edits.handleRenameSet}
        onDelete={edits.handleDeleteSet}
        onMove={edits.handleMoveSet}
      />
      {build !== undefined && (
        <WeaponSwapToggle
          weaponSet={build.weapon_set}
          weaponSetCount={build.weapon_set_count}
          disabled={false}
          onSelect={edits.handleSetWeaponSet}
        />
      )}
    </div>
  );
}

export { ItemSetControls };
