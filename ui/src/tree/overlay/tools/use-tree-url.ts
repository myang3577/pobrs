import { useEffect, useState } from "react";
import { errorMessage } from "../../../backend/ipc";

interface ExportedTreeUrlState {
  readonly url: string;
  readonly error: string;
  readonly copied: boolean;
  readonly handleCopy: () => Promise<void>;
  readonly resetCopied: () => void;
}

interface TreeUrlImportState {
  readonly input: string;
  readonly importing: boolean;
  readonly error: string;
  readonly notice: string;
  readonly setInput: (value: string) => void;
  readonly handleImport: () => Promise<boolean>;
  readonly resetMessages: () => void;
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
): Promise<{ readonly url: string; readonly error: string }> {
  try {
    return { error: "", url: await onExportUrl() };
  } catch (error) {
    return { error: errorMessage(error), url: "" };
  }
}

/** Loads and copies the exported official passive tree URL while the popover is open. */
function useExportedTreeUrl(
  open: boolean,
  buildRevision: number,
  onExportUrl: () => Promise<string>,
): ExportedTreeUrlState {
  const [url, setUrl] = useState("");
  const [error, setError] = useState("");
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    let live = true;
    async function load(): Promise<void> {
      const next = await fetchTreeUrl(onExportUrl);
      if (live) {
        setUrl(next.url);
        setError(next.error);
      }
    }
    if (open) {
      void load();
    }
    return (): void => {
      live = false;
    };
  }, [buildRevision, onExportUrl, open]);

  async function handleCopy(): Promise<void> {
    let current = url;
    if (current === "") {
      const next = await fetchTreeUrl(onExportUrl);
      setUrl(next.url);
      setError(next.error);
      current = next.url;
    }
    if (current !== "") {
      await copyText(current);
      setCopied(true);
    }
  }

  return {
    copied,
    error,
    handleCopy,
    resetCopied: () => {
      setCopied(false);
    },
    url,
  };
}

/** Manages passive tree URL import form state and inline validation feedback. */
function useTreeUrlImport(
  onImportUrl: (url: string) => Promise<string | undefined>,
): TreeUrlImportState {
  const [input, setInput] = useState("");
  const [importing, setImporting] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  function finishImport(err: string | undefined): boolean {
    setImporting(false);
    if (err !== undefined) {
      setError(err);
      return false;
    }
    setInput("");
    setNotice("Imported passive tree URL.");
    return true;
  }

  async function handleImport(): Promise<boolean> {
    const trimmed = input.trim();
    if (trimmed === "") {
      setError("Enter a passive skill tree URL.");
      return false;
    }
    setImporting(true);
    setError("");
    setNotice("");
    return finishImport(await onImportUrl(trimmed));
  }

  return {
    error,
    handleImport,
    importing,
    input,
    notice,
    resetMessages: () => {
      setError("");
      setNotice("");
    },
    setInput: (value) => {
      setInput(value);
      setError("");
      setNotice("");
    },
  };
}

export { useExportedTreeUrl, useTreeUrlImport };
