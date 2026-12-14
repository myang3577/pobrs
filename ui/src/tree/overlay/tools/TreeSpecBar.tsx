// Props carry readonly tree spec sets and handlers.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, NamedSetSummary } from "../../../backend/types";
import type { JSX } from "react";
import type { LoadSpecTooltip } from "../../toolbar/specs/use-spec-tooltip";
import type { SetOperations } from "../../../tabs/sets/manager/set-prompts";
import { SpecCompareControl } from "./SpecCompareControl";
import type { SpecCompareState } from "./use-spec-compare";
import { SpecSelect } from "../../toolbar/specs/SpecSelect";
import type { TimelessFinderActions } from "../../../header/modals/timeless/TimelessFinderButton";
import { TimelessFinderButton } from "../../../header/modals/timeless/TimelessFinderButton";

interface TreeSpecHandlers {
  readonly active: number;
  readonly sets: readonly NamedSetSummary[];
  readonly handleSelect: (id: number) => Promise<boolean>;
  readonly handleCreate: SetOperations["onCreate"];
  readonly handleDuplicate: SetOperations["onDuplicate"];
  readonly handleRename: SetOperations["onRename"];
  readonly handleDelete: SetOperations["onDelete"];
  readonly handleMove: SetOperations["onMove"];
}

interface TreeSpecBarProps {
  readonly specs?: TreeSpecHandlers | undefined;
  readonly finderGame: Game;
  readonly finderScope: string;
  readonly timelessFinder?: TimelessFinderActions | undefined;
  readonly hasBuild: boolean;
  readonly compare?: SpecCompareState | undefined;
  /** Opens the tree spec manager from the last entry of the spec list. */
  readonly onManageSpecs?: (() => void) | undefined;
  /** Loads the tooltip of a spec, shown while the pointer is over the spec list. */
  readonly loadSpecTooltip?: LoadSpecTooltip | undefined;
}

/** Top bar combining tree spec selection, spec comparison, and the Timeless Jewel finder. */
function TreeSpecBar({
  specs,
  finderGame,
  finderScope,
  timelessFinder,
  hasBuild,
  compare,
  onManageSpecs,
  loadSpecTooltip,
}: TreeSpecBarProps): JSX.Element | undefined {
  const showFinder = hasBuild && timelessFinder !== undefined && finderGame === "poe1";
  if (specs === undefined && !showFinder) {
    return undefined;
  }
  return (
    <div className="tree-spec-row">
      {specs !== undefined && (
        <SpecSelect
          active={specs.active}
          sets={specs.sets}
          onSelect={specs.handleSelect}
          onManageSpecs={onManageSpecs}
          loadSpecTooltip={loadSpecTooltip}
          revision={finderScope}
        />
      )}
      {specs !== undefined && compare !== undefined && (
        <SpecCompareControl activeSpec={specs.active} sets={specs.sets} state={compare} />
      )}
      {showFinder && (
        <TimelessFinderButton actions={timelessFinder} buildScope={finderScope} game={finderGame} />
      )}
    </div>
  );
}

export { TreeSpecBar };
export type { TreeSpecBarProps, TreeSpecHandlers };
