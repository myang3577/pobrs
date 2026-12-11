import type { BuildEdits } from "../state/use-build-edits";
import type { BuildView } from "../backend/types";
import { HistoryButtons } from "./HistoryButtons";
import type { JSX } from "react";
import { NewBuildButton } from "./NewBuildButton";
import type { SavedBuilds } from "../state/saved-builds/use-saved-builds";
import { useQuickSave } from "./use-quick-save";

interface HeaderActionsProps {
  readonly build: BuildView | undefined;
  readonly edits: BuildEdits;
  readonly savedBuilds: SavedBuilds;
  readonly onNewBuild: () => void;
  readonly onOpenBuilds: () => void;
}

/** Build file actions at the left of the top bar, and the Ctrl or Cmd+S shortcut. */
function HeaderActions({
  build,
  edits,
  savedBuilds,
  onNewBuild,
  onOpenBuilds,
}: HeaderActionsProps): JSX.Element {
  const savedNotice = useQuickSave(build, savedBuilds, onOpenBuilds);
  return (
    <div className="header-actions">
      <button type="button" title="Saved builds (Ctrl/Cmd+S saves)" onClick={onOpenBuilds}>
        Builds
      </button>
      <NewBuildButton onNewBuild={onNewBuild} />
      <HistoryButtons build={build} edits={edits} />
      {savedNotice !== "" && (
        <span role="status" className="badge ok saved-notice">
          {savedNotice}
        </span>
      )}
    </div>
  );
}

export { HeaderActions };
