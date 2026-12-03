// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/no-deprecated */

import { useEffect, useState } from "react";
import type { JSX } from "react";

const COPIED_RESET_MS = 2000;

interface CopyButtonProps {
  readonly label: string;
  readonly text: string;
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

function createHiddenTextarea(text: string): HTMLTextAreaElement {
  const textarea = document.createElement("textarea");
  textarea.value = text;
  textarea.setAttribute("readonly", "");
  textarea.style.position = "fixed";
  textarea.style.opacity = "0";
  document.body.append(textarea);
  textarea.select();
  return textarea;
}

function legacyCopy(text: string): boolean {
  if (typeof document.execCommand !== "function") {
    return false;
  }
  const textarea = createHiddenTextarea(text);
  try {
    return document.execCommand("copy");
  } finally {
    textarea.remove();
  }
}

/** Copies `text` to the clipboard and shows `Copied!` for a short time. */
function CopyButton({ label, text }: CopyButtonProps): JSX.Element {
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
    try {
      if (typeof navigator.clipboard?.writeText === "function") {
        await navigator.clipboard.writeText(text);
      } else if (!legacyCopy(text)) {
        setCopyState((prev) => ({ attempt: prev.attempt + 1, status: "failed" }));
        return;
      }
      setCopyState((prev) => ({ attempt: prev.attempt + 1, status: "copied" }));
    } catch {
      setCopyState((prev) => ({ attempt: prev.attempt + 1, status: "failed" }));
    }
  }

  return (
    <button
      type="button"
      aria-label={`Copy ${label}`}
      onClick={() => {
        void copy();
      }}
    >
      {copyText(copyState.status)}
    </button>
  );
}

export { CopyButton };
