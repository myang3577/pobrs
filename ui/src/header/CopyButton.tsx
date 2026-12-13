// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

import { useEffect, useState } from "react";
import type { JSX } from "react";
import { writeClipboardText } from "../shared/clipboard";

const COPIED_RESET_MS = 2000;

interface CopyButtonProps {
  readonly label: string;
  readonly text: string;
  /** `true` while there is nothing to copy. */
  readonly disabled?: boolean;
}

type CopyStatus = "idle" | "copied" | "failed";

interface CopyState {
  readonly attempt: number;
  readonly status: CopyStatus;
}

function copyText(status: CopyStatus): string {
  if (status === "copied") {
    return "Copied!";
  }
  if (status === "failed") {
    return "Copy failed";
  }
  return "Copy";
}

function nextCopyStatus(copied: boolean): CopyStatus {
  if (copied) {
    return "copied";
  }
  return "failed";
}

/** Copies `text` to the clipboard and shows `Copied!` for a short time. */
function CopyButton({ label, text, disabled = false }: CopyButtonProps): JSX.Element {
  const [copyState, setCopyState] = useState<CopyState>({ attempt: 0, status: "idle" });

  useEffect(() => {
    if (copyState.status !== "idle") {
      const timer = globalThis.setTimeout(() => {
        setCopyState((prev) => ({ attempt: prev.attempt, status: "idle" }));
      }, COPIED_RESET_MS);
      return (): void => {
        globalThis.clearTimeout(timer);
      };
    }
    return (): void => {
      // Idle state schedules no reset timer.
    };
  }, [copyState]);

  async function copy(): Promise<void> {
    let copied = false;
    try {
      copied = await writeClipboardText(text);
    } catch {
      copied = false;
    }
    setCopyState((prev) => ({
      attempt: prev.attempt + 1,
      status: nextCopyStatus(copied),
    }));
  }

  return (
    <button
      type="button"
      aria-label={`Copy ${label}`}
      disabled={disabled}
      onClick={() => {
        void copy();
      }}
    >
      {copyText(copyState.status)}
    </button>
  );
}

export { CopyButton };
