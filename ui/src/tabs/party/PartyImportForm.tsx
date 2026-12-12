// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildFileCommands, BuildLink, PartyEdit } from "../../backend/types";
import { BuildLinkModal } from "../import/BuildLinkModal";
import type { JSX } from "react";
import type { PartyView } from "../../backend/types/config";
import { errorMessage } from "../../backend/ipc";
import { useState } from "react";

/** The start of a pasted link. The backend decides if it is a link to a build. */
const LINK_START = /^[\s?]*https?:\/\//iu;

interface PartyImportFormProps {
  readonly party: PartyView;
  readonly links: Pick<BuildFileCommands, "downloadBuildLink" | "findBuildLink">;
  readonly onEdit: (edit: PartyEdit) => Promise<boolean>;
}

/** The code box, the destination, and the import buttons of the Party tab. */
function PartyImportForm({ party, links, onEdit }: PartyImportFormProps): JSX.Element {
  const [input, setInput] = useState("");
  const [link, setLink] = useState<BuildLink>();
  const [error, setError] = useState("");

  async function importText(text: string): Promise<void> {
    if (await onEdit({ input: text, type: "import" })) {
      setInput("");
    }
  }

  async function askForLink(): Promise<void> {
    try {
      setLink(await links.findBuildLink(input));
    } catch (error_) {
      setError(errorMessage(error_));
    }
  }

  return (
    <form
      className="party-import"
      onSubmit={(event) => {
        event.preventDefault();
        setError("");
        if (LINK_START.test(input)) {
          void askForLink();
        } else {
          void importText(input);
        }
      }}
    >
      <label>
        Build code, link, or XML of a party member
        <textarea
          rows={2}
          value={input}
          placeholder='Export it with "Export Support" on'
          onChange={(event) => {
            setInput(event.target.value);
          }}
        />
      </label>
      <label>
        Destination
        <select
          value={party.destination}
          onChange={(event) => {
            void onEdit({ destination: event.target.value, type: "destination" });
          }}
        >
          {party.destinations.map((destination) => (
            <option key={destination}>{destination}</option>
          ))}
        </select>
      </label>
      <button type="submit" disabled={input.trim() === ""}>
        Import
      </button>
      <label title="Import appends to the boxes instead of replacing them. Curses and links still replace.">
        <input
          type="checkbox"
          checked={party.append}
          onChange={(event) => {
            void onEdit({ type: "append", value: event.target.checked });
          }}
        />
        Append
      </label>
      <button
        type="button"
        title="Clears the boxes of the destination"
        onClick={() => {
          void onEdit({ type: "clear" });
        }}
      >
        Clear
      </button>
      {error !== "" && <p className="error">{error}</p>}
      {link !== undefined && (
        <BuildLinkModal
          link={link}
          onDownload={async () => links.downloadBuildLink(input)}
          onDownloaded={(code) => {
            setLink(undefined);
            void importText(code);
          }}
          onClose={() => {
            setLink(undefined);
          }}
        />
      )}
    </form>
  );
}

export { PartyImportForm };
