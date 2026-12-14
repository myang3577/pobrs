// Weapon sets are numbered 0 (Main), 1, 2, and 3, matching the build file.
/* oxlint-disable eslint/no-magic-numbers */

import type { AllocMode, Game } from "../../backend/types";
import {
  hasUnsavedChanges,
  hasUnsavedText,
  hasUnsavedWork,
  useUnsavedGuard,
} from "../saved-builds/use-unsaved-guard";
import { useCallback, useState } from "react";
import type { BaselineComparison } from "../use-baseline-comparison";
import type { ImportTabProps } from "../../tabs/import/ImportTab";
import type { Tab } from "../../workspace/Workspace";
import type { UnsavedGuard } from "../saved-builds/use-unsaved-guard";
import type { Workbench } from "../use-workbench";
import { useAllocMode } from "../../tree/path/use-tree-path";
import { useAppShortcuts } from "./use-app-shortcuts";
import { useBaselineComparison } from "../use-baseline-comparison";

const DEFAULT_WEAPON_SET_COUNT = 2;
const ALLOC_MODES: readonly AllocMode[] = [0, 1, 2, 3];

/** Next `PoE` 2 allocation mode in the upstream cycle (`Main -> Set 1 -> ... -> Main`). */
function nextAllocMode(current: AllocMode, weaponSetCount: number): AllocMode {
  const limit = Math.max(weaponSetCount, current) + 1;
  return ALLOC_MODES[(current + 1) % limit] ?? 0;
}

function useShellAllocMode(
  game: Game,
  weaponSetCount: number,
): Pick<ShellActions, "allocMode" | "handleAllocMode" | "handleCycleAllocMode"> {
  const [allocMode, handleAllocMode] = useAllocMode(game, weaponSetCount);
  const handleCycleAllocMode = useCallback(() => {
    handleAllocMode(nextAllocMode(allocMode, weaponSetCount));
  }, [allocMode, handleAllocMode, weaponSetCount]);
  return { allocMode, handleAllocMode, handleCycleAllocMode };
}

interface ShellContext {
  readonly workbench: Workbench;
  readonly game: Game;
  readonly setTab: (tab: Tab) => void;
}

interface ShellState {
  readonly guard: UnsavedGuard;
  readonly comparison: BaselineComparison;
}

/** The actions of the import box. */
interface ImportActions {
  readonly handleImport: ImportTabProps["onImport"];
  readonly handleCompareImport: ImportTabProps["onCompare"];
  readonly handleImportFile: (path: string) => void;
  /** Whether the import box takes the focus when the Import/Export tab shows. */
  readonly focusImport: boolean;
  readonly handleImportFocused: () => void;
}

interface ShellActions extends ShellState {
  /** Active passive allocation mode (`PoE` 2 weapon sets). */
  readonly allocMode: AllocMode;
  readonly handleAllocMode: (mode: AllocMode) => void;
  readonly handleCycleAllocMode: () => void;
  /** Runs an action that replaces the build, after the question about unsaved changes. */
  readonly replaceBuild: (action: () => Promise<void>) => void;
  readonly handleGuardedLoad: (name: string) => void;
  readonly handleSwitchGame: (game: Game) => void;
  readonly handleNewBuild: () => void;
  /** Whether the Saved builds dialog is open. */
  readonly buildsOpen: boolean;
  readonly handleBuildsOpenChange: (open: boolean) => void;
  /** Whether a load drops changes of the active build. */
  readonly hasUnsavedChanges: () => boolean;
  readonly imports: ImportActions;
}

/** The focus request of the import box: the state and its setter. */
type FocusState = readonly [boolean, (focus: boolean) => void];

function importActions(
  { workbench, setTab }: ShellContext,
  replaceBuild: ShellActions["replaceBuild"],
  [focusImport, setFocusImport]: FocusState,
): ImportActions {
  return {
    focusImport,
    // Upstream names the build "Imported comparison" and opens the Compare tab.
    handleCompareImport: async (input) => {
      await workbench.compare.addComparedBuild(input, "Imported comparison");
      setTab("Compare");
    },
    handleImport: (input, target, importLink) => {
      async function run(): Promise<void> {
        await workbench.handleImport(input, target, importLink);
      }
      // Upstream asks its own question before an import to the active build.
      if (target === "active") {
        void run();
      } else {
        replaceBuild(run);
      }
    },
    handleImportFile: (path) => {
      replaceBuild(async () => workbench.handleImportFile(path));
    },
    handleImportFocused: () => {
      setFocusImport(false);
    },
  };
}

/** The build file actions of the app shell and the keys of upstream `Build.lua`. */
function useShellActions(context: ShellContext): ShellActions {
  const { workbench, game, setTab } = context;
  const comparison = useBaselineComparison(game);
  const guard = useUnsavedGuard(workbench.build?.is_dirty ?? false);
  const [buildsOpen, setBuildsOpen] = useState(false);
  const [focusImport, setFocusImport] = useState(false);
  const alloc = useShellAllocMode(
    game,
    workbench.build?.weapon_set_count ?? DEFAULT_WEAPON_SET_COUNT,
  );
  function replaceBuild(action: () => Promise<void>): void {
    guard.request(() => {
      void action();
    }, hasUnsavedText(workbench));
  }
  useAppShortcuts({
    onCloseBuild: () => {
      replaceBuild(async () => {
        await workbench.handleNewBuild(game);
        setBuildsOpen(true);
      });
    },
    onImport: () => {
      setTab("Import");
      setFocusImport(true);
    },
    onTab: setTab,
  });
  return {
    ...alloc,
    buildsOpen,
    comparison,
    guard,
    handleBuildsOpenChange: setBuildsOpen,
    handleGuardedLoad: (name) => {
      replaceBuild(async () => workbench.savedBuilds.loadWithBanner(name));
    },
    handleNewBuild: () => {
      replaceBuild(async () => workbench.handleNewBuild(game));
    },
    handleSwitchGame: (next) => {
      if (next === game) {
        return;
      }
      guard.request(() => {
        void workbench.handleSwitchGame(next);
      }, hasUnsavedWork(workbench));
    },
    hasUnsavedChanges: () => hasUnsavedChanges(workbench),
    imports: importActions(context, replaceBuild, [focusImport, setFocusImport]),
    replaceBuild,
  };
}

export { useShellActions };
