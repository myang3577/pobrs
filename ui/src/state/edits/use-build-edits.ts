// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AddGemInput,
  AllocMode,
  ApplyTimelessSeedRequest,
  ConfigValue,
  CustomModBlockView,
  ExportedBuild,
  LoadoutEdit,
  LoadoutSelection,
  NodeDiffPreview,
  PartyEdit,
  ReplaceGemInput,
  SetBuildHeaderInput,
  SetCharacterChoicesInput,
  UpdateGemInput,
  UpdateSkillGroupInput,
} from "../../backend/types";
import type { BuildEditsContext } from "./edit-runner";
import type { CompareEdits } from "../../tabs/compare/compare-edits";
import type { ItemEdits } from "./item-edits";
import type { PlannerNoteBuildEdits } from "../../shared/planner-note/planner-note-edits";
import type { SetEdits } from "../../tabs/sets/set-edits";
import type { SkillChoiceEdits } from "../../shared/skill-choices/skill-choice-edits";
import type { SkillGroupEdits } from "../../tabs/skills/controls/skill-group-edits";
import type { TreeChoiceEdits } from "../../tree/choices/tree-choice-edits";
import { createCompareEdits } from "../../tabs/compare/compare-edits";
import { createItemEdits } from "./item-edits";
import { createPlannerNoteEdits } from "../../shared/planner-note/planner-note-edits";
import { createSetEdits } from "../../tabs/sets/set-edits";
import { createSkillChoiceEdits } from "../../shared/skill-choices/skill-choice-edits";
import { createSkillGroupEdits } from "../../tabs/skills/controls/skill-group-edits";
import { createTreeChoiceEdits } from "../../tree/choices/tree-choice-edits";
import { useEditRunner } from "./edit-runner";
import { useMemo } from "react";

