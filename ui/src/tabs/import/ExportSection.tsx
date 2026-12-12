// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ExportedBuild } from "../../backend/types";
import type { JSX } from "react";

interface ExportSectionProps {
  readonly hasBuild: boolean;
  readonly exported: ExportedBuild | undefined;
  /** Whether a save exports the buffs of the build for party members ("Export Support"). */
  readonly exportSupport: boolean;
  readonly onExport: () => Promise<boolean>;
  readonly onExportSupport: (value: boolean) => void;
  readonly onSaveXmlFile: () => Promise<void>;
}

/** Export of the active build as a share code and as XML. */
function ExportSection({
  hasBuild,
  exported,
  exportSupport,
  onExport,
  onExportSupport,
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
        <label title="This is for party play, to export support character, it enables the exporting of auras, curses and modifiers to the enemy">
          <input
            type="checkbox"
            disabled={!hasBuild}
            checked={exportSupport}
            onChange={(event) => {
              onExportSupport(event.target.checked);
            }}
          />
          Export Support
        </label>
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
