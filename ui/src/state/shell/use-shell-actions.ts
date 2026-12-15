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
import type { DialogBanner } from "../../header/modals/builds/use-saved-list";
import type { ImportTabProps } from "../../tabs/import/ImportTab";
import type { Tab } from "../../workspace/Workspace";
import type { UnsavedGuard } from "../saved-builds/use-unsaved-guard";
import type { Workbench } from "../use-workbench";
import { errorMessage } from "../../backend/ipc";
import { useAllocMode } from "../../tree/path/use-tree-path";
import { useAppShortcuts } from "./use-app-shortcuts";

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

/** The actions of the import box. */
interface ImportActions {
  readonly handleImport: ImportTabProps["onImport"];
  readonly handleCompareImport: ImportTabProps["onCompare"];
  /** Whether the import box takes the focus when the Import/Export tab shows. */
  readonly focusImport: boolean;
  readonly handleImportFocused: () => void;
}

interface ShellActions {
  readonly guard: UnsavedGuard;
  /** Active passive allocation mode (`PoE` 2 weapon sets). */
  readonly allocMode: AllocMode;
  readonly handleAllocMode: (mode: AllocMode) => void;
  readonly handleCycleAllocMode: () => void;
  /** Runs an action that replaces the build, after the question about unsaved changes. */
  readonly replaceBuild: (action: () => Promise<void>) => void;
  readonly handleGuardedLoad: (name: string) => void;
  /**
   * Opens a build XML file after the unsaved-changes question, then reopens Builds with its result.
   */
  readonly handleGuardedImportFile: (path: string) => void;
  readonly handleSwitchGame: (game: Game) => void;
  readonly handleNewBuild: () => void;
  /** Whether the Saved builds dialog is open. */
  readonly buildsOpen: boolean;
  /** Banner to show when the Saved builds dialog opens after a guarded XML open. */
  readonly buildsBanner: DialogBanner | undefined;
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
        const summary = await workbench.handleImport(input, target, importLink);
        // Upstream opens the Tree tab. Without game data, the tab has no tree to show.
        if (summary?.evaluated === true) {
          setTab("Tree");
        }
      }
      // Upstream asks its own question before an import to the active build.
      if (target === "active") {
        void run();
      } else {
        replaceBuild(run);
      }
    },
    handleImportFocused: () => {
      setFocusImport(false);
    },
  };
}

/** Imports a build XML file and returns the banner to show in the Saved builds dialog. */
async function importXmlBanner(workbench: Workbench, path: string): Promise<DialogBanner> {
  try {
    return { kind: "notice", message: await workbench.handleImportFile(path) };
  } catch (error_) {
    return { kind: "error", message: errorMessage(error_) };
  }
}

/** The build file actions of the app shell and the keys of upstream `Build.lua`. */
function useShellActions(context: ShellContext): ShellActions {
  const { workbench, game, setTab } = context;
  const guard = useUnsavedGuard(workbench.build?.is_dirty ?? false);
  const [buildsOpen, setBuildsOpen] = useState(false);
  const [buildsBanner, setBuildsBanner] = useState<DialogBanner>();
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
    buildsBanner,
    buildsOpen,
    guard,
    handleBuildsOpenChange: (open) => {
      if (!open) {
        setBuildsBanner(undefined);
      }
      setBuildsOpen(open);
    },
    handleGuardedImportFile: (path) => {
      replaceBuild(async () => {
        setBuildsBanner(await importXmlBanner(workbench, path));
        setBuildsOpen(true);
      });
    },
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
