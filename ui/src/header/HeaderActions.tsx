import type { BaselineComparison } from "../state/use-baseline-comparison";
import { BaselineControls } from "./baseline/BaselineControls";
import type { BuildEdits } from "../state/use-build-edits";
import type { BuildView } from "../backend/types";
import { HistoryButtons } from "./HistoryButtons";
import type { JSX } from "react";
import { NewBuildButton } from "./NewBuildButton";
import type { SavedBuilds } from "../state/use-saved-builds";
import { ShortcutsHelp } from "./ShortcutsHelp";
import { useQuickSave } from "./use-quick-save";

interface HeaderActionsProps {
  readonly build: BuildView | undefined;
  readonly edits: BuildEdits;
  readonly savedBuilds: SavedBuilds;
  readonly comparison: BaselineComparison;
  readonly onNewBuild: () => void;
  readonly onOpenBuilds: () => void;
  readonly onOpenImport: () => void;
  readonly onOpenExport: () => void;
}

/** Action buttons on the right side of the header bar, and the Ctrl or Cmd+S shortcut. */
function HeaderActions({
  build,
  edits,
  savedBuilds,
  comparison,
  onNewBuild,
  onOpenBuilds,
  onOpenImport,
  onOpenExport,
}: HeaderActionsProps): JSX.Element {
  const savedNotice = useQuickSave(build, savedBuilds, onOpenBuilds);
  return (
    <div className="header-actions">
      {savedNotice !== "" && (
        <span role="status" className="badge ok">
          {savedNotice}
        </span>
      )}
      <NewBuildButton onNewBuild={onNewBuild} />
      {build !== undefined && (
        <BaselineControls build={build} comparison={comparison} savedBuilds={savedBuilds} />
      )}
      <HistoryButtons build={build} edits={edits} />
      <button type="button" title="Saved builds (Ctrl/Cmd+S saves)" onClick={onOpenBuilds}>
        Builds
      </button>
      <button type="button" onClick={onOpenImport}>
        Import Build
      </button>
      <button type="button" disabled={build === undefined} onClick={onOpenExport}>
        Export
      </button>
      <button type="button" onClick={onOpenImport}>
        Load Data
      </button>
      <ShortcutsHelp />
    </div>
  );
}

export { HeaderActions };
export type { HeaderActionsProps };
