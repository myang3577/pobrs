// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Zero, one, and 1-based positions read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, NamedLoadout } from "../../../backend/types";
import type { JSX } from "react";
import { useState } from "react";

interface LoadoutManageListProps {
  readonly build: BuildView;
  readonly loadouts: readonly NamedLoadout[];
  readonly selectedName: string | undefined;
  readonly busy: boolean;
  readonly onSelect: (name: string) => void;
  readonly onActivate: (loadout: NamedLoadout) => void;
  readonly onRenameKey: (name: string) => void;
  readonly onReorder: (from: number, to: number) => void;
}

function isCurrentLoadout(build: BuildView, loadout: NamedLoadout): boolean {
  return (
    loadout.tree_spec === build.active_spec &&
    loadout.item_set === build.active_item_set &&
    loadout.skill_set === build.active_skill_set &&
    loadout.config_set === build.active_config_set
  );
}

/** Row text matching upstream `BuildSetListControl:GetRowValue`. */
function rowText(build: BuildView, loadout: NamedLoadout): string {
  let summary = `${loadout.points_used} points`;
  if (loadout.class_label !== "") {
    summary = `${loadout.class_label}, ${summary}`;
  }
  if (isCurrentLoadout(build, loadout)) {
    return `${loadout.name} (${summary})  (Current)`;
  }
  return `${loadout.name} (${summary})`;
}

/** Draggable, double-clickable list of loadouts inside `Manage Loadouts`. */
function LoadoutManageList({
  build,
  loadouts,
  selectedName,
  busy,
  onSelect,
  onActivate,
  onRenameKey,
  onReorder,
}: LoadoutManageListProps): JSX.Element {
  const [dragIndex, setDragIndex] = useState<number>();
  const draggable = !busy && loadouts.length > 1;

  return (
    <ul className="loadout-manage-list" aria-label="Loadouts">
      {loadouts.map((loadout, index) => {
        const isSelected = loadout.name === selectedName;
        let itemClass = "";
        if (isSelected) {
          itemClass = "selected";
        }
        return (
          <li key={loadout.name} className={itemClass}>
            <button
              type="button"
              className="loadout-row-button"
              aria-pressed={isSelected}
              draggable={draggable}
              onDragStart={(event) => {
                setDragIndex(index);
                event.dataTransfer.effectAllowed = "move";
              }}
              onDragOver={(event) => {
                event.preventDefault();
              }}
              onDrop={(event) => {
                event.preventDefault();
                if (dragIndex !== undefined && dragIndex !== index) {
                  onReorder(dragIndex + 1, index + 1);
                }
                setDragIndex(undefined);
              }}
              onDragEnd={() => {
                setDragIndex(undefined);
              }}
              onClick={() => {
                onSelect(loadout.name);
              }}
              onDoubleClick={() => {
                if (!isCurrentLoadout(build, loadout)) {
                  onActivate(loadout);
                }
              }}
              onKeyDown={(event) => {
                if (event.key === "F2") {
                  event.preventDefault();
                  onRenameKey(loadout.name);
                }
              }}
            >
              {rowText(build, loadout)}
            </button>
          </li>
        );
      })}
    </ul>
  );
}

export { LoadoutManageList };
