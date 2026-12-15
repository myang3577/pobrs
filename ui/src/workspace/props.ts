// The tabs of the workspace and the props of their panels.

import type { AllocMode } from "../backend/types";
import type { CalcsTabProps } from "../tabs/CalcsTab";
import type { ImportTabProps } from "../tabs/import/ImportTab";
import type { Workbench } from "../state/use-workbench";

/** An imported build. */
type Build = NonNullable<Workbench["build"]>;

type Tab =
  | "Calcs"
  | "Compare"
  | "Config"
  | "Import"
  | "Items"
  | "Notes"
  | "Party"
  | "Skills"
  | "Tree";

interface WorkspaceProps {
  readonly tab: Tab;
  /** The build of the active game. */
  readonly build: Build | undefined;
  /** Stats of the pinned comparison baseline. */
  readonly baseline?: CalcsTabProps["baseline"];
  readonly workbench: Workbench;
  /** Active passive allocation mode (`PoE` 2 weapon sets). */
  readonly allocMode?: AllocMode | undefined;
  readonly onAllocMode?: ((mode: AllocMode) => void) | undefined;
  /** Guarded text/code build import handler. */
  readonly onImport: ImportTabProps["onImport"];
  /** Adds an imported build to the Compare tab. */
  readonly onCompareImport: ImportTabProps["onCompare"];
  /** Guarded XML file build import handler. */
  readonly onImportFile: (path: string) => void;
  /** Stat whose breakdown the Calcs tab shows. */
  readonly calcsStat: string | undefined;
  /** Increments when sidebar navigation should reset Calcs back to Main Skill. */
  readonly calcsTargetReset?: number | undefined;
  readonly onCalcsStatChange: (stat?: string) => void;
  /** Whether the import box of the Import/Export tab takes the focus. */
  readonly focusImport: boolean;
  readonly onImportFocused: () => void;
}

function isGameLoaded({ status }: Workbench): boolean {
  return status !== undefined && status.loaded_games.includes(status.active_game);
}

export { isGameLoaded };
export type { Tab, WorkspaceProps };
