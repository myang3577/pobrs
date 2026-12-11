// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { BuildEdits } from "../state/use-build-edits";
import type { BuildView } from "../backend/types";
import { HistoryButtons } from "./HistoryButtons";
import type { JSX } from "react";
import { NewBuildButton } from "./NewBuildButton";
import type { SavedBuilds } from "../state/saved-builds/use-saved-builds";
import { nameOf } from "./modals/builds/list-rules";
import { useQuickSave } from "./use-quick-save";

interface HeaderActionsProps {
  readonly build: BuildView | undefined;
  readonly edits: BuildEdits;
  readonly savedBuilds: SavedBuilds;
  readonly onNewBuild: () => void;
  readonly onOpenBuilds: () => void;
}

/** The build name. It is orange with a dot while the build has unsaved changes. */
function buildNameBadge(build: BuildView): JSX.Element {
  const path = build.active_build_name ?? "Untitled";
  return (
    <>
      <span className="badge build-name" data-dirty={build.is_dirty} title={path}>
        {nameOf(path)}
      </span>
      {build.is_dirty && (
        <span className="visually-hidden" role="status">
          Unsaved changes
        </span>
      )}
    </>
  );
}

/** The file actions and the build name in the top bar, and the Ctrl or Cmd+S shortcut. */
function HeaderActions({
  build,
  edits,
  savedBuilds,
  onNewBuild,
  onOpenBuilds,
}: HeaderActionsProps): JSX.Element {
  const { notice, save } = useQuickSave(build, savedBuilds, onOpenBuilds);
  const isNamed = typeof build?.active_build_name === "string";
  return (
    <>
      <div className="header-actions">
        <button type="button" title="Saved builds" onClick={onOpenBuilds}>
          Builds
        </button>
        <NewBuildButton onNewBuild={onNewBuild} />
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
        <button
          type="button"
          aria-label="Save build as"
          title="Save a copy of the build with another name"
          disabled={!isNamed}
          onClick={onOpenBuilds}
        >
          Save As…
        </button>
        <HistoryButtons build={build} edits={edits} />
        {notice !== "" && (
          <span role="status" className="badge ok saved-notice">
            {notice}
          </span>
        )}
      </div>
      {build !== undefined && buildNameBadge(build)}
    </>
  );
}

export { HeaderActions };
