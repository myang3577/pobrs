import type {
  ApplyTimelessSeedRequest,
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

function useTimelessSearch(
  { findTimelessSeeds, onApply }: TimelessFinderActions,
  onClose: () => void,
): SearchActions {
  const [result, setResult] = useState<TimelessSeedSearchResult>();
  const [error, setError] = useState<string>();
  const [pending, setPending] = useState<Operation>();
  const active = useRef(false);
  useEffect(() => {
    active.current = true;
    return (): void => {
      active.current = false;
    };
  }, []);

  async function run<Outcome>(
    operation: Operation,
    action: () => Promise<Outcome>,
    update: (outcome: Outcome) => void,
  ): Promise<void> {
    setPending(operation);
    setError(undefined);
    try {
      const outcome = await action();
      if (active.current) {
        update(outcome);
      }
    } catch (error_) {
      if (active.current) {
        setError(errorMessage(error_));
      }
    } finally {
      if (active.current) {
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

export { useTimelessSearch };
