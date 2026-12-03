// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.

import { useEffect, useState } from "react";
import type { JSX } from "react";

const COPIED_RESET_MS = 2000;

interface CopyButtonProps {
  readonly label: string;
  readonly text: string;
}

type CopyState = "idle" | "copied" | "failed";

function copyText(state: CopyState): string {
  if (state === "copied") {
    return "Copied!";
  }
  if (state === "failed") {
    return "Copy failed";
  }
  return "Copy";
}

/** Copies `text` to the clipboard and shows `Copied!` for a short time. */
function CopyButton({ label, text }: CopyButtonProps): JSX.Element {
  const [state, setState] = useState<CopyState>("idle");

  useEffect(() => {
    const timer = globalThis.setTimeout(() => {
      setState("idle");
    }, COPIED_RESET_MS);
    return (): void => {
      globalThis.clearTimeout(timer);
    };
  }, [state]);

  async function copy(): Promise<void> {
    try {
      await navigator.clipboard.writeText(text);
      setState("copied");
    } catch {
      setState("failed");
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
      {copyText(state)}
    </button>
  );
}

export { CopyButton };
