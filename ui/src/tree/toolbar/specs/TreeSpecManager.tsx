import { useCallback, useState } from "react";
import { ExportTreeDialog } from "./ExportTreeDialog";
import { ImportTreeDialog } from "./ImportTreeDialog";
import type { JSX } from "react";
import type { NamedSetSummary } from "../../../backend/types";
import { SetManager } from "../../../tabs/sets/manager/SetManager";
import type { SetManagerOptions } from "../../../tabs/sets/manager/use-set-manager";
import type { TreeSpecHandlers } from "../../overlay/tools/TreeSpecBar";
import type { TreeSpecRow } from "../../../backend/types/tree/specs";
import { specRowText } from "./spec-row";

interface TreeUrlTools {
  readonly buildRevision: number;
  readonly handleExportUrl: () => Promise<string>;
  readonly handleImportUrl: (url: string, title: string) => Promise<string | undefined>;
}

interface TreeSpecManagerProps {
  readonly specs: TreeSpecHandlers;
  readonly rows: readonly TreeSpecRow[] | undefined;
  readonly urlTools: TreeUrlTools | undefined;
  readonly onClose: () => void;
}

function optionsOf(specs: TreeSpecHandlers, handleClose: () => void): SetManagerOptions {
  return {
    active: specs.active,
    handleClose,
    kind: "tree_spec",
    onSelect: specs.handleSelect,
    operations: {
      onCreate: specs.handleCreate,
      onDelete: specs.handleDelete,
      onDuplicate: specs.handleDuplicate,
      onMove: specs.handleMove,
      onRename: specs.handleRename,
    },
    sets: specs.sets,
  };
}

function TreeSpecManager({ specs, rows, urlTools, onClose }: TreeSpecManagerProps): JSX.Element {
  const [urlDialog, setUrlDialog] = useState<"import" | "export">();
  const closeUrlDialog = useCallback(() => {
    setUrlDialog(undefined);
  }, []);
  const openImport = useCallback(() => {
    setUrlDialog("import");
  }, []);
  const openExport = useCallback(() => {
    setUrlDialog("export");
  }, []);
  const rowTitle = useCallback(
    (spec: NamedSetSummary) => {
      const row = rows?.find((entry) => entry.id === spec.id);
      if (row === undefined) {
        return spec.title;
      }
      return specRowText(row);
    },
    [rows],
  );
  const manager = optionsOf(specs, onClose);
  return (
    <>
      <SetManager manager={manager} rowTitle={rowTitle} hidden={urlDialog !== undefined}>
        <button type="button" disabled={urlTools === undefined} onClick={openImport}>
          Import Tree
        </button>
        <button type="button" disabled={urlTools === undefined} onClick={openExport}>
          Export Tree
        </button>
      </SetManager>
      {urlTools !== undefined && urlDialog === "import" && (
        <ImportTreeDialog onImportUrl={urlTools.handleImportUrl} onClose={closeUrlDialog} />
      )}
      {urlTools !== undefined && urlDialog === "export" && (
        <ExportTreeDialog
          buildRevision={urlTools.buildRevision}
          onExportUrl={urlTools.handleExportUrl}
          onClose={closeUrlDialog}
        />
      )}
    </>
  );
}

export { TreeSpecManager };
export type { TreeUrlTools };
