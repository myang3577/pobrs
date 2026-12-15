// Props carry readonly tree spec sets and handlers.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import type { LoadSpecTooltip } from "../../toolbar/specs/use-spec-tooltip";
import type { SetOperations } from "../../../tabs/sets/manager/set-prompts";
import { SpecCompareControl } from "./SpecCompareControl";
import type { SpecCompareState } from "./use-spec-compare";
import { SpecSelect } from "../../toolbar/specs/SpecSelect";
import type { TreeSpecSummary } from "../../../backend/types";

interface TreeSpecHandlers {
  readonly active: number;
  readonly sets: readonly TreeSpecSummary[];
  readonly handleSelect: (id: number) => Promise<boolean>;
  readonly handleCreate: SetOperations["onCreate"];
  readonly handleDuplicate: SetOperations["onDuplicate"];
  readonly handleRename: SetOperations["onRename"];
  readonly handleDelete: SetOperations["onDelete"];
  readonly handleMove: SetOperations["onMove"];
}

interface TreeSpecBarProps {
  readonly specs: TreeSpecHandlers;
  /** The spec compare. Absent when the backend cannot compare specs. */
  readonly compare: SpecCompareState | undefined;
  /** Opens the tree spec manager from the last entry of the spec lists. */
  readonly onManageSpecs: (() => void) | undefined;
  /** Loads the tooltip of a spec, shown while the pointer is over the spec list. */
  readonly loadSpecTooltip: LoadSpecTooltip | undefined;
  /** Changes when the build changes, so spec tooltips load again. */
  readonly revision: string;
}

/** The spec drop-down and the "Compare:" controls at the start of the upstream `TreeTab` bar. */
function TreeSpecBar({
  specs,
  compare,
  onManageSpecs,
  loadSpecTooltip,
  revision,
}: TreeSpecBarProps): JSX.Element {
  return (
    <div className="tree-spec-row">
      <SpecSelect
        active={specs.active}
        sets={specs.sets}
        onSelect={specs.handleSelect}
        onManageSpecs={onManageSpecs}
        loadSpecTooltip={loadSpecTooltip}
        revision={revision}
      />
      {compare !== undefined && (
        <SpecCompareControl sets={specs.sets} state={compare} onManageSpecs={onManageSpecs} />
      )}
    </div>
  );
}

export { TreeSpecBar };
export type { TreeSpecHandlers };
