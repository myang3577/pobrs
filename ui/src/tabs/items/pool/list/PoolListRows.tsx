// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.

// Props and collections are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, Game } from "../../../../backend/types";
import { CardLayout } from "../../card/CardLayout";
import type { JSX } from "react";
import type { PoolCommands } from "./use-pool-commands";
import { PoolItemRow } from "./PoolItemRow";
import type { SetNames } from "../use-pool-actions";
import type { useItemComparisons } from "../../card/computed/use-item-comparisons";

const EMPTY_LENGTH = 0;

const EMPTY_LIST_TEXT =
  "This is the list of items that have been added to this build. You can add items to this list " +
  "by dragging them from one of the other lists, or by clicking 'Add to build' when viewing an item.";

interface PoolListRowsProps {
  readonly game: Game;
  readonly totalItems: number;
  readonly visible: readonly BuildItemView[];
  readonly selectedId: number | undefined;
  readonly previewed: BuildItemView | undefined;
  readonly hoverDiffs: ReturnType<typeof useItemComparisons>;
  readonly weaponSet: number;
  readonly canEdit: boolean;
  readonly canReorder: boolean;
  readonly socketedIds: ReadonlySet<number>;
  readonly sets: SetNames;
  readonly commands: PoolCommands;
  readonly onSelect: (itemId: number) => void;
  readonly onHover: (item: BuildItemView) => void;
  readonly onHoverEnd: () => void;
  readonly onEdit: (itemId: number) => void;
  readonly onRequestDelete: (item: BuildItemView) => void;
}

function emptyPoolMessage(totalItems: number): string {
  if (totalItems === EMPTY_LENGTH) {
    return EMPTY_LIST_TEXT;
  }
  return "No items match the selected filter.";
}

function movableOrder(
  canReorder: boolean,
  moveItem: PoolCommands["handleMoveItem"],
): PoolCommands["handleMoveItem"] {
  if (!canReorder) {
    return undefined;
  }
  return moveItem;
}

/** The item list body and empty state of `ItemPool`, wrapped with its hover stat-diff card. */
function PoolListRows(props: PoolListRowsProps): JSX.Element {
  const { commands, previewed } = props;
  const handleMoveBefore = movableOrder(props.canReorder, commands.handleMoveItem);

  return (
    <>
      {props.visible.length === EMPTY_LENGTH && (
        <p className="muted">{emptyPoolMessage(props.totalItems)}</p>
      )}
      <CardLayout
        raw={previewed?.raw}
        base={previewed?.craft_state}
        itemId={previewed?.id}
        diffs={props.hoverDiffs}
        floating
      >
        <ul className="item-pool-list" aria-label="Pool items">
          {props.visible.map((item) => (
            <PoolItemRow
              key={item.id}
              game={props.game}
              item={item}
              selected={props.selectedId === item.id}
              weaponSet={props.weaponSet}
              canEdit={props.canEdit}
              socketedIds={props.socketedIds}
              sets={props.sets}
              onSelect={props.onSelect}
              onHover={props.onHover}
              onHoverEnd={props.onHoverEnd}
              onEdit={props.onEdit}
              onEquipToSlot={commands.handleEquipPoolItem}
              onUnequipSlot={commands.handleUnequipSlot}
              onRequestDelete={props.onRequestDelete}
              onMoveBefore={handleMoveBefore}
              onDropCatalog={commands.handleDropCatalog}
              onDropShared={commands.handleDropShared}
            />
          ))}
        </ul>
      </CardLayout>
    </>
  );
}

export { PoolListRows };
