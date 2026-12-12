// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AddGemInput,
  AllocMode,
  ApplyTimelessSeedRequest,
  BuildView,
  ConfigValue,
  CustomModBlockView,
  DuplicateSetInput,
  ExportedBuild,
  IpcClient,
  LoadoutSelection,
  NodeDiffPreview,
  SetBuildHeaderInput,
  SetCharacterChoicesInput,
  SetKind,
  UpdateGemInput,
  UpdateSkillGroupInput,
} from "../backend/types";
import type { ExportEntry, ItemEditRunners, ItemEdits } from "./item-edits";
import type { GemOptions, SkillGroupPaste } from "../backend/types/gems";
import { createItemEdits, currentExport, useApplyBuild } from "./item-edits";
import { useCallback, useMemo, useRef, useState } from "react";
import type { MutationQueue } from "./mutation-queue";
import type { SkillChoiceEdits } from "../shared/skill-choices/skill-choice-edits";
import type { TreeChoiceEdits } from "../tree/choices/tree-choice-edits";
import { createSkillChoiceEdits } from "../shared/skill-choices/skill-choice-edits";
import { createTreeChoiceEdits } from "../tree/choices/tree-choice-edits";
import { errorMessage } from "../backend/ipc";

/** Edits of the active build and its export. Each edit updates the whole workbench. */
interface BuildEdits extends ItemEdits, SkillChoiceEdits, TreeChoiceEdits {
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
  readonly handleAddSkillGroup: (label: string | null, slot: string | null) => Promise<boolean>;
  readonly handleApplyTimelessSeed: (
    request: ApplyTimelessSeedRequest,
  ) => Promise<string | undefined>;
  readonly handleCreateSet: (
    kind: SetKind,
    title: string | null,
    activate: boolean,
  ) => Promise<boolean>;
  readonly handleDeleteSet: (kind: SetKind, setId: number) => Promise<boolean>;
  readonly handleDuplicateSet: (input: DuplicateSetInput) => Promise<boolean>;
  readonly handleDuplicateSkillGroup: (groupIndex: number) => Promise<boolean>;
  readonly handleMoveSkillGroup: (fromIndex: number, toIndex: number) => Promise<boolean>;
  readonly handlePasteSkillGroup: (paste: SkillGroupPaste) => Promise<boolean>;
  readonly handleImportTreeUrl: (url: string, title: string) => Promise<string | undefined>;
  readonly handleMoveSet: (kind: SetKind, from: number, to: number) => Promise<boolean>;
  readonly handlePreviewNode: (nodeId: number, weaponSet: AllocMode) => Promise<NodeDiffPreview>;
  readonly handleRemoveGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly handleRemoveSkillGroup: (groupIndex: number) => Promise<boolean>;
  readonly handleRemoveAllSkillGroups: () => Promise<boolean>;
  readonly handleSetGemOptions: (options: GemOptions) => Promise<boolean>;
  readonly handleRenameSet: (kind: SetKind, setId: number, title: string) => Promise<boolean>;
  readonly handleResetTree: () => Promise<boolean>;
  readonly handleSetActiveConfigSet: (setId: number) => Promise<boolean>;
  readonly handleSetActiveItemSet: (setId: number) => Promise<boolean>;
  readonly handleSetActiveSkillSet: (setId: number) => Promise<boolean>;
  readonly handleSetActiveSpec: (specIndex: number) => Promise<boolean>;
  readonly handleSetWeaponSwap: (useSecondWeaponSet: boolean) => Promise<boolean>;
  /** Selects the sets of a loadout in one undoable edit. */
  readonly handleSwitchLoadout: (selection: LoadoutSelection) => Promise<boolean>;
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
  readonly handleToggleNode: (nodeId: number, weaponSet: AllocMode) => Promise<boolean>;
  readonly handleToggleGroup: (groupIndex: number) => Promise<boolean>;
  readonly handleToggleGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly handleUpdateGem: (input: UpdateGemInput) => Promise<boolean>;
  readonly handleUpdateSkillGroup: (input: UpdateSkillGroupInput) => Promise<boolean>;
  readonly handleSetConfig: (name: string, value: ConfigValue) => Promise<boolean>;
  readonly handleRemoveConfig: (name: string) => Promise<boolean>;
  readonly handleSetCustomModBlocks: (blocks: readonly CustomModBlockView[]) => Promise<boolean>;
  /** Saves the notes that `read` returns when the edits before it are done. */
  readonly handleSaveNotes: (read: () => string) => Promise<boolean>;
  readonly handleExport: () => Promise<boolean>;
  /** Exports the build. Resolves to the export, or `undefined` when it failed. */
  readonly exportBuild: () => Promise<ExportedBuild | undefined>;
  readonly handleUndo: () => Promise<boolean>;
  readonly handleRedo: () => Promise<boolean>;
}

