import type { BaselineComparison } from "../state/use-baseline-comparison";
import { BaselineControls } from "./baseline/BaselineControls";
import type { BuildEdits } from "../state/use-build-edits";
import type { BuildView } from "../backend/types";
import { HistoryButtons } from "./HistoryButtons";
import type { JSX } from "react";
import { NewBuildButton } from "./NewBuildButton";
import type { SavedBuilds } from "../state/use-saved-builds";
import { ShortcutsHelp } from "./ShortcutsHelp";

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

/** Action buttons on the right side of the header bar. */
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
  return (
    <div className="header-actions">
      <NewBuildButton onNewBuild={onNewBuild} />
      {build !== undefined && (
        <BaselineControls build={build} comparison={comparison} savedBuilds={savedBuilds} />
      )}
      <HistoryButtons build={build} edits={edits} />
      <button type="button" onClick={onOpenBuilds}>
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
