// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AddGemInput,
  AllocMode,
  BuildView,
  ConfigValue,
  CustomModBlockView,
  DuplicateSetInput,
  ExportedBuild,
  IpcClient,
  ItemDiffPreview,
  NodeDiffPreview,
  SetBuildHeaderInput,
  SetCharacterChoicesInput,
  SetKind,
  UpdateGemInput,
  UpdateSkillGroupInput,
} from "../backend/types";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { MutationQueue } from "./mutation-queue";
import { errorMessage } from "../backend/ipc";

/** Edits of the active build and its export. Each edit updates the whole workbench. */
interface BuildEdits {
  readonly handleAllocateNodes: (
    nodeIds: readonly number[],
    weaponSet: AllocMode,
  ) => Promise<boolean>;
  readonly handlePreviewNodes: (
    nodeIds: readonly number[],
    weaponSet: AllocMode,
  ) => Promise<NodeDiffPreview>;
  /** The export of the current build. `undefined` when none exists or the build changed since. */
  readonly exported: ExportedBuild | undefined;
  readonly handleAddGem: (input: AddGemInput) => Promise<boolean>;
  readonly handleAddItem: (rawText: string) => Promise<boolean>;
  readonly handleAddSkillGroup: (label: string | null, slot: string | null) => Promise<boolean>;
  readonly handleCreateSet: (
    kind: SetKind,
    title: string | null,
    activate: boolean,
  ) => Promise<boolean>;
  readonly handleDeleteItem: (itemId: number) => Promise<boolean>;
  readonly handleDeleteSet: (kind: SetKind, setId: number) => Promise<boolean>;
  readonly handleDuplicateSet: (input: DuplicateSetInput) => Promise<boolean>;
  readonly handleEquipCustomItem: (slot: string, rawText: string) => Promise<boolean>;
  readonly handlePreviewEquipItem: (slot: string, rawText: string) => Promise<ItemDiffPreview>;
  readonly handlePreviewNode: (nodeId: number, weaponSet: AllocMode) => Promise<NodeDiffPreview>;
  readonly handlePreviewUpdateItemText: (slot: string, rawText: string) => Promise<ItemDiffPreview>;
  readonly handleRemoveGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly handleRemoveSkillGroup: (groupIndex: number) => Promise<boolean>;
  readonly handleRenameSet: (kind: SetKind, setId: number, title: string) => Promise<boolean>;
  readonly handleSetActiveConfigSet: (setId: number) => Promise<boolean>;
  readonly handleSetActiveItemSet: (setId: number) => Promise<boolean>;
  readonly handleSetActiveSkillSet: (setId: number) => Promise<boolean>;
  readonly handleSetActiveSpec: (specIndex: number) => Promise<boolean>;
  readonly handleSetWeaponSwap: (useSecondWeaponSet: boolean) => Promise<boolean>;
  readonly handleSetBuildHeader: (input: SetBuildHeaderInput) => Promise<boolean>;
  readonly handleSetCharacterChoices: (input: SetCharacterChoicesInput) => Promise<boolean>;
  readonly handleSetMainSocketGroup: (mainSocketGroup: number) => Promise<boolean>;
  readonly handleSetMasteryEffect: (nodeId: number, effectId: number | null) => Promise<boolean>;
  readonly handleSetTreeJewel: (nodeId: number, itemId: number | null) => Promise<boolean>;
  readonly handleSetSkillGroupFullDps: (
    groupIndex: number,
    includeInFullDps: boolean,
  ) => Promise<boolean>;
  readonly handleSetGemSkillPart: (
    groupIndex: number,
    gemIndex: number,
    skillPart: number,
  ) => Promise<boolean>;
  readonly handleSetImbuedSupport: (
    groupIndex: number,
    imbuedSupport: string | null,
  ) => Promise<boolean>;
  readonly handleSetItemModRange: (
    itemId: number,
    lineId: number,
    value: number,
  ) => Promise<boolean>;
  readonly handleSetItemRune: (
    itemId: number,
    socketIndex: number,
    runeName: string | null,
  ) => Promise<boolean>;
  readonly handleSetItemVariant: (itemId: number, variant: number) => Promise<boolean>;
  readonly handleToggleNode: (nodeId: number, weaponSet: AllocMode) => Promise<boolean>;
  readonly handleToggleFlask: (slot: string) => Promise<boolean>;
  readonly handleToggleGroup: (groupIndex: number) => Promise<boolean>;
  readonly handleToggleGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly handleUpdateGem: (input: UpdateGemInput) => Promise<boolean>;
  readonly handleUpdateSkillGroup: (input: UpdateSkillGroupInput) => Promise<boolean>;
  readonly handleUpdateItemById: (itemId: number, rawText: string) => Promise<boolean>;
  readonly handleUpdateItemText: (slot: string, rawText: string) => Promise<boolean>;
  readonly handleUnequipSlot: (slot: string) => Promise<boolean>;
  readonly handleSetConfig: (name: string, value: ConfigValue) => Promise<boolean>;
  readonly handleRemoveConfig: (name: string) => Promise<boolean>;
  readonly handleSetCustomModBlocks: (blocks: readonly CustomModBlockView[]) => Promise<boolean>;
  readonly handleSaveNotes: (notes: string) => Promise<boolean>;
  readonly handleExport: () => Promise<boolean>;
  /** Exports the build. Resolves to the export, or `undefined` when it failed. */
  readonly exportBuild: () => Promise<ExportedBuild | undefined>;
  readonly handleUndo: () => Promise<boolean>;
  readonly handleRedo: () => Promise<boolean>;
}

