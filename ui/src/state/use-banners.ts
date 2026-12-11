// Indexes, zero, one, and initial sequence numbers read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { AppStatus, BuildView, Game } from "../backend/types";
import { useCallback, useEffect, useRef, useState } from "react";
import type { MutationQueue } from "./mutation-queue";
import { errorMessage } from "../backend/ipc";

interface ActionOutput {
  /** Updated build view returned directly by the action, avoiding a redundant `getBuildView`. */
  readonly build?: BuildView;
  readonly notice: string;
  readonly treeGame?: Game;
  /** The action replaced the active build, so unsaved drafts of the old build are void. */
  readonly replacesBuild?: boolean;
  /** The new build came from an import, so it is not a saved build. */
  readonly importsBuild?: boolean;
}

type Action = () => Promise<ActionOutput>;

interface Banners {
  error: string;
  notice: string;
  /** Grows when the passive tree of the active game must load again. */
  treeRevision: number;
  /** Grows each time a new, imported, or loaded build replaces the active build. */
  buildGeneration: number;
  /** Whether the active build came from an import. */
  imported: boolean;
  /**
   * Synchronous mirror of `buildGeneration`, incremented inside the queue on build replace.
   */
  buildGenerationRef: { readonly current: number };
  setError: (message: string) => void;
  setNotice: (message: string) => void;
  /** Runs an action, then refreshes. A failure sets the error. */
  run: (action: Action) => Promise<void>;
  /** Like `run`, but a failure rejects and does not set the error banner. */
  runOrThrow: (action: Action) => Promise<void>;
}

/** A number that only grows, and the function that grows it. */
function useCounter(): readonly [number, () => void] {
  const [count, setCount] = useState(0);
  const bump = useCallback(() => {
    setCount((prev) => prev + 1);
  }, []);
  return [count, bump];
}

/**
 * Banner messages, and `run`, which queues an action and refreshes. Actions run one at a time,
 * in call order, with the edits of the build.
 */
function useBanners(
  queue: MutationQueue,
  refresh: (knownBuild?: BuildView) => Promise<AppStatus>,
): Banners {
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [treeRevision, bumpTreeRevision] = useCounter();
  const [buildGeneration, bumpBuildGeneration] = useCounter();
  const [imported, setImported] = useState(false);
  const buildGenerationRef = useRef(0);
  const runOrThrow = useCallback(
    async (action: Action): Promise<void> => {
      const { output, nextStatus } = await queue.enqueue(async () => {
        const result = await action();
        const status = await refresh(result.build);
        if (result.replacesBuild === true) {
          buildGenerationRef.current += 1;
        }
        return { nextStatus: status, output: result };
      });
      setNotice(output.notice);
      if (output.replacesBuild === true) {
        bumpBuildGeneration();
        setImported(output.importsBuild === true);
      }
      if (output.treeGame !== undefined && nextStatus.active_game === output.treeGame) {
        bumpTreeRevision();
      }
    },
    [bumpBuildGeneration, bumpTreeRevision, queue, refresh],
  );
  const run = useCallback(
    async (action: Action): Promise<void> => {
      setError("");
      try {
        await runOrThrow(action);
      } catch (error_) {
        setNotice("");
        setError(errorMessage(error_));
      }
    },
    [runOrThrow],
  );
  useEffect(() => {
    async function load(): Promise<void> {
      try {
        const status = await queue.enqueue(refresh);
        setError((current) => status.last_build_error ?? current);
      } catch (error_) {
        setError(errorMessage(error_));
      }
    }
    void load();
  }, [queue, refresh]);
  return {
    buildGeneration,
    buildGenerationRef,
    error,
    imported,
    notice,
    run,
    runOrThrow,
    setError,
    setNotice,
    treeRevision,
  };
}

export { useBanners };
export type { Action, Banners };
