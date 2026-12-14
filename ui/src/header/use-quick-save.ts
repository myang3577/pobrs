import type { BuildView } from "../backend/types";
import type { SavedBuilds } from "../state/saved-builds/use-saved-builds";
import { useCallback } from "react";
import { useSaveShortcut } from "../state/use-save-shortcut";

/** The save action of the shortcut. `undefined` without a build. */
function saveActionOf(
  build: BuildView | undefined,
  save: () => Promise<void>,
): (() => Promise<void>) | undefined {
  if (build === undefined) {
    return undefined;
  }
  return save;
}

/**
 * The Ctrl or Cmd+S shortcut: save a named build under its name, or open Saved builds to name
 * it.
 */
function useQuickSave(
  build: BuildView | undefined,
  savedBuilds: SavedBuilds,
  onOpenBuilds: () => void,
): { readonly save: () => Promise<void> } {
  const name = build?.active_build_name;
  const { saveWithBanner } = savedBuilds;
  const save = useCallback(async (): Promise<void> => {
    if (typeof name !== "string") {
      onOpenBuilds();
      return;
    }
    await saveWithBanner(name);
  }, [name, onOpenBuilds, saveWithBanner]);
  useSaveShortcut(saveActionOf(build, save));
  return { save };
}

export { useQuickSave };
