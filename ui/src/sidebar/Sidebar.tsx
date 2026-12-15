import type { BuildView, Game, IpcClient } from "../backend/types";
import { GAME_LABELS } from "../shared/game-labels";
import type { JSX } from "react";
import { SidebarBreakdownPopover } from "./SidebarBreakdownPopover";
import { SidebarStats } from "./SidebarStats";
import { useRef } from "react";
import { useSidebarBreakdown } from "./use-sidebar-breakdown";

interface SidebarProps {
  readonly game: Game;
  /** The build to show. `undefined` when no build of the active game is imported. */
  readonly build: BuildView | undefined;
  /** Loads the breakdown of a stat. */
  readonly getSidebarBreakdown: IpcClient["getSidebarBreakdown"];
  /** Changes with each build update. Loaded breakdowns of older revisions are stale. */
  readonly buildRevision: number;
}

const NONE = 0;

/** Sidebar text when it has no stat to show. */
function emptySidebarMessage(game: Game, build: BuildView | undefined): string {
  if (build === undefined) {
    return `No ${GAME_LABELS[game]} build imported.`;
  }
  return "Load game data for this game to calculate stats.";
}

/**
 * The scrolling stat list of upstream's sidebar (`statBox`). A hover on a stat with a breakdown
 * shows the breakdown beside the sidebar, and a click pins it.
 */
function Sidebar({ game, build, getSidebarBreakdown, buildRevision }: SidebarProps): JSX.Element {
  const sidebarRef = useRef<HTMLElement>(null);
  const popoverRef = useRef<HTMLElement>(null);
  const { pinnedKey, shown } = useSidebarBreakdown(
    { popoverRef, sidebarRef },
    getSidebarBreakdown,
    buildRevision,
  );
  const empty = build === undefined || build.sidebar.player.length === NONE;
  // The breakdown is outside the list, so its own clicks and hovers do not reach the rows.
  return (
    <>
      <aside ref={sidebarRef} aria-label="Build stats" className="sidebar">
        {empty && <p className="muted">{emptySidebarMessage(game, build)}</p>}
        {build !== undefined && (
          <SidebarStats
            sidebar={build.sidebar}
            breakdowns={build.evaluated}
            pinnedKey={pinnedKey}
          />
        )}
      </aside>
      {shown !== undefined && <SidebarBreakdownPopover shown={shown} popoverRef={popoverRef} />}
    </>
  );
}

export { Sidebar };