interface BuildEditsContext {
  readonly client: IpcClient;
  readonly build: BuildView | undefined;
  readonly buildGenerationRef?: { readonly current: number } | undefined;
  /** Runs the mutations of the backend one at a time, in call order. */
  readonly queue: MutationQueue;
  readonly setBuild: (build: BuildView) => void;
  readonly setError: (message: string) => void;
  readonly setNotice: (message: string) => void;
}

interface EditRunnerState extends ItemEditRunners {
  readonly exportBuild: () => Promise<ExportedBuild | undefined>;
  readonly exported: ExportedBuild | undefined;
}

/** Serializes build edits and exports through the mutation queue and reports errors. */
function useEditRunner(context: BuildEditsContext): EditRunnerState {
  const { client, build, buildGenerationRef, queue, setBuild, setError, setNotice } = context;
  const [entry, setEntry] = useState<ExportEntry>();
  const { applyBuild, latestBuildRef } = useApplyBuild(build, setBuild, setNotice);
  const failuresRef = useRef<string[]>([]);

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
    async (action: () => Promise<BuildView>): Promise<boolean> =>
      (await run(async () =>
        queue.enqueue(async () => {
          applyBuild(await action());
          return true;
        }),
      )) === true,
    [applyBuild, queue, run],
  );

  const editBatch = useCallback(
    async (action: (apply: (next: BuildView) => void) => Promise<boolean>): Promise<boolean> => {
      const expectedGen = buildGenerationRef?.current;
      return (
        (await run(async () =>
          queue.enqueue(async () => {
            if (buildGenerationRef !== undefined && buildGenerationRef.current !== expectedGen) {
              return false;
            }
            return action(applyBuild);
          }),
        )) === true
      );
    },
    [applyBuild, buildGenerationRef, queue, run],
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
    [client, latestBuildRef, queue, run, setNotice],
  );

  const editWithError = useCallback(
    async (action: () => Promise<BuildView>): Promise<string | undefined> => {
      try {
        await queue.enqueue(async () => {
          applyBuild(await action());
          setError("");
        });
        return undefined;
      } catch (error) {
        return errorMessage(error);
      }
    },
    [applyBuild, queue, setError],
  );

  return { edit, editBatch, editWithError, exportBuild, exported: currentExport(entry, build) };
}

