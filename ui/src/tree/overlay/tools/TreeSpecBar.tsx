// Props carry readonly tree spec sets and handlers.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import { SetSelector } from "../../../tabs/sets/SetSelector";
import type { SetSelectorProps } from "../../../tabs/sets/SetSelector";
import { SpecCompareControl } from "./SpecCompareControl";
import type { SpecCompareState } from "./use-spec-compare";
import { TreeUrlPopover } from "./TreeUrlPopover";

type TreeSpecHandlers = Pick<SetSelectorProps, "active" | "sets"> & {
  readonly handleSelect: SetSelectorProps["onSelect"];
  readonly handleCreate: SetSelectorProps["onCreate"];
  readonly handleDuplicate: SetSelectorProps["onDuplicate"];
  readonly handleRename: SetSelectorProps["onRename"];
  readonly handleDelete: SetSelectorProps["onDelete"];
};

interface TreeSpecBarProps {
  readonly specs?: TreeSpecHandlers | undefined;
  readonly hasBuild: boolean;
  readonly buildRevision: number;
  readonly compare?: SpecCompareState | undefined;
  readonly exportActiveTreeUrl?: (() => Promise<string>) | undefined;
  readonly onImportTreeUrl?: ((url: string) => Promise<string | undefined>) | undefined;
}

/** Top bar combining Tree Spec CRUD, spec comparison selector, and Tree URL import/export. */
function TreeSpecBar({
  specs,
  hasBuild,
  buildRevision,
  compare,
  exportActiveTreeUrl,
  onImportTreeUrl,
}: TreeSpecBarProps): JSX.Element | undefined {
  const showUrlTool =
    hasBuild && exportActiveTreeUrl !== undefined && onImportTreeUrl !== undefined;
  if (specs === undefined && !showUrlTool) {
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
    </div>
  );
}

export { TreeSpecBar };
export type { TreeSpecHandlers };
