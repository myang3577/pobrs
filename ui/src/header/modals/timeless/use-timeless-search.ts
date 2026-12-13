// Monotonic request counter starts at zero and increments by one.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  ApplyTimelessSeedRequest,
  SavedTimelessFinder,
  TimelessSeedSearchRequest,
  TimelessSeedSearchResult,
} from "../../../backend/types";
import { useEffect, useRef, useState } from "react";
import type { TimelessFinderActions } from "./TimelessFinderButton";
import { errorMessage } from "../../../backend/ipc";

type Operation = "apply" | "search";

interface SearchActions {
  readonly result: TimelessSeedSearchResult | undefined;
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

function useTimelessSearch(
  { findTimelessSeeds, onApply }: TimelessFinderActions,
  onClose: () => void,
): SearchActions {
  const [result, setResult] = useState<TimelessSeedSearchResult>();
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
    apply: (request) => {
      void run(
        "apply",
        async () => onApply(request),
        (failure) => {
          if (failure !== undefined) {
            throw new Error(failure);
          }
          onClose();
        },
      );
    },
    clear: () => {
      requestIdRef.current += 1;
      setPending(undefined);
      setResult(undefined);
      setError(undefined);
    },
    error,
    pending,
    result,
    search: (request) => {
      setResult(undefined);
      void run("search", async () => findTimelessSeeds(request), setResult);
    },
  };
}

export { seedApplication, useTimelessSearch };
