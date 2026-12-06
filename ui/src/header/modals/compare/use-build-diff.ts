import type { BuildDiff, BuildView } from "../../../backend/types";
import { useEffect, useState } from "react";
import { errorMessage } from "../../../backend/ipc";

type BuildDiffState =
  | { readonly status: "loading" }
  | { readonly status: "error"; readonly message: string }
  | { readonly status: "ready"; readonly diff: BuildDiff };

/** A finished request. `build` and `name` identify it, so a stale result never shows. */
interface DiffResult {
  readonly build: BuildView;
  readonly name: string;
  readonly state: BuildDiffState;
}

const LOADING: BuildDiffState = { status: "loading" };

/**
 * Compares the active build with the saved build `name`, again after each build change. The
 * result of an older request, or of a request after unmount, is dropped.
 */
function useBuildDiff(
  compare: (name: string) => Promise<BuildDiff>,
  name: string,
  build: BuildView,
): BuildDiffState {
  const [result, setResult] = useState<DiffResult>();

  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      let state: BuildDiffState = LOADING;
      try {
        state = { diff: await compare(name), status: "ready" };
      } catch (error) {
        state = { message: errorMessage(error), status: "error" };
      }
      if (current) {
        setResult({ build, name, state });
      }
    }
    void load();
    return (): void => {
      current = false;
    };
  }, [build, compare, name]);

  if (result?.build !== build || result.name !== name) {
    return LOADING;
  }
  return result.state;
}

export { useBuildDiff };
