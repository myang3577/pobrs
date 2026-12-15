// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { ImportCodeBox } from "../import/code/ImportCodeBox";
import type { ImportCodeLinks } from "../import/code/use-import-code";
import type { JSX } from "react";
import type { PartyEdit } from "../../backend/types";
import type { PartyView } from "../../backend/types/config";
import { useImportCode } from "../import/code/use-import-code";

interface PartyImportFormProps {
  readonly party: PartyView;
  readonly links: ImportCodeLinks;
  readonly onEdit: (edit: PartyEdit) => Promise<boolean>;
}

/** The label of the Import button, which upstream changes while it downloads a build. */
function importLabel(fetching: boolean): string {
  if (fetching) {
    return "Retrieving paste..";
  }
  return "Import";
}

/**
 * The code box, the destination, and the import buttons of the Party tab. A build site link
 * downloads the build at once, as upstream.
 */
function PartyImportForm({ party, links, onEdit }: PartyImportFormProps): JSX.Element {
  const code = useImportCode(links);

  async function importCode(): Promise<void> {
    const imported = await code.read();
    if (imported !== undefined) {
      await onEdit({ input: imported.code, type: "import" });
    }
  }

  return (
    <form
      className="import-code-form"
      onSubmit={(event) => {
        event.preventDefault();
        if (!code.fetching) {
          void importCode();
        }
      }}
    >
      <ImportCodeBox label="Enter a build code/URL below:" code={code} />
      <div className="import-actions">
        <select
          aria-label="Destination"
          title={"Destination for Import/clear\nCurrently Links Skills do not export"}
          value={party.destination}
          onChange={(event) => {
            void onEdit({ destination: event.target.value, type: "destination" });
          }}
        >
          {party.destinations.map((destination) => (
            <option key={destination}>{destination}</option>
          ))}
        </select>
        <button type="submit" disabled={code.state?.valid !== true || code.fetching}>
          {importLabel(code.fetching)}
        </button>
        <label
          className="check"
          title="This sets the import button to append to the current party lists instead of replacing them (curses will still replace)"
        >
          Append
          <input
            type="checkbox"
            checked={party.append}
            onChange={(event) => {
              void onEdit({ type: "append", value: event.target.checked });
            }}
          />
        </label>
        <button
          type="button"
          title="Clears all the party tab imported data"
          onClick={() => {
            void onEdit({ type: "clear" });
          }}
        >
          Clear
        </button>
      </div>
    </form>
  );
}

export { PartyImportForm };
