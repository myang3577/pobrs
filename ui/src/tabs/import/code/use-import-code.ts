import type { BuildFileCommands, BuildInputKind } from "../../../backend/types";
import { useRef, useState } from "react";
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

/**
 * The text of an import box of upstream `ImportTab.lua` and `PartyTab.lua`. The backend checks
 * each change, and the box tells if the text is valid.
 */
function useImportCode(links: ImportCodeLinks): ImportCode {
  const [input, setInput] = useState("");
  const [result, setResult] = useState<CheckResult>();
  const [fetching, setFetching] = useState(false);
  // The newest text: the answer for an older text comes too late.
  const inputRef = useRef("");

  async function check(text: string): Promise<void> {
    let kind = INVALID;
    try {
      kind = await links.checkBuildInput(text);
    } catch {
      // A text that the backend cannot check is not valid.
    }
    if (inputRef.current === text) {
      setResult({ input: text, kind });
    }
  }

  const current = checkOf(result, input);

  async function download(link: SiteLink): Promise<ImportedCode | undefined> {
    setFetching(true);
    try {
      return { code: await links.downloadBuildLink(input), importLink: link.link };
    } catch (error_) {
      setResult({ error: errorMessage(error_), input, kind: link });
      return undefined;
    } finally {
      setFetching(false);
    }
  }

  async function read(): Promise<ImportedCode | undefined> {
    if (current === undefined || checkState(current)?.valid !== true) {
      return undefined;
    }
    if (current.kind.kind === "link") {
      return download(current.kind);
    }
    return { code: input, importLink: undefined };
  }

  return {
    fetching,
    input,
    read,
    setInput: (text) => {
      inputRef.current = text;
      setInput(text);
      if (text !== "") {
        void check(text);
      }
    },
    state: checkState(current),
  };
}

export { useImportCode };
export type { ImportCode, ImportCodeLinks, ImportedCode };
