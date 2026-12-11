// The build and callback types are mutable types that the rule rejects.

import type { BuildView, ClassChangeInput } from "../../backend/types";
import { useCallback, useState } from "react";

type ClassRequest = Omit<ClassChangeInput, "connect">;

interface ClassChangeFlow {
  /** The change that waits for the answer of the user. */
  readonly pending: ClassRequest | undefined;
  /** Changes the class, or asks first when nodes would lose their link to the class start. */
  readonly request: (change: ClassRequest) => void;
  readonly confirm: (connect: boolean) => void;
  readonly handleCancel: () => void;
}

function keepsNodes(build: BuildView, className: string): boolean {
  return className === build.class_name || build.connected_classes.includes(className);
}

/** A class change, with the question of upstream about the path to the new class start. */
function useClassChange(
  build: BuildView | undefined,
  onChange: (change: ClassChangeInput) => unknown,
): ClassChangeFlow {
  const [pending, setPending] = useState<ClassRequest>();
  const request = useCallback(
    (change: ClassRequest): void => {
      if (build !== undefined && !keepsNodes(build, change.className)) {
        setPending(change);
        return;
      }
      onChange({ ...change, connect: false });
    },
    [build, onChange],
  );
  return {
    confirm: (connect) => {
      setPending(undefined);
      if (pending !== undefined) {
        onChange({ ...pending, connect });
      }
    },
    handleCancel: () => {
      setPending(undefined);
    },
    pending,
    request,
  };
}

export { useClassChange };
export type { ClassChangeFlow };
