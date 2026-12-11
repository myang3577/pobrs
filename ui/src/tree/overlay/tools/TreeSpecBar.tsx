// Props carry readonly tree spec sets and handlers.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game } from "../../../backend/types";
import type { JSX } from "react";
import { SetSelector } from "../../../tabs/sets/SetSelector";
import type { SetSelectorProps } from "../../../tabs/sets/SetSelector";
import { SpecCompareControl } from "./SpecCompareControl";
import type { SpecCompareState } from "./use-spec-compare";
import type { TimelessFinderActions } from "../../../header/modals/timeless/TimelessFinderButton";
import { TimelessFinderButton } from "../../../header/modals/timeless/TimelessFinderButton";
import { TreeUrlPopover } from "./TreeUrlPopover";

type TreeSpecHandlers = Pick<SetSelectorProps, "active" | "sets"> & {
  readonly handleSelect: SetSelectorProps["onSelect"];
  readonly handleCreate: SetSelectorProps["onCreate"];
  readonly handleDuplicate: SetSelectorProps["onDuplicate"];
  readonly handleRename: SetSelectorProps["onRename"];
  readonly handleDelete: SetSelectorProps["onDelete"];
  readonly handleMove: NonNullable<SetSelectorProps["onMove"]>;
};

interface TreeSpecBarProps {
  readonly specs?: TreeSpecHandlers | undefined;
  readonly finderGame: Game;
  readonly finderScope: string;
  readonly timelessFinder?: TimelessFinderActions | undefined;
  readonly hasBuild: boolean;
  readonly buildRevision: number;
  readonly compare?: SpecCompareState | undefined;
  readonly exportActiveTreeUrl?: (() => Promise<string>) | undefined;
  readonly onImportTreeUrl?:
    | ((url: string, title: string) => Promise<string | undefined>)
    | undefined;
}

/** Top bar combining Tree Spec CRUD, spec comparison selector, and Tree URL import/export. */
function TreeSpecBar({
  specs,
  finderGame,
  finderScope,
  timelessFinder,
  hasBuild,
  buildRevision,
  compare,
  exportActiveTreeUrl,
  onImportTreeUrl,
}: TreeSpecBarProps): JSX.Element | undefined {
  const showUrlTool =
    hasBuild && exportActiveTreeUrl !== undefined && onImportTreeUrl !== undefined;
  const showFinder = hasBuild && timelessFinder !== undefined && finderGame === "poe1";
  if (specs === undefined && !showUrlTool && !showFinder) {
    return undefined;
  }
  return (
    <div className="tree-spec-row">
      {specs !== undefined && (
        <SetSelector
          kind="tree_spec"
          label="Tree Spec"
          sets={specs.sets}
          active={specs.active}
          onSelect={specs.handleSelect}
          onCreate={specs.handleCreate}
          onDuplicate={specs.handleDuplicate}
          onRename={specs.handleRename}
          onDelete={specs.handleDelete}
          onMove={specs.handleMove}
          confirmDelete
        />
      )}
      {specs !== undefined && compare !== undefined && (
        <SpecCompareControl activeSpec={specs.active} sets={specs.sets} state={compare} />
      )}
      {showUrlTool && (
        <TreeUrlPopover
          buildRevision={buildRevision}
          onExportUrl={exportActiveTreeUrl}
          onImportUrl={onImportTreeUrl}
        />
      )}
      {showFinder && (
        <TimelessFinderButton actions={timelessFinder} buildScope={finderScope} game={finderGame} />
      )}
    </div>
  );
}

export { TreeSpecBar };
export type { TreeSpecBarProps, TreeSpecHandlers };
