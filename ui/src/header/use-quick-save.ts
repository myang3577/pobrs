import { useCallback, useEffect, useState } from "react";
import type { BuildView } from "../backend/types";
import type { SavedBuilds } from "../state/saved-builds/use-saved-builds";
import { useSaveShortcut } from "../state/use-save-shortcut";

/** How long the header shows the quick-save confirmation. */
const SAVED_NOTICE_MS = 3000;

interface Notice {
  readonly text: string;
}

const NO_NOTICE: Notice = { text: "" };

/** A message that clears itself after `SAVED_NOTICE_MS`. Each `show` restarts the timer. */
function useTransientNotice(): readonly [string, (text: string) => void] {
  const [notice, setNotice] = useState(NO_NOTICE);
  useEffect(() => {
    const timer = setTimeout(() => {
      setNotice(NO_NOTICE);
    }, SAVED_NOTICE_MS);
    return (): void => {
      clearTimeout(timer);
    };
  }, [notice]);
  const show = useCallback((text: string) => {
    setNotice({ text });
  }, []);
  return [notice.text, show];
}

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
 * it. Returns the save action, and the confirmation to show after a save.
 */
function useQuickSave(
  build: BuildView | undefined,
  savedBuilds: SavedBuilds,
  onOpenBuilds: () => void,
): { readonly notice: string; readonly save: () => Promise<void> } {
  const [notice, showNotice] = useTransientNotice();
  const name = build?.active_build_name;
  const { saveWithBanner } = savedBuilds;
  const save = useCallback(async (): Promise<void> => {
    if (typeof name !== "string") {
      onOpenBuilds();
      return;
    }
    if (await saveWithBanner(name)) {
      showNotice(`Saved "${name}"`);
    }
  }, [name, onOpenBuilds, saveWithBanner, showNotice]);
  useSaveShortcut(saveActionOf(build, save));
  return { notice, save };
}

export { useQuickSave };
