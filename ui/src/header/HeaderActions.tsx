// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BaselineComparison } from "../state/use-baseline-comparison";
import { BaselineControls } from "./BaselineControls";
import type { BuildEdits } from "../state/use-build-edits";
import type { BuildView } from "../backend/types";
import { HistoryButtons } from "./HistoryButtons";
import type { JSX } from "react";
import { NewBuildButton } from "./NewBuildButton";
import { ShortcutsHelp } from "./ShortcutsHelp";

interface HeaderActionsProps {
  readonly game: string;
  readonly build: BuildView | undefined;
  readonly edits: BuildEdits;
  readonly comparison: BaselineComparison;
  readonly onNewBuild: () => void;
  readonly onOpenBuilds: () => void;
  readonly onOpenImport: () => void;
  readonly onOpenExport: () => void;
}

/** Action buttons on the right side of the header bar. */
function HeaderActions({
  game,
  build,
  edits,
  comparison,
  onNewBuild,
  onOpenBuilds,
  onOpenImport,
  onOpenExport,
}: HeaderActionsProps): JSX.Element {
  return (
    <div className="header-actions">
      <NewBuildButton
        key={`${game}:${String(build !== undefined)}`}
        needsConfirm={build !== undefined}
        onNewBuild={onNewBuild}
      />
      {build !== undefined && <BaselineControls build={build} comparison={comparison} />}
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