/** Runs the edit commands of the backend and shows their result or error. */
function useBuildEdits(context: BuildEditsContext): BuildEdits {
  const { client } = context;
  const { edit, editBatch, editWithError, exportBuild, exported } = useEditRunner(context);

  return useMemo(
    () => ({
      ...createItemEdits(client, { edit, editBatch, editWithError }),
      ...createSkillChoiceEdits(client, { edit, editWithError }),
      ...createTreeChoiceEdits(client, edit),
      exportBuild,
      exported,
      handleAddGem: async (input) => edit(async () => client.addGem(input)),
      handleAddSkillGroup: async (label, slot) =>
        edit(async () => client.addSkillGroup(label, slot)),
      handleAllocateNodes: async (nodeIds, weaponSet) =>
        edit(async () => client.allocatePassiveNodes(nodeIds, weaponSet)),
      handleApplyTimelessSeed: async (request) =>
        editWithError(async () => client.applyTimelessSeed(request)),
      handleCreateSet: async (kind, title, activate) =>
        edit(async () => client.createSet(kind, title, activate)),
      handleDeleteSet: async (kind, setId) => edit(async () => client.deleteSet(kind, setId)),
      handleDuplicateSet: async (input) => edit(async () => client.duplicateSet(input)),
      handleDuplicateSkillGroup: async (index) =>
        edit(async () => client.duplicateSkillGroup(index)),
      handleExport: async () => (await exportBuild()) !== undefined,
      handleImportTreeUrl: async (url, title) =>
        editWithError(async () => client.importTreeUrl(url, title)),
      handleMoveSet: async (kind, from, to) => edit(async () => client.moveSet(kind, from, to)),
      handleMoveSkillGroup: async (from, to) => edit(async () => client.moveSkillGroup(from, to)),
      handlePasteSkillGroup: async (paste) => edit(async () => client.pasteSkillGroup(paste)),
      handlePreviewNode: async (nodeId, weaponSet) => client.previewNodeToggle(nodeId, weaponSet),
      handlePreviewNodes: async (nodeIds, weaponSet) =>
        client.previewNodesAllocation(nodeIds, weaponSet),
      handleRedo: async () => edit(async () => client.redoBuild()),
      handleRemoveAllSkillGroups: async () => edit(async () => client.removeAllSkillGroups()),
      handleRemoveConfig: async (name) => edit(async () => client.removeConfigInput(name)),
      handleRemoveGem: async (groupIndex, gemIndex) =>
        edit(async () => client.removeGem(groupIndex, gemIndex)),
      handleRemoveSkillGroup: async (groupIndex) =>
        edit(async () => client.removeSkillGroup(groupIndex)),
      handleRenameSet: async (kind, setId, title) =>
        edit(async () => client.renameSet(kind, setId, title)),
      handleResetTree: async () => edit(async () => client.resetTree()),
      // The notes of a build that a load replaced first must not go to the new build.
      handleSaveNotes: async (read) =>
        editBatch(async (apply) => {
          apply(await client.updateNotes(read()));
          return true;
        }),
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
      handleSetGemOptions: async (options) => edit(async () => client.setGemOptions(options)),
      handleSetGemSkillPart: async (groupIndex, gemIndex, skillPart) =>
        edit(async () => client.setGemSkillPart(groupIndex, gemIndex, skillPart)),
      handleSetImbuedSupport: async (groupIndex, imbuedSupport) =>
        edit(async () => client.setImbuedSupport(groupIndex, imbuedSupport)),
      handleSetMainSocketGroup: async (mainSocketGroup) =>
        edit(async () => client.setMainSocketGroup(mainSocketGroup)),
      handleSetMasteryEffect: async (nodeId, effectId) =>
        edit(async () => client.setMasteryEffect(nodeId, effectId)),
      handleSetSkillGroupFullDps: async (groupIndex, includeInFullDps) =>
        edit(async () => client.setSkillGroupFullDps(groupIndex, includeInFullDps)),
      handleSetTreeJewel: async (nodeId, itemId) =>
        edit(async () => client.setTreeJewel(nodeId, itemId)),
      handleSetWeaponSwap: async (useSecond) => edit(async () => client.setWeaponSwap(useSecond)),
      handleSwitchLoadout: async (selection) => edit(async () => client.switchLoadout(selection)),
      handleToggleGem: async (groupIndex, gemIndex) =>
        edit(async () => client.toggleGem(groupIndex, gemIndex)),
      handleToggleGroup: async (groupIndex) =>
        edit(async () => client.toggleSkillGroup(groupIndex)),
      handleToggleNode: async (nodeId, weaponSet) =>
        edit(async () => client.togglePassiveNode(nodeId, weaponSet)),
      handleUndo: async () => edit(async () => client.undoBuild()),
      handleUpdateGem: async (input) => edit(async () => client.updateGem(input)),
      handleUpdateSkillGroup: async (input) => edit(async () => client.updateSkillGroup(input)),
    }),
    [client, edit, editBatch, editWithError, exportBuild, exported],
  );
}

export { useBuildEdits };
export type { BuildEdits };
