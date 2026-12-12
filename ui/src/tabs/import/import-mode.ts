import type { ImportTarget } from "../../backend/types";
import { useState } from "react";

/** Where the import box sends a build: the import modes of upstream `ImportTab.lua`. */
type ImportMode = ImportTarget | "comparison";

const IMPORT_MODES: readonly ImportMode[] = ["active", "new", "comparison"];

const MODE_LABELS: Readonly<Record<ImportMode, string>> = {
  active: "Import to this build",
  comparison: "Import as comparison",
  new: "Import to a new build",
};

/**
 * The chosen import mode. As in upstream, a build with a saved file imports to itself unless the
 * user chooses another mode, and a build without one cannot.
 */
function useImportMode(hasSavedFile: boolean): readonly [ImportMode, (mode: ImportMode) => void] {
  const [chosen, setChosen] = useState<ImportMode>();
  if (!hasSavedFile && (chosen === undefined || chosen === "active")) {
    return ["new", setChosen];
  }
  return [chosen ?? "active", setChosen];
}

export { IMPORT_MODES, MODE_LABELS, useImportMode };
export type { ImportMode };
