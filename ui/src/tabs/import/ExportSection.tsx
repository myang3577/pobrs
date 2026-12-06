// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ExportedBuild } from "../../backend/types";
import type { JSX } from "react";

interface ExportSectionProps {
  readonly hasBuild: boolean;
  readonly exported: ExportedBuild | undefined;
  readonly onExport: () => Promise<boolean>;
  readonly onSaveXmlFile: () => Promise<void>;
}

/** Export of the active build as a share code and as XML. */
function ExportSection({
  hasBuild,
  exported,
  onExport,
  onSaveXmlFile,
}: ExportSectionProps): JSX.Element {
  return (
    <>
      <h2>Export active build</h2>
      <div className="import-actions">
        <button
          type="button"
          disabled={!hasBuild}
          onClick={() => {
            void onExport();
          }}
        >
          Generate Share Code
        </button>
        <button
          type="button"
          disabled={!hasBuild}
          onClick={() => {
            void onSaveXmlFile();
          }}
        >
          Save XML file…
        </button>
      </div>
      {exported !== undefined && (
        <>
          <label>
            Share code
            <textarea
              readOnly
              rows={5}
              value={exported.share_code}
              onFocus={(event) => {
                event.target.select();
              }}
            />
          </label>
          <details>
            <summary>Build XML</summary>
            <label>
              Build XML
              <textarea readOnly rows={12} value={exported.xml} />
            </label>
          </details>
        </>
      )}
    </>
  );
}

export { ExportSection };
