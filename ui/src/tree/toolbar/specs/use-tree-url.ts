import { useEffect, useState } from "react";
import { errorMessage } from "../../../backend/ipc";

interface ExportedTreeUrlState {
  /** URL of the current build revision, or `""` while it loads. */
  readonly url: string;
  readonly error: string;
  /** Message of a failed clipboard write, or `""`. */
  readonly copyError: string;
  readonly handleCopy: () => Promise<void>;
}

/** Export result and copy outcome. Each belongs to the build revision it was made for. */
interface ExportedUrl {
  readonly revision: number;
  readonly url: string;
  readonly error: string;
}

interface CopyOutcome {
  readonly revision: number;
  readonly ok: boolean;
}

const COPY_FAILED = "Copy failed — select the URL and copy it manually.";

interface TreeUrlImportState {
  readonly input: string;
  /** Name of the new tree spec. */
  readonly title: string;
  readonly importing: boolean;
  readonly error: string;
  readonly setInput: (value: string) => void;
  readonly setTitle: (value: string) => void;
  readonly handleImport: () => Promise<boolean>;
}

async function copyText(text: string): Promise<boolean> {
  if (typeof navigator === "undefined" || navigator.clipboard === undefined) {
    return false;
  }
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}

async function fetchTreeUrl(
  onExportUrl: () => Promise<string>,
  revision: number,
): Promise<ExportedUrl> {
  try {
    return { error: "", revision, url: await onExportUrl() };
  } catch (error) {
    return { error: errorMessage(error), revision, url: "" };
  }
}

function forRevision<TValue extends { readonly revision: number }>(
  value: TValue | undefined,
  revision: number,
): TValue | undefined {
  if (value?.revision !== revision) {
    return undefined;
  }
  return value;
}

function copyErrorOf(copy: CopyOutcome | undefined): string {
  if (copy === undefined || copy.ok) {
    return "";
  }
  return COPY_FAILED;
}

/**
 * Loads and copies the exported official passive tree URL while the dialog is open. A URL or copy
 * outcome of an older build revision is never shown or copied.
 */
function useExportedTreeUrl(
  buildRevision: number,
  onExportUrl: () => Promise<string>,
): ExportedTreeUrlState {
  const [exported, setExported] = useState<ExportedUrl>();
  const [copy, setCopy] = useState<CopyOutcome>();
  const current = forRevision(exported, buildRevision);
  const currentCopy = forRevision(copy, buildRevision);

  useEffect(() => {
    let live = true;
    async function load(): Promise<void> {
      const next = await fetchTreeUrl(onExportUrl, buildRevision);
      if (live) {
        setExported(next);
      }
    }
    void load();
    return (): void => {
      live = false;
    };
  }, [buildRevision, onExportUrl]);

  async function handleCopy(): Promise<void> {
    if (current !== undefined && current.url !== "") {
      setCopy({ ok: await copyText(current.url), revision: buildRevision });
    }
  }

  return {
    copyError: copyErrorOf(currentCopy),
    error: current?.error ?? "",
    handleCopy,
    url: current?.url ?? "",
  };
}

/** Manages passive tree URL import form state and inline validation feedback. */
function useTreeUrlImport(
  onImportUrl: (url: string, title: string) => Promise<string | undefined>,
): TreeUrlImportState {
  const [input, setInput] = useState("");
  const [title, setTitle] = useState("");
  const [importing, setImporting] = useState(false);
  const [error, setError] = useState("");

  function resetMessages(): void {
    setError("");
  }

  function finishImport(err: string | undefined): boolean {
    setImporting(false);
    if (err !== undefined) {
      setError(err);
      return false;
    }
    setInput("");
    setTitle("");
    return true;
  }

  async function handleImport(): Promise<boolean> {
    const trimmed = input.trim();
    const name = title.trim();
    if (trimmed === "" || name === "") {
      setError("Enter a name and a passive skill tree URL.");
      return false;
    }
    setImporting(true);
    setError("");
    return finishImport(await onImportUrl(trimmed, name));
  }

  return {
    error,
    handleImport,
    importing,
    input,
    setInput: (value) => {
      setInput(value);
      resetMessages();
    },
    setTitle: (value) => {
      setTitle(value);
      resetMessages();
    },
    title,
  };
}

export { useExportedTreeUrl, useTreeUrlImport };
