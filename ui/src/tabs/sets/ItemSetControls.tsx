import { useCallback, useMemo } from "react";
import type { BuildEdits } from "../../state/edits/use-build-edits";
import { BuildSetControls } from "./BuildSetControls";
import type { BuildView } from "../../backend/types";
import type { JSX } from "react";
import type { SharedSetQueries } from "./shared/use-shared-item-sets";
import { itemSetTooltip } from "./ItemSetTooltip";

interface ItemSetControlsProps {
  readonly build: BuildView;
  readonly edits: BuildEdits;
  readonly sharedSets: SharedSetQueries;
}

/** Upstream's "Item set:" drop-down, with the items of each set on hover, and "Manage...". */
function ItemSetControls({ build, edits, sharedSets }: ItemSetControlsProps): JSX.Element {
  const { active_item_set, game, item_sets } = build;
  const { handleAddSharedItemSet, handleSetActiveItemSet } = edits;
  const shared = useMemo(
    () => ({ commands: sharedSets, game, handleAdd: handleAddSharedItemSet }),
    [game, handleAddSharedItemSet, sharedSets],
  );
  const renderTooltip = useCallback((id: number) => itemSetTooltip(build, id), [build]);

  return (
    <BuildSetControls
      kind="item_set"
      label="Item set:"
      renderTooltip={renderTooltip}
      sets={item_sets}
      active={active_item_set}
      onSelect={handleSetActiveItemSet}
      edits={edits}
      shared={shared}
    />
  );
}

export { ItemSetControls };
