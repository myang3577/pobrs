// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildFileCommands, BuildLink } from "../../backend/types";
import { BuildLinkModal } from "./BuildLinkModal";
import type { JSX } from "react";
import { errorMessage } from "../../backend/ipc";
import { useState } from "react";

/** The start of a pasted link. The backend decides if it is a link to a build. */
const LINK_START = /^[\s?]*https?:\/\//iu;

interface BuildInputFormProps {
  readonly links: Pick<BuildFileCommands, "downloadBuildLink" | "findBuildLink">;
  readonly onClearError: () => void;
  readonly onError: (message: string) => void;
  readonly onImport: (input: string) => void;
  readonly onOpenXmlFile: () => Promise<void>;
}

/** The box for a pasted share code, link, or XML, and the button that opens an XML file. */
function BuildInputForm({
  links,
  onClearError,
  onError,
  onImport,
  onOpenXmlFile,
}: BuildInputFormProps): JSX.Element {
  const [input, setInput] = useState("");
  // The build site link that waits for the confirmation of the user.
  const [link, setLink] = useState<BuildLink>();

  async function askForLink(): Promise<void> {
    try {
      setLink(await links.findBuildLink(input));
    } catch (error_) {
      onError(errorMessage(error_));
    }
  }

  return (
    <>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          onClearError();
          if (LINK_START.test(input)) {
            void askForLink();
          } else {
            onImport(input);
          }
        }}
      >
        <label>
          Build share code, link, or XML
          <textarea
            rows={8}
            value={input}
            placeholder="Paste a PoB share code, a link from a build site such as pobb.in, or <PathOfBuilding> XML"
            onChange={(event) => {
              setInput(event.target.value);
            }}
          />
        </label>
        <div className="import-actions">
          <button type="submit" disabled={input.trim() === ""}>
            Import
          </button>
          <button
            type="button"
            onClick={() => {
              void onOpenXmlFile();
            }}
          >
            Open XML file…
          </button>
        </div>
      </form>
      {link !== undefined && (
        <BuildLinkModal
          link={link}
          onDownload={async () => links.downloadBuildLink(input)}
          onDownloaded={(code) => {
            setLink(undefined);
            onImport(code);
          }}
          onClose={() => {
            setLink(undefined);
          }}
        />
      )}
    </>
  );
}

export { BuildInputForm };
export type { BuildInputFormProps };
