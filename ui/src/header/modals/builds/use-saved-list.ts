import { useCallback, useEffect, useRef, useState } from "react";
import type { SavedBuildList } from "../../../backend/types";
import type { SavedBuilds } from "../../../state/saved-builds/use-saved-builds";
import { errorMessage } from "../../../backend/ipc";

const EMPTY_LIST: SavedBuildList = { builds: [], folders: [] };

/** A result or failure shown in the Saved builds dialog banner. */
interface DialogBanner {
  readonly kind: "error" | "notice";
  readonly message: string;
}

interface SavedList {
  readonly list: SavedBuildList;
  readonly banner: DialogBanner | undefined;
  /** Whether the first list has come. */
  readonly loaded: boolean;
  readonly busy: boolean;
  /** Runs an action and shows its error. Resolves to whether the action succeeded. */
  readonly attempt: (action: () => Promise<void>) => Promise<boolean>;
  /**
   * Runs an action and shows its result notice or error in the banner. An empty string leaves no
   * notice. Resolves to whether the action succeeded.
   */
  readonly report: (action: () => Promise<string>) => Promise<boolean>;
  /** Like `attempt`, for an action that resolves to the new list. */
  readonly change: (action: () => Promise<SavedBuildList>) => Promise<boolean>;
  /** Shows the error of an action that the list refuses before it runs. */
  readonly showError: (message: string) => void;
}

/** Runs one action at a time. A second action does nothing while the first one runs. */
function useOneAtATime(): readonly [boolean, (action: () => Promise<void>) => Promise<void>] {
  const [busy, setBusy] = useState(false);
  // Blocks a second action before the re-render that disables the buttons.
  const busyRef = useRef(false);
  const run = useCallback(async (action: () => Promise<void>): Promise<void> => {
    if (busyRef.current) {
      return;
    }
    busyRef.current = true;
    setBusy(true);
    try {
      await action();
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }, []);
  return [busy, run];
}

/** Reads the list when the dialog opens. */
function useFirstList(
  list: SavedBuilds["list"],
  onList: (list: SavedBuildList) => void,
  onError: (message: string) => void,
): void {
  const handlersRef = useRef({ onError, onList });
  useEffect(() => {
    handlersRef.current = { onError, onList };
  });
  useEffect(() => {
    let open = true;
    async function load(): Promise<void> {
      try {
        const first = await list();
        if (open) {
          handlersRef.current.onList(first);
        }
      } catch (error_) {
        if (open) {
          handlersRef.current.onError(errorMessage(error_));
        }
      }
    }
    void load();
    return (): void => {
      open = false;
    };
  }, [list]);
}

/** The saved builds and folders, a banner message, and a runner that shows results and failures. */
function useSavedList(list: SavedBuilds["list"], initialBanner?: DialogBanner): SavedList {
  const [current, setCurrent] = useState<SavedBuildList>();
  const [banner, setBanner] = useState<DialogBanner | undefined>(initialBanner);
  const [busy, run] = useOneAtATime();
  const showError = useCallback((message: string) => {
    if (message === "") {
      setBanner(undefined);
    } else {
      setBanner({ kind: "error", message });
    }
  }, []);
  const report = useCallback(
    async (action: () => Promise<string>): Promise<boolean> => {
      let succeeded = false;
      await run(async () => {
        setBanner(undefined);
        try {
          const message = await action();
          if (message !== "") {
            setBanner({ kind: "notice", message });
          }
          succeeded = true;
        } catch (error_) {
          setBanner({ kind: "error", message: errorMessage(error_) });
        }
      });
      return succeeded;
    },
    [run],
  );
  const attempt = useCallback(
    async (action: () => Promise<void>): Promise<boolean> =>
      report(async () => {
        await action();
        return "";
      }),
    [report],
  );
  const change = useCallback(
    async (action: () => Promise<SavedBuildList>): Promise<boolean> =>
      attempt(async () => {
        setCurrent(await action());
      }),
    [attempt],
  );
  useFirstList(
    list,
    (first) => {
      // The list of an action that ended before this answer is newer.
      setCurrent((newer) => newer ?? first);
    },
    showError,
  );
  return {
    attempt,
    banner,
    busy,
    change,
    list: current ?? EMPTY_LIST,
    loaded: current !== undefined,
    report,
    showError,
  };
}

export { useSavedList };
export type { DialogBanner, SavedList };
