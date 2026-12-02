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
} from "../backend/types";
import { useCallback, useMemo, useState } from "react";
import { errorMessage } from "../backend/ipc";

/** Edits of the active build and its export. Each edit updates the whole workbench. */
interface BuildEdits {
  /** The export of the current build. `undefined` when none exists or the build changed since. */
  readonly exported: ExportedBuild | undefined;
  readonly handleAddGem: (input: AddGemInput) => Promise<void>;
  readonly handleAddSkillGroup: (label: string | null, slot: string | null) => Promise<void>;
  readonly handleEquipCustomItem: (slot: string, rawText: string) => Promise<void>;
  readonly handlePreviewNode: (nodeId: number) => Promise<NodeDiffPreview>;
  readonly handleRemoveSkillGroup: (groupIndex: number) => Promise<void>;
  readonly handleSetBuildHeader: (input: SetBuildHeaderInput) => Promise<void>;
  readonly handleSetMainSocketGroup: (mainSocketGroup: number) => Promise<void>;
  readonly handleSetSkillGroupFullDps: (
    groupIndex: number,
    includeInFullDps: boolean,
  ) => Promise<void>;
  readonly handleToggleNode: (nodeId: number) => Promise<void>;
  readonly handleToggleGroup: (groupIndex: number) => Promise<void>;
  readonly handleToggleGem: (groupIndex: number, gemIndex: number) => Promise<void>;
  readonly handleUnequipSlot: (slot: string) => Promise<void>;
  readonly handleSetConfig: (name: string, value: ConfigValue) => Promise<void>;
  readonly handleSaveNotes: (notes: string) => Promise<void>;
  readonly handleExport: () => Promise<void>;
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

  const run = useCallback(
    async (action: () => Promise<void>): Promise<void> => {
      setError("");
      try {
        await action();
      } catch (error) {
        setNotice("");
        setError(errorMessage(error));
      }
    },
    [setError, setNotice],
  );

  return useMemo(() => {
    async function edit(action: () => Promise<BuildView>): Promise<void> {
      await run(async () => {
        setBuild(await action());
        setNotice("");
      });
    }
    return {
      exported: currentExport(entry, build),
      handleAddGem: async (input) => {
        await edit(async () => client.addGem(input));
      },
      handleAddSkillGroup: async (label, slot) => {
        await edit(async () => client.addSkillGroup(label, slot));
      },
      handleEquipCustomItem: async (slot, rawText) => {
        await edit(async () => client.equipCustomItem(slot, rawText));
      },
      handleExport: async () => {
        await run(async () => {
          setEntry({ build, exported: await client.exportBuild() });
          setNotice("Exported the active build.");
        });
      },
      handlePreviewNode: async (nodeId) => client.previewNodeToggle(nodeId),
      handleRemoveSkillGroup: async (groupIndex) => {
        await edit(async () => client.removeSkillGroup(groupIndex));
      },
      handleSaveNotes: async (notes) => {
        await edit(async () => client.updateNotes(notes));
      },
      handleSetBuildHeader: async (input) => {
        await edit(async () => client.setBuildHeader(input));
      },
      handleSetConfig: async (name, value) => {
        await edit(async () => client.setConfigInput(name, value));
      },
      handleSetMainSocketGroup: async (mainSocketGroup) => {
        await edit(async () => client.setMainSocketGroup(mainSocketGroup));
      },
      handleSetSkillGroupFullDps: async (groupIndex, includeInFullDps) => {
        await edit(async () => client.setSkillGroupFullDps(groupIndex, includeInFullDps));
      },
      handleToggleGem: async (groupIndex, gemIndex) => {
        await edit(async () => client.toggleGem(groupIndex, gemIndex));
      },
      handleToggleGroup: async (groupIndex) => {
        await edit(async () => client.toggleSkillGroup(groupIndex));
      },
      handleToggleNode: async (nodeId) => {
        await edit(async () => client.togglePassiveNode(nodeId));
      },
      handleUnequipSlot: async (slot) => {
        await edit(async () => client.unequipSlot(slot));
      },
    };
  }, [build, client, entry, run, setBuild, setNotice]);
}

export { useBuildEdits };
export type { BuildEdits };