/** Edits of the active build and its export. Each edit updates the whole workbench. */
interface BuildEdits
  extends
    CompareEdits,
    ItemEdits,
    PlannerNoteBuildEdits,
    SetEdits,
    SkillChoiceEdits,
    SkillGroupEdits,
    TreeChoiceEdits {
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
  readonly handleReplaceGem: (input: ReplaceGemInput) => Promise<boolean>;
  readonly handleAddSkillGroup: (label: string | null, slot: string | null) => Promise<boolean>;
  readonly handleApplyTimelessSeed: (
    request: ApplyTimelessSeedRequest,
  ) => Promise<string | undefined>;
  readonly handleImportTreeUrl: (url: string, title: string) => Promise<string | undefined>;
  readonly handlePreviewNode: (nodeId: number, weaponSet: AllocMode) => Promise<NodeDiffPreview>;
  readonly handleRemoveGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly handleRemoveSkillGroup: (groupIndex: number) => Promise<boolean>;
  readonly handleResetTree: () => Promise<boolean>;
  readonly handleSetWeaponSet: (weaponSet: number) => Promise<boolean>;
  /** Selects the sets of a loadout in one undoable edit. */
  readonly handleSwitchLoadout: (selection: LoadoutSelection) => Promise<boolean>;
  /** Creates, renames, copies, customizes, deletes, or reorders a loadout in one undoable edit. */
  readonly handleEditLoadout: (edit: LoadoutEdit) => Promise<string | undefined>;
  readonly handleSetBuildHeader: (input: SetBuildHeaderInput) => Promise<boolean>;
  readonly handleSetCharacterChoices: (input: SetCharacterChoicesInput) => Promise<boolean>;
  readonly handleSetMainSocketGroup: (mainSocketGroup: number) => Promise<boolean>;
  readonly handleSetMasteryEffect: (nodeId: number, effectId: number | null) => Promise<boolean>;
  readonly handleSetTreeJewel: (nodeId: number, itemId: number | null) => Promise<boolean>;
  readonly handleSetSkillGroupFullDps: (
    groupIndex: number,
    includeInFullDps: boolean,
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
  /** Saves the custom modifier blocks that `read` returns when earlier edits finish. */
  readonly handleSaveCustomModBlocks: (
    read: () => readonly CustomModBlockView[],
  ) => Promise<boolean>;
  readonly handleEditParty: (edit: PartyEdit) => Promise<boolean>;
  /** Saves the notes that `read` returns when the edits before it are done. */
  readonly handleSaveNotes: (read: () => string) => Promise<boolean>;
  readonly handleExport: () => Promise<boolean>;
  /** Exports the build. Resolves to the export, or `undefined` when it failed. */
  readonly exportBuild: () => Promise<ExportedBuild | undefined>;
  /** Exports the build without changing the workbench banners. */
  readonly exportBuildQuietly: () => Promise<boolean>;
  readonly handleUndo: () => Promise<boolean>;
  readonly handleRedo: () => Promise<boolean>;
}

/** Runs the edit commands of the backend and shows their result or error. */
function useBuildEdits(context: BuildEditsContext): BuildEdits {
  const { client } = context;
  const { edit, editBatch, editWithError, exportBuild, exportBuildQuietly, exported } =
    useEditRunner(context);

  return useMemo(
    () => ({
      ...createCompareEdits(client, edit),
      ...createItemEdits(client, { edit, editBatch, editWithError }),
      ...createSkillChoiceEdits(client, { edit, editWithError }),
      ...createSkillGroupEdits(client, edit),
      ...createTreeChoiceEdits(client, edit),
      ...createPlannerNoteEdits(client, edit),
      ...createSetEdits(client, edit),
      exportBuild,
      exportBuildQuietly,
      exported,
      handleAddGem: async (input) => edit(async () => client.addGem(input)),
      handleAddSkillGroup: async (label, slot) =>
        edit(async () => client.addSkillGroup(label, slot)),
      handleAllocateNodes: async (nodeIds, weaponSet) =>
        edit(async () => client.allocatePassiveNodes(nodeIds, weaponSet)),
      handleApplyTimelessSeed: async (request) =>
        editWithError(async () => client.applyTimelessSeed(request)),
      handleEditLoadout: async (loadoutEdit) =>
        editWithError(async () => client.editLoadout(loadoutEdit)),
      handleEditParty: async (partyEdit) => edit(async () => client.editParty(partyEdit)),
      handleExport: async () => (await exportBuild()) !== undefined,
      handleImportTreeUrl: async (url, title) =>
        editWithError(async () => client.importTreeUrl(url, title)),
      handlePreviewNode: async (nodeId, weaponSet) => client.previewNodeToggle(nodeId, weaponSet),
      handlePreviewNodes: async (nodeIds, weaponSet) =>
        client.previewNodesAllocation(nodeIds, weaponSet),
      handleRedo: async () => edit(async () => client.redoBuild()),
      handleRemoveConfig: async (name) => edit(async () => client.removeConfigInput(name)),
      handleRemoveGem: async (groupIndex, gemIndex) =>
        edit(async () => client.removeGem(groupIndex, gemIndex)),
      handleRemoveSkillGroup: async (groupIndex) =>
        edit(async () => client.removeSkillGroup(groupIndex)),
      handleReplaceGem: async (input) => edit(async () => client.replaceGem(input)),
      handleResetTree: async () => edit(async () => client.resetTree()),
      handleSaveCustomModBlocks: async (read) =>
        editBatch(async (apply) => {
          apply(await client.setCustomModBlocks(read()));
          return true;
        }),
      // The notes of a build that a load replaced first must not go to the new build.
      handleSaveNotes: async (read) =>
        editBatch(async (apply) => {
          apply(await client.updateNotes(read()));
          return true;
        }),
      handleSetBuildHeader: async (input) => edit(async () => client.setBuildHeader(input)),
      handleSetCharacterChoices: async (input) =>
        edit(async () => client.setCharacterChoices(input)),
      handleSetConfig: async (name, value) => edit(async () => client.setConfigInput(name, value)),
      handleSetCustomModBlocks: async (blocks) =>
        edit(async () => client.setCustomModBlocks(blocks)),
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
      handleSetWeaponSet: async (weaponSet) => edit(async () => client.setWeaponSet(weaponSet)),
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
    [client, edit, editBatch, editWithError, exportBuild, exportBuildQuietly, exported],
  );
}

export { useBuildEdits };
export type { BuildEdits };
