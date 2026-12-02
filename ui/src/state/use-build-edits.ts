// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, ConfigValue, ExportedBuild, IpcClient } from "../backend/types";
import { useCallback, useMemo, useState } from "react";
import { errorMessage } from "../backend/ipc";

/** Edits of the active build and its export. Each edit updates the whole workbench. */
interface BuildEdits {
  /** The export of the current build. `undefined` when none exists or the build changed since. */
  readonly exported: ExportedBuild | undefined;
  readonly handleToggleNode: (nodeId: number) => Promise<void>;
  readonly handleToggleGroup: (groupIndex: number) => Promise<void>;
  readonly handleToggleGem: (groupIndex: number, gemIndex: number) => Promise<void>;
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
      handleExport: async () => {
        await run(async () => {
          setEntry({ build, exported: await client.exportBuild() });
          setNotice("Exported the active build.");
        });
      },
      handleSaveNotes: async (notes) => {
        await edit(async () => client.updateNotes(notes));
      },
      handleSetConfig: async (name, value) => {
        await edit(async () => client.setConfigInput(name, value));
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
    };
  }, [build, client, entry, run, setBuild, setNotice]);
}

export { useBuildEdits };
export type { BuildEdits };
