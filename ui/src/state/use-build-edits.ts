// Indexes, zero, one, and initial sequence numbers read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AddGemInput,
  BuildView,
  ConfigValue,
  ExportedBuild,
  IpcClient,
  NodeDiffPreview,
  SetBuildHeaderInput,
  UpdateGemInput,
} from "../backend/types";
import { useCallback, useMemo, useRef, useState } from "react";
import { errorMessage } from "../backend/ipc";

/** Edits of the active build and its export. Each edit updates the whole workbench. */
interface BuildEdits {
  readonly handleAllocateNodes: (nodeIds: readonly number[]) => Promise<boolean>;
  readonly handlePreviewNodes: (nodeIds: readonly number[]) => Promise<NodeDiffPreview>;
  /** The export of the current build. `undefined` when none exists or the build changed since. */
  readonly exported: ExportedBuild | undefined;
  readonly handleAddGem: (input: AddGemInput) => Promise<boolean>;
  readonly handleAddSkillGroup: (label: string | null, slot: string | null) => Promise<boolean>;
  readonly handleEquipCustomItem: (slot: string, rawText: string) => Promise<boolean>;
  readonly handlePreviewNode: (nodeId: number) => Promise<NodeDiffPreview>;
  readonly handleRemoveSkillGroup: (groupIndex: number) => Promise<boolean>;
  readonly handleSetBuildHeader: (input: SetBuildHeaderInput) => Promise<boolean>;
  readonly handleSetMainSocketGroup: (mainSocketGroup: number) => Promise<boolean>;
  readonly handleSetSkillGroupFullDps: (
    groupIndex: number,
    includeInFullDps: boolean,
  ) => Promise<boolean>;
  readonly handleToggleNode: (nodeId: number) => Promise<boolean>;
  readonly handleToggleGroup: (groupIndex: number) => Promise<boolean>;
  readonly handleToggleGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly handleUpdateGem: (input: UpdateGemInput) => Promise<boolean>;
  readonly handleUnequipSlot: (slot: string) => Promise<boolean>;
  readonly handleSetConfig: (name: string, value: ConfigValue) => Promise<boolean>;
  readonly handleSaveNotes: (notes: string) => Promise<boolean>;
  readonly handleExport: () => Promise<boolean>;
  readonly handleUndo: () => Promise<boolean>;
  readonly handleRedo: () => Promise<boolean>;
}

interface BuildEditsContext {
  readonly client: IpcClient;
  readonly build: BuildView | undefined;
  readonly setBuild: (build: BuildView) => void;
  readonly setError: (message: string) => void;
  readonly setNotice: (message: string) => void;
}

interface ExportEntry {
  /** The build that was exported. A later build object means the export is stale. */
  readonly build: BuildView | undefined;
  readonly exported: ExportedBuild;
}

/** The export of `build`. `undefined` when the build changed since the export. */
function currentExport(
  entry: ExportEntry | undefined,
  build: BuildView | undefined,
): ExportedBuild | undefined {
  if (entry?.build === build) {
    return entry?.exported;
  }
  return undefined;
}

/** Runs the edit commands of the backend and shows their result or error. */
function useBuildEdits(context: BuildEditsContext): BuildEdits {
  const { client, build, setBuild, setError, setNotice } = context;
  const [entry, setEntry] = useState<ExportEntry>();
  const requestIdRef = useRef(0);
  // Messages of the failed requests since the last request started.
  const failuresRef = useRef<string[]>([]);

  // Every failure shows, also when a newer request started. Only the result of the newest edit
  // Replaces the build.
  const run = useCallback(
    async (action: () => Promise<void>): Promise<boolean> => {
      failuresRef.current = [];
      setError("");
      try {
        await action();
        return true;
      } catch (error) {
        failuresRef.current.push(errorMessage(error));
        setNotice("");
        setError(failuresRef.current.join("\n"));
        return false;
      }
    },
    [setError, setNotice],
  );

  return useMemo(() => {
    async function edit(action: () => Promise<BuildView>): Promise<boolean> {
      const requestId = requestIdRef.current + 1;
      requestIdRef.current = requestId;
      return run(async () => {
        const next = await action();
        if (requestId === requestIdRef.current) {
          setBuild(next);
          setNotice("");
        }
      });
    }
    return {
      exported: currentExport(entry, build),
      handleAddGem: async (input) => edit(async () => client.addGem(input)),
      handleAddSkillGroup: async (label, slot) =>
        edit(async () => client.addSkillGroup(label, slot)),
      handleAllocateNodes: async (nodeIds) =>
        edit(async () => client.allocatePassiveNodes(nodeIds)),
      handleEquipCustomItem: async (slot, rawText) =>
        edit(async () => client.equipCustomItem(slot, rawText)),
      handleExport: async () =>
        run(async () => {
          setEntry({ build, exported: await client.exportBuild() });
          setNotice("Exported the active build.");
        }),
      handlePreviewNode: async (nodeId) => client.previewNodeToggle(nodeId),
      handlePreviewNodes: async (nodeIds) => client.previewNodesAllocation(nodeIds),
      handleRedo: async () => edit(async () => client.redoBuild()),
      handleRemoveSkillGroup: async (groupIndex) =>
        edit(async () => client.removeSkillGroup(groupIndex)),
      handleSaveNotes: async (notes) => edit(async () => client.updateNotes(notes)),
      handleSetBuildHeader: async (input) => edit(async () => client.setBuildHeader(input)),
      handleSetConfig: async (name, value) => edit(async () => client.setConfigInput(name, value)),
      handleSetMainSocketGroup: async (mainSocketGroup) =>
        edit(async () => client.setMainSocketGroup(mainSocketGroup)),
      handleSetSkillGroupFullDps: async (groupIndex, includeInFullDps) =>
        edit(async () => client.setSkillGroupFullDps(groupIndex, includeInFullDps)),
      handleToggleGem: async (groupIndex, gemIndex) =>
        edit(async () => client.toggleGem(groupIndex, gemIndex)),
      handleToggleGroup: async (groupIndex) =>
        edit(async () => client.toggleSkillGroup(groupIndex)),
      handleToggleNode: async (nodeId) => edit(async () => client.togglePassiveNode(nodeId)),
      handleUndo: async () => edit(async () => client.undoBuild()),
      handleUnequipSlot: async (slot) => edit(async () => client.unequipSlot(slot)),
      handleUpdateGem: async (input) => edit(async () => client.updateGem(input)),
    };
  }, [build, client, entry, run, setBuild, setNotice]);
}

export { useBuildEdits };
export type { BuildEdits };
