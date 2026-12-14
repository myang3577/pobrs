// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Monotonic request counter starts at zero and increments by one.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  ApplyTimelessSeedRequest,
  SavedTimelessFinder,
  TimelessSeedSearchRequest,
  TimelessSeedSearchResult,
} from "../../../../backend/types";
import { useEffect, useRef, useState } from "react";
import type { TimelessFinderActions } from "../TimelessFinderButton";
import { errorMessage } from "../../../../backend/ipc";

type Operation = "apply" | "search";

interface SearchActions {
  readonly result: TimelessSeedSearchResult | undefined;
  /** The request of the result. An addition uses its jewel, socket, and conqueror. */
  readonly searched: TimelessSeedSearchRequest | undefined;
  /** The seeds of the result that the user added to the build. */
  readonly added: ReadonlySet<number>;
  readonly error: string | undefined;
  readonly pending: Operation | undefined;
  readonly search: (request: TimelessSeedSearchRequest) => void;
  readonly apply: (request: ApplyTimelessSeedRequest) => void;
  readonly clear: () => void;
}

function seedApplication(
  request: TimelessSeedSearchRequest,
  saved: SavedTimelessFinder,
  seed: number,
): ApplyTimelessSeedRequest {
  return {
    conqueror: request.conqueror,
    devotion_variants: [saved.devotion_variant1, saved.devotion_variant2],
    jewel_type: request.jewel_type,
    seed,
    socket_jewel: saved.socket_allocate,
    socket_node_id: request.socket_node_id,
  };
}

const NO_SEEDS: ReadonlySet<number> = new Set();

/** A search, its result once it arrives, and the seeds of the result that the build has. */
interface Found {
  readonly searched: TimelessSeedSearchRequest;
  readonly result: TimelessSeedSearchResult | undefined;
  readonly added: ReadonlySet<number>;
}

function withAdded(found: Found | undefined, seed: number): Found | undefined {
  if (found === undefined) {
    return undefined;
  }
  return { ...found, added: new Set([...found.added, seed]) };
}

/**
 * The search of upstream's finder and the addition of a found jewel. Like upstream, the finder
 * stays open after an addition.
 */
function useTimelessSearch({ findTimelessSeeds, onApply }: TimelessFinderActions): SearchActions {
  const [found, setFound] = useState<Found>();
  const [error, setError] = useState<string>();
  const [pending, setPending] = useState<Operation>();
  const requestIdRef = useRef(0);
  useEffect(
    () => (): void => {
      requestIdRef.current += 1;
    },
    [],
  );

  function isCurrent(id: number): boolean {
    return requestIdRef.current === id;
  }

  function beginRequest(operation: Operation): number {
    const currentId = requestIdRef.current + 1;
    requestIdRef.current = currentId;
    setPending(operation);
    setError(undefined);
    return currentId;
  }

  async function run<Outcome>(
    operation: Operation,
    action: () => Promise<Outcome>,
    update: (outcome: Outcome) => void,
  ): Promise<void> {
    const currentId = beginRequest(operation);
    try {
      const outcome = await action();
      if (isCurrent(currentId)) {
        update(outcome);
      }
    } catch (error_) {
      if (isCurrent(currentId)) {
        setError(errorMessage(error_));
      }
    } finally {
      if (isCurrent(currentId)) {
        setPending(undefined);
      }
    }
  }

  return {
    added: found?.added ?? NO_SEEDS,
    apply: (request) => {
      void run(
        "apply",
        async () => onApply(request),
        (failure) => {
          if (failure !== undefined) {
            throw new Error(failure);
          }
          setFound((current) => withAdded(current, request.seed));
        },
      );
    },
    clear: () => {
      requestIdRef.current += 1;
      setPending(undefined);
      setFound(undefined);
      setError(undefined);
    },
    error,
    pending,
    result: found?.result,
    search: (request) => {
      setFound({ added: NO_SEEDS, result: undefined, searched: request });
      void run(
        "search",
        async () => findTimelessSeeds(request),
        (result) => {
          setFound({ added: NO_SEEDS, result, searched: request });
        },
      );
    },
    searched: found?.searched,
  };
}

export { seedApplication, useTimelessSearch };
export type { SearchActions };
