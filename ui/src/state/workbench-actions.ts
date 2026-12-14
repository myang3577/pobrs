// The backend queries and the build-replacing actions that the workbench passes to its parts.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildImportSummary, CompareCommands, Game, IpcClient } from "../backend/types";
import type { Banners } from "./use-banners";
import type { BuildPlannerCommands } from "../backend/types/build-files";
import { GAME_LABELS } from "../shared/game-labels";
import type { SavedBuilds } from "./saved-builds/use-saved-builds";
import type { SharedItemSetCommands } from "../backend/build-files/item-sets/types";
import { useMemo } from "react";
import { useSavedBuilds } from "./saved-builds/use-saved-builds";

type WorkbenchQueries = Pick<
  IpcClient,
  | keyof BuildPlannerCommands
  | Exclude<keyof SharedItemSetCommands, "addSharedItemSet">
  | "availableItemAffixes"
  | "closeApp"
  | "deleteSharedItem"
  | "listSharedItems"
  | "shareItem"
  | "shareItemText"
  | "takeOpenedLinks"
  | "compareItem"
  | "corruptItemPreview"
  | "corruptModPreviews"
  | "crucibleNodes"
  | "crucibleModPreviews"
  | "cruciblePreview"
  | "enchantItemPreviews"
  | "implicitModPreviews"
  | "itemCorruptOptions"
  | "itemEnchantments"
  | "itemImplicitOptions"
  | "compareTreeSpecs"
  | "computeNodePower"
  | "downloadBuildLink"
  | "exportActiveTreeUrl"
  | "findBuildLink"
  | "findTimelessSeeds"
  | "getGemTooltip"
  | "getSkillGroupGemStates"
  | "getStatBreakdown"
  | "getTreeSpecTooltip"
  | "inspectCalcs"
  | "itemCard"
  | "listBaseItems"
  | "listConfigOptions"
  | "listGems"
  | "listMonsters"
  | "listRunes"
  | "listRares"
  | "listTreeSpecRows"
  | "listUniques"
  | "listViscera"
  | "pickPath"
  | "previewMasteryEffect"
  | "previewNodeAlone"
  | "rankAnoints"
  | "rankGems"
  | "itemAffixPreviews"
  | "rankItems"
  | "timelessFallbackWeights"
  | "timelessFinderCatalog"
>;

interface WorkbenchActions extends WorkbenchQueries {
  readonly savedBuilds: SavedBuilds;
  /** The commands of the Compare tab. Copies to the active build go through `edits`. */
  readonly compare: Omit<
    CompareCommands,
    "copyComparedConfig" | "copyComparedItem" | "copyComparedSpec"
  >;
  readonly handleSwitchGame: (game: Game) => Promise<void>;
  readonly handleImport: (...args: Parameters<IpcClient["importBuild"]>) => Promise<void>;
  readonly handleImportFile: (path: string) => Promise<void>;
  readonly handleExportFile: (path: string) => Promise<void>;
  readonly handleNewBuild: (game: Game) => Promise<void>;
  readonly handleLoadData: (game: Game, dir: string) => Promise<void>;
}

function evaluationText(evaluated: boolean): string {
  if (evaluated) {
    return "calculated";
  }
  return "not calculated: load game data";
}

function importOutcome(summary: BuildImportSummary): {
  readonly importsBuild: true;
  readonly notice: string;
  readonly replacesBuild: true;
  readonly treeGame: Game;
} {
  const name = summary.ascend_class_name ?? summary.class_name ?? "build";
  const state = evaluationText(summary.evaluated);
  return {
    importsBuild: true,
    notice: `Imported ${GAME_LABELS[summary.game]} ${name}, level ${summary.level} (${state}).`,
    replacesBuild: true,
    treeGame: summary.game,
  };
}

