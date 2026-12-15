// Refs and arrays are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CustomModBlockView, Game, IpcClient } from "../../../backend/types";
import { useEffect, useMemo, useRef, useState } from "react";

const NONE = 0;
const INITIAL_VERSION = 0;
const VERSION_STEP = 1;

function cacheKey(game: Game, line: string): string {
  if (line.trim() === "") {
    return "";
  }
  return `${game}\0${line}`;
}

function uniqueNonEmptyLines(blocks: readonly CustomModBlockView[]): readonly string[] {
  const seen = new Set<string>();
  for (const block of blocks) {
    for (const line of block.text.split("\n")) {
      if (line.trim() !== "") {
        seen.add(line);
      }
    }
  }
  return [...seen];
}

function storeResults(
  cache: Map<string, boolean>,
  game: Game,
  entries: readonly (readonly [string, boolean | undefined])[],
): void {
  for (const [line, supported] of entries) {
    if (supported !== undefined) {
      cache.set(cacheKey(game, line), supported);
    }
  }
}

/**
 * Checks every non-empty line across the custom modifier blocks against the game's mod parser,
 * caching resolved lines per game. Returns `true`, `false`, or `undefined` while pending.
 */
function useModLineSupport(
  game: Game,
  blocks: readonly CustomModBlockView[],
  checkCustomModLines: IpcClient["checkCustomModLines"],
): (line: string) => boolean | undefined {
  const cacheRef = useRef<Map<string, boolean>>(new Map());
  const [, setVersion] = useState(INITIAL_VERSION);
  const lines = useMemo(() => uniqueNonEmptyLines(blocks), [blocks]);

  useEffect(() => {
    const missing = lines.filter((line) => !cacheRef.current.has(cacheKey(game, line)));
    let active = true;
    async function check(): Promise<void> {
      try {
        const results = await checkCustomModLines(game, missing);
        if (active) {
          storeResults(
            cacheRef.current,
            game,
            missing.map((line, index) => [line, results[index]]),
          );
          setVersion((count) => count + VERSION_STEP);
        }
      } catch {
        // Leave pending lines neutral if the backend call fails.
      }
    }
    if (missing.length > NONE) {
      void check();
    }
    return (): void => {
      active = false;
    };
  }, [checkCustomModLines, game, lines]);

  return (line: string) => cacheRef.current.get(cacheKey(game, line));
}

export { useModLineSupport };
