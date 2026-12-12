// The tabs of the workspace and the props of their panels.

import type { CalcsTabProps } from "../tabs/CalcsTab";
import type { Workbench } from "../state/use-workbench";

/** An imported build. */
type Build = NonNullable<Workbench["build"]>;

type Tab = "Calcs" | "Config" | "Import" | "Items" | "Notes" | "Party" | "Skills" | "Tree";

interface WorkspaceProps {
  readonly tab: Tab;
  /** The build of the active game. */
  readonly build: Build | undefined;
  /** Stats of the pinned comparison baseline. */
  readonly baseline?: CalcsTabProps["baseline"];
  readonly workbench: Workbench;
  /** Guarded text/code build import handler. */
  readonly onImport: (input: string) => void;
  /** Guarded XML file build import handler. */
  readonly onImportFile: (path: string) => void;
  /** Stat whose breakdown the Calcs tab shows. */
  readonly calcsStat: string | undefined;
  /** Increments when sidebar navigation should reset Calcs back to Main Skill. */
  readonly calcsTargetReset?: number | undefined;
  readonly onCalcsStatChange: (stat?: string) => void;
}

function isGameLoaded({ status }: Workbench): boolean {
  return status !== undefined && status.loaded_games.includes(status.active_game);
}

export { isGameLoaded };
export type { Tab, WorkspaceProps };