interface BuildEditsContext {
  readonly client: IpcClient;
  readonly build: BuildView | undefined;
  /** Runs the mutations of the backend one at a time, in call order. */
  readonly queue: MutationQueue;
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

interface EditRunnerState {
  readonly edit: (action: () => Promise<BuildView>) => Promise<boolean>;
  readonly exportBuild: () => Promise<ExportedBuild | undefined>;
  readonly exported: ExportedBuild | undefined;
}

/** Serializes build edits and exports through the mutation queue and reports errors. */
function useEditRunner(context: BuildEditsContext): EditRunnerState {
  const { client, build, queue, setBuild, setError, setNotice } = context;
  const [entry, setEntry] = useState<ExportEntry>();
  const latestBuildRef = useRef(build);
  // Messages of the failed requests since the last request started.
  const failuresRef = useRef<string[]>([]);

  useEffect(() => {
    latestBuildRef.current = build;
  }, [build]);

  // Every failure shows. Requests run one at a time in call order, so each result that succeeds
  // Replaces the build, and a later failure does not drop an earlier edit.
  const run = useCallback(
    async <TResult>(action: () => Promise<TResult>): Promise<TResult | undefined> => {
      failuresRef.current = [];
      setError("");
      try {
        return await action();
      } catch (error) {
        failuresRef.current.push(errorMessage(error));
        setNotice("");
        setError(failuresRef.current.join("\n"));
        return undefined;
      }
    },
    [setError, setNotice],
  );

  const edit = useCallback(
    async (action: () => Promise<BuildView>): Promise<boolean> => {
      const done = await run(async () =>
        queue.enqueue(async () => {
          const next = await action();
          latestBuildRef.current = next;
          setBuild(next);
          setNotice("");
          return true;
        }),
      );
      return done === true;
    },
    [queue, run, setBuild, setNotice],
  );

  const exportBuild = useCallback(
    async (): Promise<ExportedBuild | undefined> =>
      run(async () =>
        queue.enqueue(async () => {
          const exported = await client.exportBuild();
          setEntry({ build: latestBuildRef.current, exported });
          setNotice("Exported the active build.");
          return exported;
        }),
      ),
    [client, queue, run, setNotice],
  );

  return { edit, exportBuild, exported: currentExport(entry, build) };
}

/** Runs the edit commands of the backend and shows their result or error. */
function useBuildEdits(context: BuildEditsContext): BuildEdits {
  const { client } = context;
  const { edit, exportBuild, exported } = useEditRunner(context);

  return useMemo(
    () => ({
      exportBuild,
      exported,
      handleAddGem: async (input) => edit(async () => client.addGem(input)),
      handleAddItem: async (rawText) => edit(async () => client.addItem(rawText)),
      handleAddSkillGroup: async (label, slot) =>
        edit(async () => client.addSkillGroup(label, slot)),
      handleAllocateNodes: async (nodeIds, weaponSet) =>
        edit(async () => client.allocatePassiveNodes(nodeIds, weaponSet)),
      handleCreateSet: async (kind, title, activate) =>
        edit(async () => client.createSet(kind, title, activate)),
      handleDeleteItem: async (itemId) => edit(async () => client.deleteItem(itemId)),
      handleDeleteSet: async (kind, setId) => edit(async () => client.deleteSet(kind, setId)),
      handleDuplicateSet: async (input) => edit(async () => client.duplicateSet(input)),
      handleEquipCustomItem: async (slot, rawText) =>
        edit(async () => client.equipCustomItem(slot, rawText)),
      handleExport: async () => (await exportBuild()) !== undefined,
      handlePreviewEquipItem: async (slot, rawText) => client.previewEquipItem(slot, rawText),
      handlePreviewNode: async (nodeId, weaponSet) => client.previewNodeToggle(nodeId, weaponSet),
      handlePreviewNodes: async (nodeIds, weaponSet) =>
        client.previewNodesAllocation(nodeIds, weaponSet),
      handlePreviewUpdateItemText: async (slot, rawText) =>
        client.previewUpdateItemText(slot, rawText),
      handleRedo: async () => edit(async () => client.redoBuild()),
      handleRemoveConfig: async (name) => edit(async () => client.removeConfigInput(name)),
      handleRemoveGem: async (groupIndex, gemIndex) =>
        edit(async () => client.removeGem(groupIndex, gemIndex)),
      handleRemoveSkillGroup: async (groupIndex) =>
        edit(async () => client.removeSkillGroup(groupIndex)),
      handleRenameSet: async (kind, setId, title) =>
        edit(async () => client.renameSet(kind, setId, title)),
      handleSaveNotes: async (notes) => edit(async () => client.updateNotes(notes)),
      handleSetActiveConfigSet: async (setId) => edit(async () => client.setActiveConfigSet(setId)),
      handleSetActiveItemSet: async (setId) => edit(async () => client.setActiveItemSet(setId)),
      handleSetActiveSkillSet: async (setId) => edit(async () => client.setActiveSkillSet(setId)),
      handleSetActiveSpec: async (specIndex) => edit(async () => client.setActiveSpec(specIndex)),
      handleSetBuildHeader: async (input) => edit(async () => client.setBuildHeader(input)),
      handleSetCharacterChoices: async (input) =>
        edit(async () => client.setCharacterChoices(input)),
      handleSetConfig: async (name, value) => edit(async () => client.setConfigInput(name, value)),
      handleSetCustomModBlocks: async (blocks) =>
        edit(async () => client.setCustomModBlocks(blocks)),
      handleSetGemSkillPart: async (groupIndex, gemIndex, skillPart) =>
        edit(async () => client.setGemSkillPart(groupIndex, gemIndex, skillPart)),
      handleSetImbuedSupport: async (groupIndex, imbuedSupport) =>
        edit(async () => client.setImbuedSupport(groupIndex, imbuedSupport)),
      handleSetItemModRange: async (itemId, lineId, value) =>
        edit(async () => client.setItemModRange(itemId, lineId, value)),
      handleSetItemRune: async (itemId, socketIndex, runeName) =>
        edit(async () => client.setItemRune(itemId, socketIndex, runeName)),
      handleSetItemVariant: async (itemId, variant) =>
        edit(async () => client.setItemVariant(itemId, variant)),
      handleSetMainSocketGroup: async (mainSocketGroup) =>
        edit(async () => client.setMainSocketGroup(mainSocketGroup)),
      handleSetMasteryEffect: async (nodeId, effectId) =>
        edit(async () => client.setMasteryEffect(nodeId, effectId)),
      handleSetSkillGroupFullDps: async (groupIndex, includeInFullDps) =>
        edit(async () => client.setSkillGroupFullDps(groupIndex, includeInFullDps)),
      handleSetTreeJewel: async (nodeId, itemId) =>
        edit(async () => client.setTreeJewel(nodeId, itemId)),
      handleSetWeaponSwap: async (useSecond) => edit(async () => client.setWeaponSwap(useSecond)),
      handleToggleFlask: async (slot) => edit(async () => client.toggleFlask(slot)),
      handleToggleGem: async (groupIndex, gemIndex) =>
        edit(async () => client.toggleGem(groupIndex, gemIndex)),
      handleToggleGroup: async (groupIndex) =>
        edit(async () => client.toggleSkillGroup(groupIndex)),
      handleToggleNode: async (nodeId, weaponSet) =>
        edit(async () => client.togglePassiveNode(nodeId, weaponSet)),
      handleUndo: async () => edit(async () => client.undoBuild()),
      handleUnequipSlot: async (slot) => edit(async () => client.unequipSlot(slot)),
      handleUpdateGem: async (input) => edit(async () => client.updateGem(input)),
      handleUpdateItemById: async (itemId, rawText) =>
        edit(async () => client.updateItemById(itemId, rawText)),
      handleUpdateItemText: async (slot, rawText) =>
        edit(async () => client.updateItemText(slot, rawText)),
      handleUpdateSkillGroup: async (input) => edit(async () => client.updateSkillGroup(input)),
    }),
    [client, edit, exportBuild, exported],
  );
}

export { useBuildEdits };
export type { BuildEdits };
