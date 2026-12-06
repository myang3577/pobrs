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
import type { AnointRanking } from "./anoint/anoint-rank-settings";
import { BaseSwapPicker } from "./BaseSwapPicker";
import { CatalystInfluenceControls } from "./CatalystInfluenceControls";
import { CustomModBuilder } from "./CustomModBuilder";
import { IdentityFlagsSection } from "./IdentityFlagsSection";
import type { JSX } from "react";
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
  readonly anointRanking?: AnointRanking | undefined;
  readonly disabled: boolean;
  readonly open?: boolean | undefined;
  readonly onOpenChange?: ((open: boolean) => void) | undefined;
  readonly onUpdateCraft: (itemId: number, patch: ItemCraftPatch) => Promise<boolean>;
}

function anointRankingWhenLoaded(
  loaded: boolean,
  anointRanking: AnointRanking | undefined,
): AnointRanking | undefined {
  if (!loaded) {
    return undefined;
  }
  return anointRanking;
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
  anointRanking,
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
              game={game}
              anoint={craftState.anoint}
              notables={resolvedNotables}
              buildRevision={buildRevision}
              anointRanking={anointRankingWhenLoaded(loaded, anointRanking)}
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
