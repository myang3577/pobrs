// Inline handlers are idiomatic React; option slices read clearer as literals.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly craft state and catalog arrays.

import type {
  BaseItemOption,
  Game,
  ItemCraftPatch,
  ItemCraftState,
  TreeGraphView,
} from "../../../../backend/types";
import { useMemo, useState } from "react";
import type { AnointOption } from "./tree-notables";
import { AnointPicker } from "./AnointPicker";
import { BaseSwapPicker } from "./BaseSwapPicker";
import { CatalystInfluenceControls } from "./CatalystInfluenceControls";
import { CustomModBuilder } from "./CustomModBuilder";
import { IdentityFlagsSection } from "./IdentityFlagsSection";
import type { JSX } from "react";
import type { RankAnointsFn } from "./anoint/use-anoint-ranking";
import { treeNotablesOf } from "./tree-notables";

interface ItemCraftWorkbenchProps {
  readonly game: Game;
  readonly loaded: boolean;
  readonly buildRevision?: number | undefined;
  readonly itemId: number;
  readonly craftState: ItemCraftState;
  readonly notables?: readonly AnointOption[] | undefined;
  readonly tree?: TreeGraphView | undefined;
  readonly listBaseItems?: ((game: Game) => Promise<readonly BaseItemOption[]>) | undefined;
  readonly rankAnoints?: RankAnointsFn | undefined;
  readonly disabled: boolean;
  readonly open?: boolean | undefined;
  readonly onOpenChange?: ((open: boolean) => void) | undefined;
  readonly onUpdateCraft: (itemId: number, patch: ItemCraftPatch) => Promise<boolean>;
}

function rankAnointsWhenLoaded(
  loaded: boolean,
  rankAnoints: RankAnointsFn | undefined,
): RankAnointsFn | undefined {
  if (!loaded) {
    return undefined;
  }
  return rankAnoints;
}

/** Collapsible structured crafting workbench for equipped and pool items. */
function ItemCraftWorkbench({
  game,
  loaded,
  buildRevision,
  itemId,
  craftState,
  notables,
  tree,
  listBaseItems,
  rankAnoints,
  disabled,
  open: controlledOpen,
  onOpenChange,
  onUpdateCraft,
}: ItemCraftWorkbenchProps): JSX.Element {
  const [uncontrolledOpen, setUncontrolledOpen] = useState(false);
  const open = controlledOpen ?? uncontrolledOpen;
  const setOpen = onOpenChange ?? setUncontrolledOpen;
  const resolvedNotables = useMemo(() => notables ?? treeNotablesOf(tree), [notables, tree]);

  async function applyPatch(patch: ItemCraftPatch): Promise<boolean> {
    return onUpdateCraft(itemId, patch);
  }

  return (
    <div className="item-control-section craft-workbench" aria-label="Item crafting workbench">
      <div className="craft-header">
        <button
          type="button"
          aria-expanded={open}
          onClick={() => {
            setOpen(!open);
          }}
        >
          Craft item
        </button>
      </div>
      {open && (
        <div className="craft-body">
          <IdentityFlagsSection
            game={game}
            craftState={craftState}
            disabled={disabled}
            onPatch={applyPatch}
          />
          {listBaseItems !== undefined && (
            <BaseSwapPicker
              game={game}
              loaded={loaded}
              currentBase={craftState.base_name}
              disabled={disabled}
              listBaseItems={listBaseItems}
              onSelectBase={async (baseName) => applyPatch({ base_name: baseName })}
            />
          )}
          {craftState.can_anoint && (
            <AnointPicker
              anoint={craftState.anoint}
              notables={resolvedNotables}
              buildRevision={buildRevision}
              rankAnoints={rankAnointsWhenLoaded(loaded, rankAnoints)}
              disabled={disabled}
              onChange={async (notable) => applyPatch({ anoint: notable })}
            />
          )}
          <CatalystInfluenceControls
            game={game}
            craftState={craftState}
            disabled={disabled}
            onPatch={applyPatch}
          />
          <CustomModBuilder mods={craftState.mods} disabled={disabled} onPatch={applyPatch} />
        </div>
      )}
    </div>
  );
}

export { ItemCraftWorkbench };
