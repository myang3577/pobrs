// Props carry readonly tree spec sets and handlers.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game } from "../../../backend/types";
import type { JSX } from "react";
import type { LoadSpecTooltip } from "../../toolbar/specs/use-spec-tooltip";
import type { SetSelectorProps } from "../../../tabs/sets/SetSelector";
import { SpecCompareControl } from "./SpecCompareControl";
import type { SpecCompareState } from "./use-spec-compare";
import { SpecSelect } from "../../toolbar/specs/SpecSelect";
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
  /** Opens the tree spec manager from the last entry of the spec list. */
  readonly onManageSpecs?: (() => void) | undefined;
  /** Loads the tooltip of a spec, shown while the pointer is over the spec list. */
  readonly loadSpecTooltip?: LoadSpecTooltip | undefined;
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
  onManageSpecs,
  loadSpecTooltip,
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
        <SpecSelect
          specs={specs}
          onManageSpecs={onManageSpecs}
          loadSpecTooltip={loadSpecTooltip}
          revision={finderScope}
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
