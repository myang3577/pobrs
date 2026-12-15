import type { BuildFileCommands, BuildInputKind } from "../../../backend/types";
import { useEffect, useRef, useState } from "react";
import { errorMessage } from "../../../backend/ipc";

type ImportCodeLinks = Pick<BuildFileCommands, "checkBuildInput" | "downloadBuildLink">;

/** The build that an import box read: its code or XML, and the build page that it came from. */
interface ImportedCode {
  readonly code: string;
  /** The build site link of a downloaded build. `undefined` for a pasted code or XML. */
  readonly importLink: string | undefined;
}

/** The label of upstream `importCodeState`: the check of the text, or the error of a download. */
interface CodeState {
  readonly text: string;
  readonly valid: boolean;
}

interface ImportCode {
  readonly input: string;
  readonly setInput: (text: string) => void;
  /** `undefined` while the box is empty or the check did not answer yet. */
  readonly state: CodeState | undefined;
  /** Whether a download of a build site link is running ("Retrieving paste.."). */
  readonly fetching: boolean;
  /**
   * Reads the build of a valid text, as upstream "Import": a link downloads it first. Resolves to
   * `undefined` when the text is not valid or the download failed.
   */
  readonly read: () => Promise<ImportedCode | undefined>;
}

/** The answer of the check, and the error of a download, for the text that they belong to. */
interface CheckResult {
  readonly input: string;
  readonly kind: BuildInputKind;
  readonly error?: string;
}

/** The label of a valid code that is not a link. */
const VALID_TEXTS = { code: "Code is valid", xml: "XML is valid" } as const;

/** The label of upstream for what the text is. */
function kindState(kind: BuildInputKind): CodeState {
  if (kind.kind === "link") {
    return { text: `URL is valid (${kind.site})`, valid: true };
  }
  if (kind.kind === "invalid") {
    return { text: "Invalid input", valid: false };
  }
  return { text: VALID_TEXTS[kind.kind], valid: true };
}

/** The label of a check. `undefined` before the check answered. */
function checkState(result: CheckResult | undefined): CodeState | undefined {
  if (result === undefined) {
    return undefined;
  }
  if (result.error !== undefined) {
    return { text: result.error, valid: false };
  }
  return kindState(result.kind);
}

/** The check of the text in the box. A check of an older text does not count. */
function checkOf(result: CheckResult | undefined, input: string): CheckResult | undefined {
  if (result?.input === input) {
    return result;
  }
  return undefined;
}

const INVALID: BuildInputKind = { kind: "invalid" };

/** A text that is a link to a build site. */
type SiteLink = Extract<BuildInputKind, { readonly kind: "link" }>;

/** Mutable mount, input, and active-download state behind readonly guard methods. */
interface ImportCodeGuard {
  readonly beginDownload: (startedInput: string) => symbol;
  readonly isActiveDownload: (request: symbol, startedInput: string) => boolean;
  readonly isCurrentInput: (text: string) => boolean;
  readonly isLatestDownload: (request: symbol) => boolean;
  readonly setLatestInput: (text: string) => void;
}

/** Tracks mount status, newest input, and active download across async calls. */
function useImportGuard(): ImportCodeGuard {
  const mountedRef = useRef(true);
  const inputRef = useRef("");
  const downloadRef = useRef<symbol | undefined>(undefined);

  useEffect(() => {
    mountedRef.current = true;
    return (): void => {
      mountedRef.current = false;
    };
  }, []);

  return {
    beginDownload: (startedInput) => {
      const request = Symbol(startedInput);
      downloadRef.current = request;
      return request;
    },
    isActiveDownload: (request, startedInput) =>
      mountedRef.current && downloadRef.current === request && inputRef.current === startedInput,
    isCurrentInput: (text) => mountedRef.current && inputRef.current === text,
    isLatestDownload: (request) => mountedRef.current && downloadRef.current === request,
    setLatestInput: (text) => {
      inputRef.current = text;
      downloadRef.current = undefined;
    },
  };
}

interface CheckOptions {
  readonly checkBuildInput: ImportCodeLinks["checkBuildInput"];
  readonly guard: ImportCodeGuard;
  readonly setResult: (result: CheckResult) => void;
}

/** Checks a text with the backend and stores the result if it is still current. */
async function checkInput(
  text: string,
  { checkBuildInput, guard, setResult }: CheckOptions,
): Promise<void> {
  let kind = INVALID;
  try {
    kind = await checkBuildInput(text);
  } catch {
    // A text that the backend cannot check is not valid.
  }
  if (guard.isCurrentInput(text)) {
    setResult({ input: text, kind });
  }
}

interface DownloadOptions {
  readonly downloadBuildLink: ImportCodeLinks["downloadBuildLink"];
  readonly guard: ImportCodeGuard;
  readonly setFetching: (fetching: boolean) => void;
  readonly setResult: (result: CheckResult) => void;
}

/** Clears `fetching` only when the finished request is still the latest active download. */
function clearFetching(
  guard: ImportCodeGuard,
  request: symbol,
  setFetching: (fetching: boolean) => void,
): void {
  if (guard.isLatestDownload(request)) {
    setFetching(false);
  }
}

/** Downloads a build site link, ignoring stale results after edits, restarts, or unmount. */
async function downloadLink(
  startedInput: string,
  link: SiteLink,
  { downloadBuildLink, guard, setFetching, setResult }: DownloadOptions,
): Promise<ImportedCode | undefined> {
  const request = guard.beginDownload(startedInput);
  setFetching(true);
  try {
    const code = await downloadBuildLink(startedInput);
    if (guard.isActiveDownload(request, startedInput)) {
      return { code, importLink: link.link };
    }
  } catch (error_) {
    if (guard.isActiveDownload(request, startedInput)) {
      setResult({ error: errorMessage(error_), input: startedInput, kind: link });
    }
  } finally {
    clearFetching(guard, request, setFetching);
  }
  return undefined;
}

/**
 * The text of an import box of upstream `ImportTab.lua` and `PartyTab.lua`. The backend checks
 * each change, and the box tells if the text is valid.
 */
function useImportCode(links: ImportCodeLinks): ImportCode {
  const [input, setInput] = useState("");
  const [result, setResult] = useState<CheckResult>();
  const [fetching, setFetching] = useState(false);
  const guard = useImportGuard();
  const current = checkOf(result, input);

  async function read(): Promise<ImportedCode | undefined> {
    if (current === undefined || checkState(current)?.valid !== true) {
      return undefined;
    }
    if (current.kind.kind === "link") {
      return downloadLink(input, current.kind, {
        downloadBuildLink: links.downloadBuildLink,
        guard,
        setFetching,
        setResult,
      });
    }
    return { code: input, importLink: undefined };
  }

  function handleInput(text: string): void {
    guard.setLatestInput(text);
    setFetching(false);
    setInput(text);
    if (text !== "") {
      void checkInput(text, { checkBuildInput: links.checkBuildInput, guard, setResult });
    }
  }

  return { fetching, input, read, setInput: handleInput, state: checkState(current) };
}

export { useImportCode };
export type { ImportCode, ImportCodeLinks, ImportedCode };
