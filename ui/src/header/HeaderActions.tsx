// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { BuildView, TreeGraphView } from "../backend/types";
import type { BuildEdits } from "../state/edits/use-build-edits";
import { HistoryButtons } from "./HistoryButtons";
import type { JSX } from "react";
import { PoeNinjaButton } from "./modals/poe-ninja/PoeNinjaButton";
import type { SavedBuilds } from "../state/saved-builds/use-saved-builds";
import { nameOf } from "./modals/builds/list-rules";
import { useQuickSave } from "./use-quick-save";

interface HeaderActionsProps {
  readonly build: BuildView | undefined;
  /** The passive tree of the active game. `undefined` before the game data loads. */
  readonly tree: TreeGraphView | undefined;
  readonly edits: BuildEdits;
  readonly savedBuilds: SavedBuilds;
  readonly onOpenBuilds: () => void;
  readonly onOpenSaveAs: () => void;
  /** Opens a poe.ninja page in the browser of the system. */
  readonly onOpenUrl: (url: string) => Promise<void>;
}

/** The build name, like upstream `Build.lua` (`"Current build:  "..buildName`). */
function buildNameBadge(build: BuildView): JSX.Element {
  const path = build.active_build_name ?? "Unnamed build";
  return (
    <span className="header-build-name">
      <span className="muted">Current build:</span>
      <span className="badge build-name" data-dirty={build.is_dirty} title={path}>
        {nameOf(path)}
      </span>
      {build.is_dirty && (
        <span className="visually-hidden" role="status">
          Unsaved changes
        </span>
      )}
    </span>
  );
}

/** The file actions and the build name in the top bar, and the Ctrl or Cmd+S shortcut. */
function HeaderActions({
  build,
  tree,
  edits,
  savedBuilds,
  onOpenBuilds,
  onOpenSaveAs,
  onOpenUrl,
}: HeaderActionsProps): JSX.Element {
  const { save } = useQuickSave(build, savedBuilds, onOpenBuilds);
  const isNamed = typeof build?.active_build_name === "string";
  return (
    <>
      <div className="header-actions">
        <button type="button" title="Saved builds" onClick={onOpenBuilds}>
          Builds
        </button>
        <button
          type="button"
          aria-label="Save build"
          title="Save build (Ctrl/Cmd+S)"
          disabled={build === undefined || (isNamed && !build.is_dirty)}
          onClick={() => {
            void save();
          }}
        >
          Save
        </button>
        <button type="button" disabled={build === undefined || !isNamed} onClick={onOpenSaveAs}>
          Save As
        </button>
        <HistoryButtons build={build} edits={edits} />
        <PoeNinjaButton build={build} tree={tree} onOpenUrl={onOpenUrl} />
      </div>
      {build !== undefined && buildNameBadge(build)}
    </>
  );
}

export { HeaderActions };