function createQueries(client: IpcClient): WorkbenchQueries {
  return {
    availableItemAffixes: async (...args) => client.availableItemAffixes(...args),
    buildPlannerDisplayPath: async (...args) => client.buildPlannerDisplayPath(...args),
    buildPlannerFilePath: async (...args) => client.buildPlannerFilePath(...args),
    closeApp: async () => client.closeApp(),
    compareItem: async (...args) => client.compareItem(...args),
    compareTreeSpecs: async (...args) => client.compareTreeSpecs(...args),
    computeNodePower: async (...args) => client.computeNodePower(...args),
    corruptItemPreview: async (...args) => client.corruptItemPreview(...args),
    corruptModPreviews: async (...args) => client.corruptModPreviews(...args),
    crucibleModPreviews: async (...args) => client.crucibleModPreviews(...args),
    crucibleNodes: async (...args) => client.crucibleNodes(...args),
    cruciblePreview: async (...args) => client.cruciblePreview(...args),
    deleteSharedItem: async (...args) => client.deleteSharedItem(...args),
    downloadBuildLink: async (...args) => client.downloadBuildLink(...args),
    editSharedItemSet: async (change) => client.editSharedItemSet(change),
    enchantItemPreviews: async (...args) => client.enchantItemPreviews(...args),
    exportActiveTreeUrl: async () => client.exportActiveTreeUrl(),
    exportBuildPlannerFile: async (...args) => client.exportBuildPlannerFile(...args),
    exportBuildPlannerLoadouts: async (...args) => client.exportBuildPlannerLoadouts(...args),
    findBuildLink: async (...args) => client.findBuildLink(...args),
    findTimelessSeeds: async (...args) => client.findTimelessSeeds(...args),
    getGemTooltip: async (...args) => client.getGemTooltip(...args),
    getSkillGroupGemStates: async (...args) => client.getSkillGroupGemStates(...args),
    getStatBreakdown: async (...args) => client.getStatBreakdown(...args),
    getTreeSpecTooltip: async (...args) => client.getTreeSpecTooltip(...args),
    implicitModPreviews: async (...args) => client.implicitModPreviews(...args),
    inspectCalcs: async (...args) => client.inspectCalcs(...args),
    itemAffixPreviews: async (...args) => client.itemAffixPreviews(...args),
    itemCard: async (...args) => client.itemCard(...args),
    itemCorruptOptions: async (...args) => client.itemCorruptOptions(...args),
    itemEnchantments: async (...args) => client.itemEnchantments(...args),
    itemImplicitOptions: async (...args) => client.itemImplicitOptions(...args),
    listBaseItems: async (...args) => client.listBaseItems(...args),
    listConfigOptions: async (...args) => client.listConfigOptions(...args),
    listGems: async (...args) => client.listGems(...args),
    listMonsters: async (...args) => client.listMonsters(...args),
    listRares: async (...args) => client.listRares(...args),
    listRunes: async (...args) => client.listRunes(...args),
    listSharedItemSets: async (game) => client.listSharedItemSets(game),
    listSharedItems: async () => client.listSharedItems(),
    listTreeSpecRows: async () => client.listTreeSpecRows(),
    listUniques: async (...args) => client.listUniques(...args),
    listViscera: async (...args) => client.listViscera(...args),
    openBuildPlannerFolder: async (...args) => client.openBuildPlannerFolder(...args),
    pickPath: async (...args) => client.pickPath(...args),
    previewMasteryEffect: async (...args) => client.previewMasteryEffect(...args),
    previewNodeAlone: async (...args) => client.previewNodeAlone(...args),
    rankAnoints: async (...args) => client.rankAnoints(...args),
    rankGems: async (...args) => client.rankGems(...args),
    rankItems: async (...args) => client.rankItems(...args),
    shareItem: async (...args) => client.shareItem(...args),
    shareItemSet: async (id, position) => client.shareItemSet(id, position),
    shareItemText: async (...args) => client.shareItemText(...args),
    takeOpenedLinks: async () => client.takeOpenedLinks(),
    timelessFallbackWeights: async (...args) => client.timelessFallbackWeights(...args),
    timelessFinderCatalog: async (...args) => client.timelessFinderCatalog(...args),
  };
}

function compareCommands(client: IpcClient): WorkbenchActions["compare"] {
  return {
    addComparedBuild: async (...args) => client.addComparedBuild(...args),
    addComparedSavedBuild: async (...args) => client.addComparedSavedBuild(...args),
    compareCalcsDifferences: async (...args) => client.compareCalcsDifferences(...args),
    comparePowerReport: async (...args) => client.comparePowerReport(...args),
    comparedGroupGemStates: async (...args) => client.comparedGroupGemStates(...args),
    editComparedBuild: async (...args) => client.editComparedBuild(...args),
    getCompareView: async () => client.getCompareView(),
    inspectComparedCalcs: async (...args) => client.inspectComparedCalcs(...args),
    previewComparedItem: async (...args) => client.previewComparedItem(...args),
    removeComparedBuild: async (...args) => client.removeComparedBuild(...args),
    selectComparedBuild: async (...args) => client.selectComparedBuild(...args),
  };
}

function useActions(
  client: IpcClient,
  banners: Pick<Banners, "run" | "runOrThrow">,
  invalidateAssets: (game: Game) => void,
): WorkbenchActions {
  const { run } = banners;
  const savedBuilds = useSavedBuilds(client, banners);
  return useMemo(
    () => ({
      ...createQueries(client),
      compare: compareCommands(client),
      handleExportFile: async (path: string) => {
        await run(async () => {
          await client.exportBuildFile(path);
          return { notice: `Exported build XML to "${path}".` };
        });
      },
      handleImport: async (...args) => {
        await run(async () => importOutcome(await client.importBuild(...args)));
      },
      handleImportFile: async (path: string) => {
        await run(async () => importOutcome(await client.importBuildFile(path)));
      },
      handleLoadData: async (game: Game, dir: string) => {
        await run(async () => {
          await client.loadGameData(game, dir);
          invalidateAssets(game);
          return { notice: `Loaded ${GAME_LABELS[game]} game data.`, treeGame: game };
        });
      },
      handleNewBuild: async (game: Game) => {
        await run(async () => {
          const view = await client.newBuild(game);
          return {
            build: view,
            notice: `Started a new ${GAME_LABELS[game]} build.`,
            replacesBuild: true,
            treeGame: game,
          };
        });
      },
      handleSwitchGame: async (game: Game) => {
        await run(async () => {
          await client.switchGame(game);
          return { notice: "", replacesBuild: true, treeGame: game };
        });
      },
      savedBuilds,
    }),
    [client, invalidateAssets, run, savedBuilds],
  );
}

export { useActions };
export type { WorkbenchActions };
